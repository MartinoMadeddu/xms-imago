use std::collections::HashMap;
use std::sync::Arc;

use xms_geo::{Attr, Column, Context, Geo, Role, POINTS};

use super::graph::{
    wire, ArrayOp, Graph, Input, Math, Op, CLOSEST_PARAM_UVS, CLOSEST_POLYGONS, SCATTER_NORMALS, SCATTER_PARAM_UVS,
    SCATTER_POLYGONS, SCATTER_POSITIONS,
};
use super::types::Value;
use super::{compile, run, Reference};

/// Reference inputs holding these paths, and no meshes.
fn refs_of(paths: Vec<Vec<String>>) -> Vec<Reference> {
    paths
        .into_iter()
        .map(|paths| Reference { paths, meshes: vec![] })
        .collect()
}

/// A cloud of `n` points along X, with normals up and a per-point float.
fn cloud(n: usize) -> Geo {
    let mut g = Geo::from_points((0..n).map(|i| [i as f32, 0.0, 0.0]).collect());
    g.set(
        Context::Point,
        "N",
        Attr::new(Column::Vec3(Arc::new(vec![[0.0, 1.0, 0.0]; n])), Role::Normal),
    );
    g.set(
        Context::Point,
        "heat",
        Attr::new(Column::Float(Arc::new((0..n).map(|i| i as f32).collect())), Role::None),
    );
    g
}

fn points(g: &Geo) -> &[[f32; 3]] {
    g.points()
}

/// The Polygon and Param UV outputs of Closest Point on Surface node `near`, as a
/// Get Data's first two inputs.
fn closest_at(near: usize) -> Vec<Input> {
    vec![
        Input::Wire {
            node: near,
            output: CLOSEST_POLYGONS,
        },
        Input::Wire {
            node: near,
            output: CLOSEST_PARAM_UVS,
        },
    ]
}

/// Scatter on Surface node `at`'s Polygon and Param UV outputs, as a Get Data's
/// first two inputs.
fn scattered_at(at: usize) -> Vec<Input> {
    vec![
        Input::Wire {
            node: at,
            output: SCATTER_POLYGONS,
        },
        Input::Wire {
            node: at,
            output: SCATTER_PARAM_UVS,
        },
    ]
}

fn no_params() -> HashMap<String, Value> {
    HashMap::new()
}

/// root(Point) <- Set Data P <- …
fn setting_p(mut g: Graph, value: usize) -> Graph {
    let set = g.add(Op::set("P"), vec![wire(value)]);
    g.add(
        Op::Root {
            context: Context::Point,
        },
        vec![wire(set)],
    );
    g
}

#[test]
fn p_doubled_and_every_other_column_still_shared() {
    let geo = cloud(10);
    let mut g = Graph::default();
    let p = g.add(Op::get("P"), vec![]);
    let doubled = g.add(Op::Math(Math::Multiply), vec![wire(p), Input::Value(Value::Float(2.0))]);
    let g = setting_p(g, doubled);

    let plan = compile(&g, &geo).unwrap();
    let out = run(&plan, &geo, &no_params(), &[]).geo;
    assert_eq!(points(&out)[3], [6.0, 0.0, 0.0]);
    // Only P was read and only P written: N and heat are the same columns.
    assert_eq!(plan.reads().map(|(n, _)| n).collect::<Vec<_>>(), vec![POINTS]);
    assert!(out
        .attr(Context::Point, "N")
        .unwrap()
        .same(geo.attr(Context::Point, "N").unwrap()));
    assert!(out
        .attr(Context::Point, "heat")
        .unwrap()
        .same(geo.attr(Context::Point, "heat").unwrap()));
    assert!(out.topology.same(&geo.topology));
    // The input is untouched.
    assert_eq!(points(&geo)[3], [3.0, 0.0, 0.0]);
}

#[test]
fn parameters_change_without_compiling_again_and_uniforms_are_computed_once() {
    let geo = cloud(5);
    let mut g = Graph::default();
    let p = g.add(Op::get("P"), vec![]);
    let n = g.add(Op::get("N"), vec![]);
    let amount = g.add(
        Op::Parameter {
            name: "amount".into(),
            default: Value::Float(1.0),
        },
        vec![],
    );
    let twice = g.add(
        Op::Math(Math::Multiply),
        vec![wire(amount), Input::Value(Value::Float(2.0))],
    );
    let push = g.add(Op::Math(Math::Multiply), vec![wire(n), wire(twice)]);
    let moved = g.add(Op::Math(Math::Add), vec![wire(p), wire(push)]);
    let g = setting_p(g, moved);

    let plan = compile(&g, &geo).unwrap();
    assert_eq!(points(&run(&plan, &geo, &no_params(), &[]).geo)[2], [2.0, 2.0, 0.0]);
    let params = HashMap::from([("amount".to_string(), Value::Float(0.25))]);
    assert_eq!(points(&run(&plan, &geo, &params, &[]).geo)[2], [2.0, 0.5, 0.0]);
    // amount × 2 does not vary per point: per batch it is one broadcast, not a multiply.
    assert_eq!(plan.batch_len(), 6, "load P, load N, broadcast, multiply, add, store");
}

#[test]
fn an_object_attribute_is_one_value_for_every_point() {
    let mut geo = cloud(4);
    geo.set(
        Context::Object,
        "lift",
        Attr::new(Column::Float(Arc::new(vec![3.0])), Role::None),
    );
    let mut g = Graph::default();
    let p = g.add(Op::get("P"), vec![]);
    let lift = g.add(Op::get("lift"), vec![]);
    let up = g.add(
        Op::Math(Math::Multiply),
        vec![Input::Value(Value::Vec3([0.0, 1.0, 0.0])), wire(lift)],
    );
    let moved = g.add(Op::Math(Math::Add), vec![wire(p), wire(up)]);
    let g = setting_p(g, moved);
    let out = run(&compile(&g, &geo).unwrap(), &geo, &no_params(), &[]).geo;
    assert_eq!(points(&out)[1], [1.0, 3.0, 0.0]);
}

#[test]
fn types_and_contexts_are_checked_at_the_node_that_breaks_them() {
    let mut geo = cloud(3);
    geo.set(
        Context::Face,
        "id",
        Attr::new(Column::Int(Arc::new(vec![])), Role::None),
    );

    // A vector plus a bool.
    let mut g = Graph::default();
    let p = g.add(Op::get("P"), vec![]);
    let bad = g.add(Op::Math(Math::Add), vec![wire(p), Input::Value(Value::Bool(true))]);
    let g = setting_p(g, bad);
    assert_eq!(compile(&g, &geo).unwrap_err().node, bad);

    // A per-face attribute in a per-point graph.
    let mut g = Graph::default();
    let id = g.add(Op::get("id"), vec![]);
    let set = g.add(Op::set("copy"), vec![wire(id)]);
    g.add(
        Op::Root {
            context: Context::Point,
        },
        vec![wire(set)],
    );
    let e = compile(&g, &geo).unwrap_err();
    assert_eq!(e.node, id);
    assert!(e.message.contains("Face"), "{}", e.message);
}

#[test]
fn only_what_reaches_the_root_is_compiled() {
    let geo = cloud(3);
    let mut g = Graph::default();
    let p = g.add(Op::get("P"), vec![]);
    // Reads heat, but feeds nothing.
    let heat = g.add(Op::get("heat"), vec![]);
    g.add(Op::Math(Math::Sin), vec![wire(heat)]);
    let g = setting_p(g, p);
    let plan = compile(&g, &geo).unwrap();
    assert_eq!(plan.reads().count(), 1);
    assert_eq!(plan.batch_len(), 2, "load P, store P");
}

#[test]
fn execute_ports_run_in_order() {
    let geo = cloud(3);
    let mut g = Graph::default();
    // First: a = heat + 1. Then: b = a * 10, reading the a just set.
    let heat = g.add(Op::get("heat"), vec![]);
    let plus = g.add(Op::Math(Math::Add), vec![wire(heat), Input::Value(Value::Float(1.0))]);
    let set_a = g.add(Op::set("a"), vec![wire(plus)]);
    let a = g.add(Op::get("a"), vec![]);
    let times = g.add(
        Op::Math(Math::Multiply),
        vec![wire(a), Input::Value(Value::Float(10.0))],
    );
    let set_b = g.add(Op::set("b"), vec![wire(times)]);
    g.add(
        Op::Root {
            context: Context::Point,
        },
        vec![wire(set_a), wire(set_b)],
    );

    let out = run(&compile(&g, &geo).unwrap(), &geo, &no_params(), &[]).geo;
    let b = out.attr(Context::Point, "b").unwrap().column.floats().unwrap();
    assert_eq!(b, &[10.0, 20.0, 30.0]);
    assert_eq!(
        out.attr(Context::Point, "a").unwrap().column.floats().unwrap(),
        &[1.0, 2.0, 3.0]
    );
}

#[test]
fn batches_cover_every_element_and_indexed_attributes_are_read_through_their_indices() {
    let n = super::exec::BATCH * 2 + 17;
    let mut geo = cloud(n);
    // Two values, every other point taking the second.
    let ix: Vec<u32> = (0..n as u32).map(|i| i % 2).collect();
    geo.set(
        Context::Point,
        "pick",
        Attr::indexed(Column::Float(Arc::new(vec![0.0, 1.0])), ix, Role::None),
    );
    let mut g = Graph::default();
    let heat = g.add(Op::get("heat"), vec![]);
    let pick = g.add(Op::get("pick"), vec![]);
    let sum = g.add(Op::Math(Math::Add), vec![wire(heat), wire(pick)]);
    let set = g.add(Op::set("sum"), vec![wire(sum)]);
    g.add(
        Op::Root {
            context: Context::Point,
        },
        vec![wire(set)],
    );

    let out = run(&compile(&g, &geo).unwrap(), &geo, &no_params(), &[]).geo;
    let sum = out.attr(Context::Point, "sum").unwrap().column.floats().unwrap();
    assert_eq!(sum.len(), n);
    for (i, s) in sum.iter().enumerate() {
        assert_eq!(*s, i as f32 + (i % 2) as f32, "element {i}");
    }
    assert!(out.validate().is_ok());
}

#[test]
fn vector_maths() {
    let geo = cloud(2);
    let mut g = Graph::default();
    let p = g.add(Op::get("P"), vec![]);
    let n = g.add(Op::get("N"), vec![]);
    let side = g.add(
        Op::Math(Math::Cross),
        vec![wire(n), Input::Value(Value::Vec3([0.0, 0.0, 1.0]))],
    );
    let len = g.add(Op::Math(Math::Length), vec![wire(p)]);
    let scaled = g.add(Op::Math(Math::Multiply), vec![wire(side), wire(len)]);
    let mixed = g.add(
        Op::Math(Math::Lerp),
        vec![wire(p), wire(scaled), Input::Value(Value::Float(0.5))],
    );
    let g = setting_p(g, mixed);
    let out = run(&compile(&g, &geo).unwrap(), &geo, &no_params(), &[]).geo;
    // Point 1: P = (1,0,0), N × Z = (1,0,0), length 1: halfway between equals (1,0,0).
    assert_eq!(points(&out)[1], [1.0, 0.0, 0.0]);
}

/// P += N × (heat × amount) over a million points.
/// `cargo test -p xms-ice --release ice_engine_speed -- --ignored --nocapture`
#[test]
#[ignore]
fn ice_engine_speed() {
    let n = 1_000_000;
    let geo = cloud(n);
    let mut g = Graph::default();
    let p = g.add(Op::get("P"), vec![]);
    let nrm = g.add(Op::get("N"), vec![]);
    let heat = g.add(Op::get("heat"), vec![]);
    let amount = g.add(
        Op::Parameter {
            name: "amount".into(),
            default: Value::Float(0.001),
        },
        vec![],
    );
    let k = g.add(Op::Math(Math::Multiply), vec![wire(heat), wire(amount)]);
    let push = g.add(Op::Math(Math::Multiply), vec![wire(nrm), wire(k)]);
    let moved = g.add(Op::Math(Math::Add), vec![wire(p), wire(push)]);
    let g = setting_p(g, moved);
    let plan = compile(&g, &geo).unwrap();
    let t = std::time::Instant::now();
    let runs = 20;
    for _ in 0..runs {
        std::hint::black_box(run(&plan, &geo, &no_params(), &[]).geo);
    }
    let each = t.elapsed().as_secs_f64() / runs as f64;
    println!(
        "{n} points: {:.2} ms a run, {:.1} M points/s",
        each * 1e3,
        n as f64 / each / 1e6
    );
}

/// Every node's output type, wired into the root or not, for the editor's ports
/// and wires.
#[test]
fn output_types_follow_the_geometry_and_the_maths() {
    use super::output_types;
    use super::types::Ty;
    let geo = cloud(3);
    let mut g = Graph::default();
    let p = g.add(Op::get("P"), vec![]);
    let heat = g.add(Op::get("heat"), vec![]);
    let scaled = g.add(Op::Math(Math::Multiply), vec![wire(p), wire(heat)]);
    let length = g.add(Op::Math(Math::Length), vec![wire(scaled)]);
    let one = g.add(Op::Math(Math::Add), vec![Input::Value(Value::Float(1.0)), wire(p)]);
    let missing = g.add(Op::get("nowhere"), vec![]);
    let set = g.add(Op::set("P"), vec![wire(scaled)]);
    let root = g.add(
        Op::Root {
            context: Context::Point,
        },
        vec![wire(set)],
    );
    let t = output_types(&g, &geo);
    assert_eq!(t[p], Some(Ty::Vec3));
    assert_eq!(t[heat], Some(Ty::Float));
    assert_eq!(t[scaled], Some(Ty::Vec3));
    // Not wired into the root, typed all the same.
    assert_eq!(t[length], Some(Ty::Float));
    assert_eq!(t[one], Some(Ty::Vec3), "a value takes the type of what it meets");
    assert_eq!((t[missing], t[set], t[root]), (None, None, None));
}
/// Two quads side by side: points 0 to 5, faces 0 (points 0 1 4 3) and 1
/// (points 1 2 5 4), with a per-face heat of 1 and 3.
fn two_quads() -> Geo {
    let pts = vec![
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [2.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [1.0, 1.0, 0.0],
        [2.0, 1.0, 0.0],
    ];
    let mut g = Geo::from_polygons(pts, vec![4, 4], vec![0, 1, 4, 3, 1, 2, 5, 4]);
    g.set(
        Context::Face,
        "heat",
        Attr::new(Column::Float(Arc::new(vec![1.0, 3.0])), Role::None),
    );
    g
}

/// root(`context`) <- Set Data `name` <- Get Data `what` read from `from`.
fn reading(context: Context, name: &str, what: &str, from: Context, resample: super::graph::Resample) -> Graph {
    let mut g = Graph::default();
    let get = g.add(
        Op::GetData {
            name: what.into(),
            context: Some(from),
            resample,
        },
        vec![],
    );
    let set = g.add(Op::set(name), vec![wire(get)]);
    g.add(Op::Root { context }, vec![wire(set)]);
    g
}

/// Intrinsics are named `intrinsic:…`: read in any graph (the object's in a
/// per-point one, its placement among them), never set, and a bare name is a
/// stored attribute's only.
#[test]
fn intrinsics_are_read_by_their_prefixed_names_only() {
    use super::graph::Resample;
    let geo = two_quads();
    // The object's, read per point: one value for every point.
    let plan = compile(
        &reading(
            Context::Point,
            "n",
            "intrinsic:pointCount",
            Context::Object,
            Resample::Average,
        ),
        &geo,
    )
    .unwrap();
    let out = run(&plan, &geo, &no_params(), &[]).geo;
    assert_eq!(out.attr(Context::Point, "n").unwrap().column.ints().unwrap(), &[6; 6]);
    // Its placement, as the operator places it.
    let mut g = Graph::default();
    let m = g.add(Op::get("intrinsic:transform"), vec![]);
    let s = g.add(Op::set("m"), vec![wire(m)]);
    g.add(
        Op::Root {
            context: Context::Object,
        },
        vec![wire(s)],
    );
    let placed = glam::Mat4::from_translation(glam::Vec3::new(1.0, 2.0, 3.0));
    let out = super::run_in(&compile(&g, &geo).unwrap(), &geo, placed, &no_params(), &[]).geo;
    let got = out.attr(Context::Object, "m").unwrap().column.mat4s().unwrap()[0];
    assert_eq!(&got[12..15], &[1.0, 2.0, 3.0]);
    // A face's points as a list, by the list's own name.
    let mut g = Graph::default();
    let ix = g.add(
        Op::GetArrayData {
            name: "intrinsic:ptIndices".into(),
            context: None,
        },
        vec![],
    );
    let n = g.add(Op::Array(ArrayOp::Size), vec![wire(ix)]);
    assert_eq!(face_value(g, n, &geo).ints().unwrap(), &[4, 4]);
    // The bare name is nobody's; nor is it set.
    assert!(compile(
        &reading(Context::Face, "a", "area", Context::Face, Resample::Average),
        &geo
    )
    .is_err());
    let mut g = Graph::default();
    let s = g.add(Op::set("intrinsic:area"), vec![Input::Value(Value::Float(1.0))]);
    g.add(Op::Root { context: Context::Face }, vec![wire(s)]);
    let e = compile(&g, &geo).unwrap_err();
    assert!(e.message.contains("read, not set"), "{}", e.message);
    // Tokens are not read yet.
    assert!(compile(
        &reading(
            Context::Object,
            "t",
            "intrinsic:typeName",
            Context::Object,
            Resample::Average
        ),
        &geo
    )
    .is_err());
}

/// Reading across contexts: a face its points, a corner its point, a point the
/// faces around it, the object everything.
#[test]
fn get_data_reads_across_contexts() {
    use super::graph::Resample;
    let geo = two_quads();
    let run_on = |g: &Graph| run(&compile(g, &geo).unwrap(), &geo, &no_params(), &[]).geo;

    // Each face: the average of its points, its centre.
    let out = run_on(&reading(
        Context::Face,
        "centre",
        "P",
        Context::Point,
        Resample::Average,
    ));
    let centre = out
        .attr(Context::Face, "centre")
        .unwrap()
        .column
        .vec3s()
        .unwrap()
        .to_vec();
    assert_eq!(centre, vec![[0.5, 0.5, 0.0], [1.5, 0.5, 0.0]]);

    // Each corner: its point.
    let out = run_on(&reading(Context::Corner, "at", "P", Context::Point, Resample::Average));
    let at = out
        .attr(Context::Corner, "at")
        .unwrap()
        .column
        .vec3s()
        .unwrap()
        .to_vec();
    assert_eq!(at[2], [1.0, 1.0, 0.0]);
    assert_eq!(at[5], [2.0, 0.0, 0.0]);

    // Each point: the faces around it, summed, or the hottest.
    let out = run_on(&reading(Context::Point, "warm", "heat", Context::Face, Resample::Sum));
    let warm = out
        .attr(Context::Point, "warm")
        .unwrap()
        .column
        .floats()
        .unwrap()
        .to_vec();
    assert_eq!(warm, vec![1.0, 4.0, 3.0, 1.0, 4.0, 3.0]);
    let out = run_on(&reading(Context::Point, "hot", "heat", Context::Face, Resample::Max));
    assert_eq!(
        out.attr(Context::Point, "hot").unwrap().column.floats().unwrap()[1],
        3.0
    );

    // The object: every point's average.
    let out = run_on(&reading(
        Context::Object,
        "middle",
        "P",
        Context::Point,
        Resample::Average,
    ));
    assert_eq!(
        out.attr(Context::Object, "middle").unwrap().column.vec3s().unwrap()[0],
        [1.0, 0.5, 0.0]
    );

    // Read in the graph's own context without saying so: told where it is.
    let mut g = Graph::default();
    let get = g.add(Op::get("heat"), vec![]);
    let set = g.add(Op::set("x"), vec![wire(get)]);
    g.add(
        Op::Root {
            context: Context::Point,
        },
        vec![wire(set)],
    );
    let err = compile(&g, &geo).unwrap_err();
    assert!(
        err.message.contains("per Face") && err.message.contains("context"),
        "{}",
        err.message
    );
    // And the types follow the context read.
    assert_eq!(
        super::output_types(
            &reading(Context::Face, "c", "P", Context::Point, Resample::Average),
            &geo
        )[0],
        Some(super::types::Ty::Vec3)
    );
}

#[test]
fn what_the_inspector_shows_reads_from_the_topology() {
    use super::graph::Resample;
    let geo = two_quads();
    // Per point, the lowest first corner of its faces: points 1 and 4 are on
    // both quads, so 0; points 2 and 5 only on the second, so 4.
    let plan = compile(
        &reading(
            Context::Point,
            "fc",
            "intrinsic:firstCorner",
            Context::Face,
            Resample::Min,
        ),
        &geo,
    )
    .unwrap();
    let out = run(&plan, &geo, &no_params(), &[]).geo;
    assert_eq!(
        out.attr(Context::Point, "fc").unwrap().column.ints().unwrap(),
        &[0, 0, 4, 0, 0, 4]
    );
    // A face's corners, area and normal; a corner's point, face and place.
    for (ctx, what, from, want) in [
        (Context::Face, "intrinsic:corners", Context::Face, vec![4.0, 4.0]),
        (Context::Face, "intrinsic:area", Context::Face, vec![1.0, 1.0]),
        (
            Context::Corner,
            "intrinsic:ptIndex",
            Context::Corner,
            vec![0.0, 1.0, 4.0, 3.0, 1.0, 2.0, 5.0, 4.0],
        ),
        (
            Context::Corner,
            "intrinsic:faceIndex",
            Context::Corner,
            vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        ),
        (
            Context::Corner,
            "intrinsic:localCornerIndex",
            Context::Corner,
            vec![0.0, 1.0, 2.0, 3.0, 0.0, 1.0, 2.0, 3.0],
        ),
    ] {
        let mut g = Graph::default();
        let get = g.add(
            Op::GetData {
                name: what.into(),
                context: Some(from),
                resample: Resample::Average,
            },
            vec![],
        );
        let f = g.add(Op::Math(Math::Add), vec![wire(get), Input::Value(Value::Float(0.0))]);
        let set = g.add(Op::set("out"), vec![wire(f)]);
        g.add(Op::Root { context: ctx }, vec![wire(set)]);
        let out = run(&compile(&g, &geo).unwrap(), &geo, &no_params(), &[]).geo;
        let got: Vec<f32> = match &out.attr(ctx, "out").unwrap().column {
            Column::Float(v) => v.to_vec(),
            Column::Int(v) => v.iter().map(|&i| i as f32).collect(),
            other => panic!("{what}: {:?}", other.kind()),
        };
        assert_eq!(got, want, "{what}");
    }
    // The face normal: the quads wind counter-clockwise seen from +Z.
    let plan = compile(
        &reading(Context::Face, "n", "intrinsic:N", Context::Face, Resample::Average),
        &geo,
    )
    .unwrap();
    let out = run(&plan, &geo, &no_params(), &[]).geo;
    assert_eq!(
        out.attr(Context::Face, "n").unwrap().column.vec3s().unwrap(),
        &[[0.0, 0.0, 1.0]; 2]
    );
    // Unset, the context finds it and says which to set.
    let mut g = Graph::default();
    let get = g.add(Op::get("intrinsic:firstCorner"), vec![]);
    let set = g.add(Op::set("fc"), vec![wire(get)]);
    g.add(
        Op::Root {
            context: Context::Point,
        },
        vec![wire(set)],
    );
    let e = compile(&g, &geo).unwrap_err();
    assert!(e.message.contains("per Face"), "{}", e.message);
    // Points have no faces: nothing derived.
    assert!(compile(
        &reading(Context::Point, "a", "intrinsic:area", Context::Face, Resample::Sum),
        &cloud(3)
    )
    .is_err());
}

/// root(`context`) <- Set Data `name` into `to` <- `value`.
fn writing(
    mut g: Graph,
    context: Context,
    name: &str,
    to: Context,
    resample: super::graph::Resample,
    value: usize,
) -> Graph {
    let set = g.add(
        Op::SetData {
            name: name.into(),
            context: Some(to),
            resample,
        },
        vec![wire(value)],
    );
    g.add(Op::Root { context }, vec![wire(set)]);
    g
}

#[test]
fn set_data_writes_across_contexts() {
    use super::graph::Resample;
    let geo = two_quads();
    // Per point, into each face: the average of its points' x.
    let mut g = Graph::default();
    let p = g.add(Op::get("P"), vec![]);
    let x = g.add(
        Op::Math(Math::Dot),
        vec![wire(p), Input::Value(Value::Vec3([1.0, 0.0, 0.0]))],
    );
    let g = writing(g, Context::Point, "x", Context::Face, Resample::Average, x);
    let out = run(&compile(&g, &geo).unwrap(), &geo, &no_params(), &[]).geo;
    assert_eq!(
        out.attr(Context::Face, "x").unwrap().column.floats().unwrap(),
        &[0.5, 1.5]
    );
    assert!(
        out.attr(Context::Point, "x").is_none(),
        "written per face, not per point"
    );
    // Per face, into each point: the most of the faces around it.
    let mut g = Graph::default();
    let heat = g.add(Op::get("heat"), vec![]);
    let g = writing(g, Context::Face, "hot", Context::Point, Resample::Max, heat);
    let out = run(&compile(&g, &geo).unwrap(), &geo, &no_params(), &[]).geo;
    assert_eq!(
        out.attr(Context::Point, "hot").unwrap().column.floats().unwrap(),
        &[1.0, 3.0, 3.0, 1.0, 3.0, 3.0]
    );
    // Per object, into every corner.
    let mut g = Graph::default();
    let seven = g.add(Op::Constant(Value::Int(7)), vec![]);
    let g = writing(g, Context::Object, "seven", Context::Corner, Resample::Average, seven);
    let out = run(&compile(&g, &geo).unwrap(), &geo, &no_params(), &[]).geo;
    assert_eq!(
        out.attr(Context::Corner, "seven").unwrap().column.ints().unwrap(),
        &[7; 8]
    );
    // Written per face, a name held per point goes: one attribute a name.
    let mut g = Graph::default();
    let one = g.add(Op::Constant(Value::Float(1.0)), vec![]);
    let mut geo2 = two_quads();
    geo2.set(
        Context::Point,
        "x",
        Attr::new(Column::Float(Arc::new(vec![0.0; 6])), Role::None),
    );
    let g = writing(g, Context::Point, "x", Context::Face, Resample::Sum, one);
    let out = run(&compile(&g, &geo2).unwrap(), &geo2, &no_params(), &[]).geo;
    assert_eq!(
        out.attr(Context::Face, "x").unwrap().column.floats().unwrap(),
        &[4.0, 4.0]
    );
    assert!(out.attr(Context::Point, "x").is_none());
    // The points stay per point.
    let mut g = Graph::default();
    let p = g.add(Op::get("P"), vec![]);
    assert!(compile(
        &writing(g, Context::Point, "P", Context::Face, Resample::Average, p),
        &geo
    )
    .is_err());
}

#[test]
fn a_new_attribute_is_made_beside_p() {
    // Two ports: P moved, and a new per-point attribute from a constant.
    let geo = cloud(4);
    let mut g = Graph::default();
    let p = g.add(Op::get("P"), vec![]);
    let set_p = g.add(Op::set("P"), vec![wire(p)]);
    let k = g.add(Op::Constant(Value::Float(2.5)), vec![]);
    let set_t = g.add(Op::set("test"), vec![wire(k)]);
    g.add(
        Op::Root {
            context: Context::Point,
        },
        vec![wire(set_p), wire(set_t)],
    );
    let out = run(&compile(&g, &geo).unwrap(), &geo, &no_params(), &[]).geo;
    assert_eq!(
        out.attr(Context::Point, "test").unwrap().column.floats().unwrap(),
        &[2.5; 4]
    );
}

/// root(Object) <- Set Data `name` <- `value`; the one value set on the object.
fn object_value(mut g: Graph, value: usize, name: &str, geo: &Geo) -> Column {
    let set = g.add(Op::set(name), vec![wire(value)]);
    g.add(
        Op::Root {
            context: Context::Object,
        },
        vec![wire(set)],
    );
    let out = run(&compile(&g, geo).unwrap(), geo, &no_params(), &[]).geo;
    out.attr(Context::Object, name).unwrap().column.clone()
}

fn random(g: &mut Graph, seed: u32, min: Value, max: Value, count: i32) -> usize {
    g.add(
        Op::Random { seed },
        vec![
            Input::Value(min),
            Input::Value(max),
            Input::Value(Value::Int(count)),
            Input::Value(Value::Int(0)),
        ],
    )
}

/// A random value per point drawn for a seed per point: `seed` wired from an
/// attribute, or (None) unwired.
fn random_by(geo: &Geo, seed_from: Option<&str>) -> Vec<f32> {
    let mut g = Graph::default();
    let seed = match seed_from {
        Some(name) => wire(g.add(Op::get(name), vec![])),
        None => Input::Value(Value::Int(0)),
    };
    let r = g.add(
        Op::Random { seed: 3 },
        vec![
            Input::Value(Value::Float(0.0)),
            Input::Value(Value::Float(1.0)),
            Input::Value(Value::Int(0)),
            seed,
        ],
    );
    let set = g.add(Op::set("r"), vec![wire(r)]);
    g.add(
        Op::Root {
            context: Context::Point,
        },
        vec![wire(set)],
    );
    let out = run(&compile(&g, geo).unwrap(), geo, &no_params(), &[]).geo;
    out.attr(Context::Point, "r").unwrap().column.floats().unwrap().to_vec()
}

/// The Seed: unwired, each point is drawn for its own number, as ptIndex wired
/// is; wired from a group, the points of one group get one value.
#[test]
fn a_seed_per_element_draws_each_for_its_seed() {
    let mut geo = cloud(6);
    geo.set(
        Context::Point,
        "group",
        Attr::new(Column::Int(Arc::new(vec![0, 0, 0, 1, 1, 1])), Role::None),
    );
    assert_eq!(
        random_by(&geo, None),
        random_by(&geo, Some("intrinsic:ptIndex")),
        "unwired is the point's own number"
    );
    let by_group = random_by(&geo, Some("group"));
    assert!(by_group[0] == by_group[1] && by_group[1] == by_group[2] && by_group[3] == by_group[5]);
    assert_ne!(by_group[0], by_group[3]);
}

/// Random Orientation per point: N per point, an orient per point.
#[test]
fn random_orientations_per_point() {
    let geo = cloud(500);
    let mut g = Graph::default();
    let n = g.add(Op::get("N"), vec![]);
    let turn = g.add(
        Op::RandomOrientation { seed: 2 },
        vec![
            wire(n),
            Input::Value(Value::Vec3([0.0, 360.0, 0.0])),
            Input::Value(Value::Int(0)),
            Input::Value(Value::Int(0)),
        ],
    );
    let set = g.add(Op::set("orient"), vec![wire(turn)]);
    g.add(
        Op::Root {
            context: Context::Point,
        },
        vec![wire(set)],
    );
    let out = run(&compile(&g, &geo).unwrap(), &geo, &no_params(), &[]).geo;
    let q = out
        .attr(Context::Point, "orient")
        .unwrap()
        .column
        .quats()
        .unwrap()
        .to_vec();
    assert_eq!(q.len(), 500);
    // Up along N (+Y), turned about it: each its own turn.
    assert!(q
        .iter()
        .all(|q| ((glam::Quat::from_array(*q) * glam::Vec3::Y).y - 1.0).abs() < 1e-4));
    assert_ne!(q[0], q[1]);
}

/// Concatenate Arrays: the paths of two reference inputs, one after the other;
/// arrays of two types do not join.
#[test]
fn arrays_are_concatenated_in_order() {
    let geo = cloud(1);
    let refs = refs_of(vec![vec!["/a".to_string(), "/b".into()], vec!["/c".to_string()]]);
    let mut g = Graph::default();
    let one = g.add(Op::GetReference { input: 1, paths: None }, vec![]);
    let two = g.add(Op::GetReference { input: 2, paths: None }, vec![]);
    // The free input (a value) is not joined.
    let all = g.add(Op::Concat, vec![wire(one), wire(two), Input::Value(Value::Float(0.0))]);
    let size = g.add(Op::Array(ArrayOp::Size), vec![wire(all)]);
    let set = g.add(Op::set("n"), vec![wire(size)]);
    g.add(
        Op::Root {
            context: Context::Object,
        },
        vec![wire(set)],
    );
    let out = run(&compile(&g, &geo).unwrap(), &geo, &no_params(), &refs).geo;
    assert_eq!(out.attr(Context::Object, "n").unwrap().column.ints().unwrap(), &[3]);
    // Numbers: an array then a single value.
    let mut g = Graph::default();
    let arr = random(&mut g, 0, Value::Float(5.0), Value::Float(5.0), 4);
    let one = g.add(Op::Constant(Value::Float(1.0)), vec![]);
    let all = g.add(Op::Concat, vec![wire(arr), wire(one)]);
    let sum = g.add(Op::Array(ArrayOp::Sum), vec![wire(all)]);
    assert_eq!(object_value(g, sum, "s", &geo).floats().unwrap(), &[21.0]);
    // A path and a number do not join.
    let mut g = Graph::default();
    let paths = g.add(Op::GetReference { input: 1, paths: None }, vec![]);
    let num = g.add(Op::Constant(Value::Float(1.0)), vec![]);
    let bad = g.add(Op::Concat, vec![wire(paths), wire(num)]);
    let size = g.add(Op::Array(ArrayOp::Size), vec![wire(bad)]);
    let set = g.add(Op::set("n"), vec![wire(size)]);
    g.add(
        Op::Root {
            context: Context::Object,
        },
        vec![wire(set)],
    );
    assert_eq!(compile(&g, &geo).unwrap_err().node, bad);
}

#[test]
fn random_values_are_in_range_different_per_element_and_the_same_every_run() {
    let geo = cloud(10_000);
    let run_with = |seed: u32| {
        let mut g = Graph::default();
        let r = random(&mut g, seed, Value::Float(2.0), Value::Float(3.0), 0);
        let set = g.add(Op::set("r"), vec![wire(r)]);
        g.add(
            Op::Root {
                context: Context::Point,
            },
            vec![wire(set)],
        );
        let out = run(&compile(&g, &geo).unwrap(), &geo, &no_params(), &[]).geo;
        out.attr(Context::Point, "r").unwrap().column.floats().unwrap().to_vec()
    };
    let a = run_with(7);
    assert!(a.iter().all(|x| (2.0..3.0).contains(x)));
    let mean = a.iter().sum::<f32>() / a.len() as f32;
    assert!((mean - 2.5).abs() < 0.02, "evenly spread: mean {mean}");
    assert_eq!(a, run_with(7), "the same seed, the same values");
    assert_ne!(a, run_with(8), "another seed, other values");
}

#[test]
fn random_ints_include_both_ends() {
    let geo = cloud(5_000);
    let mut g = Graph::default();
    let r = random(&mut g, 1, Value::Int(0), Value::Int(3), 0);
    let set = g.add(Op::set("pick"), vec![wire(r)]);
    g.add(
        Op::Root {
            context: Context::Point,
        },
        vec![wire(set)],
    );
    let out = run(&compile(&g, &geo).unwrap(), &geo, &no_params(), &[]).geo;
    let picks = out
        .attr(Context::Point, "pick")
        .unwrap()
        .column
        .ints()
        .unwrap()
        .to_vec();
    for k in 0..=3 {
        assert!(picks.contains(&k), "{k} is picked");
    }
    assert!(picks.iter().all(|k| (0..=3).contains(k)));
}

#[test]
fn an_object_graph_makes_an_array_and_works_on_it_element_by_element() {
    let geo = cloud(3);
    // 10,000 values from 0 to 1, each times 4: their average is near 2.
    let mut g = Graph::default();
    let arr = random(&mut g, 3, Value::Float(0.0), Value::Float(1.0), 10_000);
    let times = g.add(
        Op::Math(Math::Multiply),
        vec![wire(arr), Input::Value(Value::Float(4.0))],
    );
    let avg = g.add(Op::Array(ArrayOp::Average), vec![wire(times)]);
    let mean = object_value(g, avg, "mean", &geo).floats().unwrap()[0];
    assert!((mean - 2.0).abs() < 0.05, "{mean}");

    let mut g = Graph::default();
    let arr = random(&mut g, 3, Value::Vec3([0.0; 3]), Value::Vec3([1.0; 3]), 250);
    let size = g.add(Op::Array(ArrayOp::Size), vec![wire(arr)]);
    assert_eq!(object_value(g, size, "n", &geo).ints().unwrap(), &[250]);

    // Two equal arrays (min = max) added: each element doubled.
    let mut g = Graph::default();
    let a = random(&mut g, 0, Value::Float(1.5), Value::Float(1.5), 4);
    let b = random(&mut g, 9, Value::Float(1.5), Value::Float(1.5), 4);
    let sum = g.add(Op::Math(Math::Add), vec![wire(a), wire(b)]);
    let total = g.add(Op::Array(ArrayOp::Sum), vec![wire(sum)]);
    assert_eq!(object_value(g, total, "total", &geo).floats().unwrap(), &[12.0]);
    let mut g = Graph::default();
    let a = random(&mut g, 0, Value::Float(1.5), Value::Float(1.5), 4);
    let third = g.add(Op::Array(ArrayOp::Element), vec![wire(a), Input::Value(Value::Int(2))]);
    assert_eq!(object_value(g, third, "third", &geo).floats().unwrap(), &[1.5]);
}

#[test]
fn arrays_stay_in_the_one_value_part_for_now() {
    let geo = cloud(3);
    // An array set as an attribute.
    let mut g = Graph::default();
    let arr = random(&mut g, 0, Value::Float(0.0), Value::Float(1.0), 8);
    let set = g.add(Op::set("a"), vec![wire(arr)]);
    g.add(
        Op::Root {
            context: Context::Object,
        },
        vec![wire(set)],
    );
    assert_eq!(compile(&g, &geo).unwrap_err().node, set);
    // An array meeting per-point values.
    let mut g = Graph::default();
    let arr = random(&mut g, 0, Value::Float(0.0), Value::Float(1.0), 8);
    let heat = g.add(Op::get("heat"), vec![]);
    let add = g.add(Op::Math(Math::Add), vec![wire(arr), wire(heat)]);
    let set = g.add(Op::set("b"), vec![wire(add)]);
    g.add(
        Op::Root {
            context: Context::Point,
        },
        vec![wire(set)],
    );
    assert_eq!(compile(&g, &geo).unwrap_err().node, add);
}

#[test]
fn rotations_from_euler_angles_and_from_an_axis_turn_vectors_alike() {
    let geo = cloud(3);
    let turned = |make: &dyn Fn(&mut Graph) -> usize| {
        let mut g = Graph::default();
        let q = make(&mut g);
        let v = g.add(
            Op::Math(Math::Rotate),
            vec![wire(q), Input::Value(Value::Vec3([1.0, 0.0, 0.0]))],
        );
        object_value(g, v, "v", &geo).vec3s().unwrap()[0]
    };
    let euler = turned(&|g| g.add(Op::Math(Math::Euler), vec![Input::Value(Value::Vec3([0.0, 90.0, 0.0]))]));
    let axis = turned(&|g| {
        g.add(
            Op::Math(Math::AxisAngle),
            vec![
                Input::Value(Value::Vec3([0.0, 1.0, 0.0])),
                Input::Value(Value::Float(90.0)),
            ],
        )
    });
    for v in [euler, axis] {
        assert!(
            (v[0]).abs() < 1e-5 && (v[1]).abs() < 1e-5 && (v[2] + 1.0).abs() < 1e-5,
            "{v:?}"
        );
    }
}

#[test]
fn a_rotation_attribute_turns_each_point() {
    let mut geo = cloud(2);
    let quarter = glam::Quat::from_rotation_z(std::f32::consts::FRAC_PI_2).to_array();
    geo.set(
        Context::Point,
        "orient",
        Attr::new(Column::Quat(Arc::new(vec![quarter; 2])), Role::None),
    );
    let mut g = Graph::default();
    let q = g.add(Op::get("orient"), vec![]);
    let p = g.add(Op::get("P"), vec![]);
    let v = g.add(Op::Math(Math::Rotate), vec![wire(q), wire(p)]);
    let g = setting_p(g, v);
    let out = run(&compile(&g, &geo).unwrap(), &geo, &no_params(), &[]).geo;
    let p1 = points(&out)[1];
    assert!(p1[0].abs() < 1e-5 && (p1[1] - 1.0).abs() < 1e-5, "{p1:?}");
}

/// Two squares side by side on the ground: one of area 1 (x 0 to 1), one of
/// area 3 (x 1 to 4), each with its number as a per-face `id`.
fn small_and_big() -> Geo {
    let pts = vec![
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
        [4.0, 0.0, 0.0],
        [4.0, 0.0, 1.0],
    ];
    let mut g = Geo::from_polygons(pts, vec![4, 4], vec![0, 1, 2, 3, 1, 4, 5, 2]);
    g.set(
        Context::Face,
        "id",
        Attr::new(Column::Float(Arc::new(vec![0.0, 1.0])), Role::None),
    );
    g
}

/// Scatter `count` places with `seed` (and `weight`), read `name` there, and
/// average it.
fn scattered_average(geo: &Geo, seed: u32, count: i32, weight: &str, name: &str) -> Column {
    let mut g = Graph::default();
    let at = g.add(
        Op::Scatter {
            seed,
            weight: weight.into(),
        },
        vec![Input::Value(Value::Int(count))],
    );
    let read = g.add(
        Op::GetDataAt {
            name: name.into(),
            context: None,
        },
        scattered_at(at),
    );
    let avg = g.add(Op::Array(ArrayOp::Average), vec![wire(read)]);
    object_value(g, avg, "avg", geo)
}

#[test]
fn scattered_places_spread_by_area_and_lie_on_the_surface() {
    let geo = small_and_big();
    // Three in four land on the big square.
    let share = scattered_average(&geo, 1, 20_000, "", "id").floats().unwrap()[0];
    assert!((share - 0.75).abs() < 0.02, "{share}");
    // On the ground, around the area-weighted centre (2, 0, 0.5).
    let c = scattered_average(&geo, 1, 20_000, "", "P").vec3s().unwrap()[0];
    assert!(
        (c[0] - 2.0).abs() < 0.05 && c[1].abs() < 1e-6 && (c[2] - 0.5).abs() < 0.02,
        "{c:?}"
    );
    // The face's normal where there are no normals: straight up or down.
    let n = scattered_average(&geo, 1, 100, "", "intrinsic:N").vec3s().unwrap()[0];
    assert!((n[1].abs() - 1.0).abs() < 1e-5, "{n:?}");
}

#[test]
fn a_weight_moves_where_places_land_and_a_seed_keeps_them() {
    let mut geo = small_and_big();
    geo.set(
        Context::Face,
        "w",
        Attr::new(Column::Float(Arc::new(vec![1.0, 0.0])), Role::None),
    );
    assert_eq!(
        scattered_average(&geo, 1, 1_000, "w", "id").floats().unwrap(),
        &[0.0],
        "none on the big square"
    );
    let a = scattered_average(&geo, 4, 50, "", "P");
    assert_eq!(
        a.vec3s(),
        scattered_average(&geo, 4, 50, "", "P").vec3s(),
        "the same seed, the same places"
    );
    assert_ne!(
        a.vec3s(),
        scattered_average(&geo, 5, 50, "", "P").vec3s(),
        "another seed, other places"
    );
}

#[test]
fn scattering_is_for_the_whole_primitive() {
    let geo = small_and_big();
    let mut g = Graph::default();
    let at = g.add(
        Op::Scatter {
            seed: 0,
            weight: String::new(),
        },
        vec![Input::Value(Value::Int(10))],
    );
    let read = g.add(
        Op::GetDataAt {
            name: "P".into(),
            context: None,
        },
        scattered_at(at),
    );
    let size = g.add(Op::Array(ArrayOp::Size), vec![wire(read)]);
    let set = g.add(Op::set("n"), vec![wire(size)]);
    g.add(
        Op::Root {
            context: Context::Point,
        },
        vec![wire(set)],
    );
    assert_eq!(compile(&g, &geo).unwrap_err().node, at);
}

#[test]
fn a_reference_input_gives_its_paths_all_or_those_listed_in_order() {
    let geo = cloud(1);
    let refs = refs_of(vec![vec![
        "/trees/pine_a".to_string(),
        "/trees/pine_b".into(),
        "/rocks/boulder".into(),
    ]]);
    let listed = |input: usize, paths: Option<Vec<&str>>| {
        let mut g = Graph::default();
        let paths = g.add(
            Op::GetReference {
                input,
                paths: paths.map(|v| v.into_iter().map(String::from).collect()),
            },
            vec![],
        );
        let size = g.add(Op::Array(ArrayOp::Size), vec![wire(paths)]);
        let set = g.add(Op::set("n"), vec![wire(size)]);
        g.add(
            Op::Root {
                context: Context::Object,
            },
            vec![wire(set)],
        );
        let out = run(&compile(&g, &geo).unwrap(), &geo, &no_params(), &refs).geo;
        out.attr(Context::Object, "n").unwrap().column.ints().unwrap()[0]
    };
    assert_eq!(listed(1, None), 3, "all of them");
    assert_eq!(
        listed(1, Some(vec!["/rocks/boulder", "/trees/pine_a", "/nowhere"])),
        2,
        "those listed that are there"
    );
    assert_eq!(listed(2, None), 0, "nothing wired there");
}

#[test]
fn which_outputs_are_arrays() {
    let mut g = Graph::default();
    let one = random(&mut g, 0, Value::Float(0.0), Value::Float(1.0), 0);
    let many = random(&mut g, 0, Value::Float(0.0), Value::Float(1.0), 5);
    let twice = g.add(
        Op::Math(Math::Multiply),
        vec![wire(many), Input::Value(Value::Float(2.0))],
    );
    let size = g.add(Op::Array(ArrayOp::Size), vec![wire(twice)]);
    let at = g.add(
        Op::Scatter {
            seed: 0,
            weight: String::new(),
        },
        vec![Input::Value(Value::Int(3))],
    );
    let paths = g.add(Op::GetReference { input: 1, paths: None }, vec![]);
    let arrays = super::output_arrays(&g);
    assert_eq!(
        [
            arrays[one],
            arrays[many],
            arrays[twice],
            arrays[size],
            arrays[at],
            arrays[paths]
        ],
        [false, true, true, false, true, true]
    );
}

/// Scatter's three outputs: its positions and normals are Get Data at Samples
/// of `P` and `N` at its samples.
#[test]
fn scatter_gives_positions_normals_and_samples() {
    let geo = small_and_big();
    let read = |output: usize, name: Option<&str>| {
        let mut g = Graph::default();
        let at = g.add(
            Op::Scatter {
                seed: 3,
                weight: String::new(),
            },
            vec![Input::Value(Value::Int(200))],
        );
        let v = match name {
            Some(n) => g.add(
                Op::GetDataAt {
                    name: n.into(),
                    context: None,
                },
                scattered_at(at),
            ),
            None => g.add(Op::Array(ArrayOp::Average), vec![Input::Wire { node: at, output }]),
        };
        let v = if name.is_some() {
            g.add(Op::Array(ArrayOp::Average), vec![wire(v)])
        } else {
            v
        };
        object_value(g, v, "v", &geo).vec3s().unwrap()[0]
    };
    assert_eq!(
        read(SCATTER_POSITIONS, None),
        read(SCATTER_POLYGONS, Some("P")),
        "positions are P at the samples"
    );
    assert_eq!(
        read(SCATTER_NORMALS, None),
        read(SCATTER_POLYGONS, Some("intrinsic:N")),
        "normals are N at the samples"
    );
    // A position is not a sample: Get Data at Samples refuses it.
    let mut g = Graph::default();
    let at = g.add(
        Op::Scatter {
            seed: 3,
            weight: String::new(),
        },
        vec![Input::Value(Value::Int(5))],
    );
    let bad = g.add(
        Op::GetDataAt {
            name: "P".into(),
            context: None,
        },
        vec![Input::Wire {
            node: at,
            output: SCATTER_POSITIONS,
        }],
    );
    let set = g.add(Op::set("v"), vec![wire(bad)]);
    g.add(
        Op::Root {
            context: Context::Object,
        },
        vec![wire(set)],
    );
    assert_eq!(compile(&g, &geo).unwrap_err().node, bad);
}

/// Random Orientation: one per element of the normals it is given, +Y along
/// each normal, turned about it at random; the same for the same seed.
#[test]
fn random_orientations_follow_the_normals() {
    let geo = small_and_big();
    let make = |seed: u32| {
        let mut g = Graph::default();
        let at = g.add(
            Op::Scatter {
                seed: 1,
                weight: String::new(),
            },
            vec![Input::Value(Value::Int(300))],
        );
        let turn = g.add(
            Op::RandomOrientation { seed },
            vec![
                Input::Wire {
                    node: at,
                    output: SCATTER_NORMALS,
                },
                Input::Value(Value::Vec3([0.0, 360.0, 0.0])),
                Input::Value(Value::Int(0)),
                Input::Value(Value::Int(0)),
            ],
        );
        let protos = g.add(Op::GetReference { input: 1, paths: None }, vec![]);
        let inst = g.add(
            Op::Instancer {
                path: "scatter".into(),
                seed: 0,
            },
            vec![
                Input::Wire {
                    node: at,
                    output: SCATTER_POSITIONS,
                },
                wire(protos),
                Input::Value(Value::Int(0)),
                wire(turn),
                Input::Value(Value::Float(1.0)),
            ],
        );
        g.add(
            Op::Root {
                context: Context::Object,
            },
            vec![wire(inst)],
        );
        run(
            &compile(&g, &geo).unwrap(),
            &geo,
            &no_params(),
            &refs_of(vec![vec!["/p".to_string()]]),
        )
        .instances
        .remove(0)
    };
    let a = make(4);
    assert_eq!(a.orientations.len(), 300);
    for q in &a.orientations {
        let up = glam::Quat::from_array(*q) * glam::Vec3::Y;
        assert!((up.y.abs() - 1.0).abs() < 1e-4, "{up:?}");
    }
    assert_eq!(a, make(4), "the same seed, the same turns");
    assert_ne!(a.orientations, make(5).orientations);
}

#[test]
fn the_instancer_makes_usds_point_instancer_from_its_inputs() {
    let geo = small_and_big();
    let refs = refs_of(vec![vec!["/assets/pine".to_string(), "/assets/rock".into()]]);
    let mut g = Graph::default();
    let at = g.add(
        Op::Scatter {
            seed: 2,
            weight: String::new(),
        },
        vec![Input::Value(Value::Int(500))],
    );
    let protos = g.add(Op::GetReference { input: 1, paths: None }, vec![]);
    // Scales: an array of random numbers, one per instance.
    let scales = random(&mut g, 9, Value::Float(0.5), Value::Float(2.0), 500);
    let inst = g.add(
        Op::Instancer {
            path: "/set/scatter".into(),
            seed: 5,
        },
        vec![
            Input::Wire {
                node: at,
                output: SCATTER_POSITIONS,
            },
            wire(protos),
            Input::Value(Value::Int(-1)),
            Input::Value(Value::Quat([0.0, 0.0, 0.0, 1.0])),
            wire(scales),
        ],
    );
    g.add(
        Op::Root {
            context: Context::Object,
        },
        vec![wire(inst)],
    );
    let ran = run(&compile(&g, &geo).unwrap(), &geo, &no_params(), &refs);
    let i = &ran.instances[0];
    assert_eq!(
        (i.path.as_str(), i.positions.len(), i.prototypes.len()),
        ("/set/scatter", 500, 2)
    );
    assert_eq!(i.prototypes_input, Some(1), "their paths are reference 1's");
    assert_eq!(
        (i.proto_indices.len(), i.orientations.len(), i.scales.len()),
        (500, 500, 500),
        "every array as long as the positions"
    );
    // Both prototypes picked at random; every one on the ground; a number scales evenly.
    assert!(i.proto_indices.contains(&0) && i.proto_indices.contains(&1));
    assert!(i.positions.iter().all(|p| p[1].abs() < 1e-6));
    assert!(i
        .scales
        .iter()
        .all(|s| (0.5..=2.0).contains(&s[0]) && s[0] == s[1] && s[1] == s[2]));
    assert!(
        i.orientations.iter().all(|q| *q == [0.0, 0.0, 0.0, 1.0]),
        "one rotation for all"
    );
    assert_eq!(
        run(&compile(&g, &geo).unwrap(), &geo, &no_params(), &refs).instances,
        ran.instances,
        "the same seeds, the same instances"
    );
}

#[test]
fn the_instancer_is_for_object_graphs_and_wants_positions_and_paths() {
    let geo = small_and_big();
    let make = |context: Context, output: usize, protos_are_paths: bool| {
        let mut g = Graph::default();
        let at = g.add(
            Op::Scatter {
                seed: 0,
                weight: String::new(),
            },
            vec![Input::Value(Value::Int(5))],
        );
        let protos = if protos_are_paths {
            g.add(Op::GetReference { input: 1, paths: None }, vec![])
        } else {
            at
        };
        let inst = g.add(
            Op::Instancer {
                path: "i".into(),
                seed: 0,
            },
            vec![
                Input::Wire { node: at, output },
                wire(protos),
                Input::Value(Value::Int(-1)),
                Input::Value(Value::Quat([0.0, 0.0, 0.0, 1.0])),
                Input::Value(Value::Float(1.0)),
            ],
        );
        g.add(Op::Root { context }, vec![wire(inst)]);
        (compile(&g, &geo).err().map(|e| e.node), inst)
    };
    let (err, inst) = make(Context::Object, SCATTER_POSITIONS, false);
    assert_eq!(err, Some(inst), "positions are not prototypes");
    // Each graph's own Instancer: with Get Reference added, it is one node further on.
    let (err, inst) = make(Context::Object, SCATTER_POLYGONS, true);
    assert_eq!(err, Some(inst), "samples are not positions");
    assert!(make(Context::Object, SCATTER_POSITIONS, true).0.is_none());
}

/// A per-face graph's value of `out` (a node), set as `name`.
fn face_value(mut g: Graph, out: usize, geo: &Geo) -> Column {
    let set = g.add(Op::set("v"), vec![wire(out)]);
    g.add(Op::Root { context: Context::Face }, vec![wire(set)]);
    let out = run(&compile(&g, geo).unwrap(), geo, &no_params(), &[]).geo;
    out.attr(Context::Face, "v").unwrap().column.clone()
}

/// Get Array Data per face: its point numbers (ptIndices), how many, the first;
/// its points' positions, worked on item by item, then averaged.
#[test]
fn get_array_data_keeps_what_each_face_touches() {
    let geo = small_and_big();
    let list = |g: &mut Graph, name: &str, from: Option<Context>| {
        g.add(
            Op::GetArrayData {
                name: name.into(),
                context: from,
            },
            vec![],
        )
    };
    // How many, and the first of each: faces 0 1 2 3 and 1 4 5 2.
    let mut g = Graph::default();
    let ix = list(&mut g, "intrinsic:ptIndices", None);
    let size = g.add(Op::Array(ArrayOp::Size), vec![wire(ix)]);
    assert_eq!(face_value(g, size, &geo).ints().unwrap(), &[4, 4]);
    let mut g = Graph::default();
    let ix = list(&mut g, "intrinsic:ptIndices", None);
    let second = g.add(Op::Array(ArrayOp::Element), vec![wire(ix), Input::Value(Value::Int(1))]);
    assert_eq!(face_value(g, second, &geo).ints().unwrap(), &[1, 4]);
    // The points' positions doubled, item by item, then averaged: twice
    // the face's centre.
    let mut g = Graph::default();
    let p = list(&mut g, "P", Some(Context::Point));
    let twice = g.add(Op::Math(Math::Multiply), vec![wire(p), Input::Value(Value::Float(2.0))]);
    let avg = g.add(Op::Array(ArrayOp::Average), vec![wire(twice)]);
    let c = face_value(g, avg, &geo).vec3s().unwrap().to_vec();
    assert!((c[0][0] - 1.0).abs() < 1e-5 && (c[0][2] - 1.0).abs() < 1e-5, "{c:?}");
    assert!((c[1][0] - 5.0).abs() < 1e-5, "{c:?}");
    // A per-face value meets each item: the points' x plus the face's id.
    let mut g = Graph::default();
    let p = list(&mut g, "P", Some(Context::Point));
    let id = g.add(Op::get("id"), vec![]);
    let x = g.add(
        Op::Math(Math::Dot),
        vec![wire(p), Input::Value(Value::Vec3([1.0, 0.0, 0.0]))],
    );
    let plus = g.add(Op::Math(Math::Add), vec![wire(x), wire(id)]);
    let sum = g.add(Op::Array(ArrayOp::Sum), vec![wire(plus)]);
    assert_eq!(
        face_value(g, sum, &geo).floats().unwrap(),
        &[2.0, 14.0],
        "0+1+1+0, then 1+4+4+1 plus 4 x 1"
    );
    // A list is stored as a list attribute (Set Data keeps lists).
    let mut g = Graph::default();
    let ix = list(&mut g, "intrinsic:ptIndices", None);
    let set = g.add(Op::set("v"), vec![wire(ix)]);
    g.add(Op::Root { context: Context::Face }, vec![wire(set)]);
    let plan = compile(&g, &geo).unwrap();
    assert!(plan.writes.iter().any(|w| w.name == "v" && w.list), "{:?}", plan.writes);
}

/// In an Object graph, Get Array Data gives every value as the graph's array; a
/// Count takes an array's length.
#[test]
fn an_object_graph_reads_every_value_and_a_count_takes_an_arrays_length() {
    let geo = small_and_big();
    let mut g = Graph::default();
    let p = g.add(
        Op::GetArrayData {
            name: "P".into(),
            context: None,
        },
        vec![],
    );
    let size = g.add(Op::Array(ArrayOp::Size), vec![wire(p)]);
    assert_eq!(object_value(g, size, "n", &geo).ints().unwrap(), &[6]);
    let mut g = Graph::default();
    let at = g.add(
        Op::Scatter {
            seed: 0,
            weight: String::new(),
        },
        vec![Input::Value(Value::Int(37))],
    );
    let r = g.add(
        Op::Random { seed: 0 },
        vec![
            Input::Value(Value::Float(0.0)),
            Input::Value(Value::Float(1.0)),
            Input::Wire {
                node: at,
                output: SCATTER_POSITIONS,
            },
            Input::Value(Value::Int(0)),
        ],
    );
    let size = g.add(Op::Array(ArrayOp::Size), vec![wire(r)]);
    assert_eq!(
        object_value(g, size, "n", &geo).ints().unwrap(),
        &[37],
        "as many as the positions"
    );
}

/// Compose: a vector from numbers per point (an int taken as a number), a 4D
/// vector from P and a number, a rotation made unit.
#[test]
fn compose_makes_vectors_from_their_parts() {
    use super::graph::Compose;
    let geo = cloud(3);
    let run_point = |g: &mut Graph, out: usize| {
        let set = g.add(Op::set("v"), vec![wire(out)]);
        g.add(
            Op::Root {
                context: Context::Point,
            },
            vec![wire(set)],
        );
        run(&compile(g, &geo).unwrap(), &geo, &no_params(), &[])
            .geo
            .attr(Context::Point, "v")
            .unwrap()
            .column
            .clone()
    };
    let mut g = Graph::default();
    let heat = g.add(Op::get("heat"), vec![]);
    let v = g.add(
        Op::Compose(Compose::Vec3),
        vec![wire(heat), Input::Value(Value::Int(2)), Input::Value(Value::Float(0.5))],
    );
    assert_eq!(
        run_point(&mut g, v).vec3s().unwrap(),
        &[[0.0, 2.0, 0.5], [1.0, 2.0, 0.5], [2.0, 2.0, 0.5]]
    );
    let mut g = Graph::default();
    let p = g.add(Op::get("P"), vec![]);
    let v = g.add(
        Op::Compose(Compose::Vec3W),
        vec![wire(p), Input::Value(Value::Float(1.0))],
    );
    assert_eq!(run_point(&mut g, v).vec4s().unwrap()[2], [2.0, 0.0, 0.0, 1.0]);
    let mut g = Graph::default();
    let q = g.add(
        Op::Compose(Compose::Quat),
        vec![
            Input::Value(Value::Float(0.0)),
            Input::Value(Value::Float(0.0)),
            Input::Value(Value::Float(0.0)),
            Input::Value(Value::Float(2.0)),
        ],
    );
    assert_eq!(
        object_value(g, q, "q", &geo).quats().unwrap(),
        &[[0.0, 0.0, 0.0, 1.0]],
        "made unit"
    );
    // A part of the wrong type says so on the node.
    let mut g = Graph::default();
    let p = g.add(Op::get("P"), vec![]);
    let bad = g.add(
        Op::Compose(Compose::Vec2),
        vec![wire(p), Input::Value(Value::Float(0.0))],
    );
    let set = g.add(Op::set("v"), vec![wire(bad)]);
    g.add(
        Op::Root {
            context: Context::Point,
        },
        vec![wire(set)],
    );
    assert_eq!(compile(&g, &geo).unwrap_err().node, bad);
}

/// Decompose: P's parts per point, each its own output; a 4D vector into its 3D
/// part and W; a rotation into its axis and angle in degrees.
#[test]
fn decompose_takes_vectors_apart_one_output_each() {
    use super::graph::{Compose, Decompose};
    let geo = cloud(3);
    // P's x plus 10 times its z, from two outputs of one Decompose.
    let mut g = Graph::default();
    let p = g.add(Op::get("P"), vec![]);
    let parts = g.add(Op::Decompose(Decompose::Vec3), vec![wire(p)]);
    let z10 = g.add(
        Op::Math(Math::Multiply),
        vec![Input::Wire { node: parts, output: 2 }, Input::Value(Value::Float(10.0))],
    );
    let sum = g.add(
        Op::Math(Math::Add),
        vec![Input::Wire { node: parts, output: 0 }, wire(z10)],
    );
    let set = g.add(Op::set("v"), vec![wire(sum)]);
    g.add(
        Op::Root {
            context: Context::Point,
        },
        vec![wire(set)],
    );
    let out = run(&compile(&g, &geo).unwrap(), &geo, &no_params(), &[]).geo;
    assert_eq!(
        out.attr(Context::Point, "v").unwrap().column.floats().unwrap(),
        &[0.0, 1.0, 2.0]
    );
    // A 4D vector's W, after its XYZ.
    let mut g = Graph::default();
    let v4 = g.add(Op::Constant(Value::Vec4([1.0, 2.0, 3.0, 4.0])), vec![]);
    let parts = g.add(Op::Decompose(Decompose::Vec4W), vec![wire(v4)]);
    let w = g.add(
        Op::Math(Math::Add),
        vec![Input::Wire { node: parts, output: 1 }, Input::Value(Value::Float(0.0))],
    );
    assert_eq!(object_value(g, w, "w", &geo).floats().unwrap(), &[4.0]);
    // 90 degrees about Y, back as its axis and angle.
    let mut g = Graph::default();
    let q = g.add(
        Op::Math(Math::AxisAngle),
        vec![
            Input::Value(Value::Vec3([0.0, 1.0, 0.0])),
            Input::Value(Value::Float(90.0)),
        ],
    );
    let parts = g.add(Op::Decompose(Decompose::AxisAngle), vec![wire(q)]);
    let angle = g.add(
        Op::Math(Math::Add),
        vec![Input::Wire { node: parts, output: 1 }, Input::Value(Value::Float(0.0))],
    );
    let a = object_value(g, angle, "a", &geo).floats().unwrap()[0];
    assert!((a - 90.0).abs() < 1e-3, "{a}");
    // Composed and taken apart again: the same numbers.
    let mut g = Graph::default();
    let v = g.add(
        Op::Compose(Compose::Vec2),
        vec![Input::Value(Value::Float(3.0)), Input::Value(Value::Float(5.0))],
    );
    let parts = g.add(Op::Decompose(Decompose::Vec2), vec![wire(v)]);
    let y = g.add(
        Op::Math(Math::Add),
        vec![Input::Wire { node: parts, output: 1 }, Input::Value(Value::Float(0.0))],
    );
    assert_eq!(object_value(g, y, "y", &geo).floats().unwrap(), &[5.0]);
}

/// A quad, two metres square, flat at y = 0, centred on the origin, with a UV
/// per corner.
fn floor() -> Geo {
    let mut g = Geo::from_polygons(
        vec![[-1.0, 0.0, -1.0], [1.0, 0.0, -1.0], [1.0, 0.0, 1.0], [-1.0, 0.0, 1.0]],
        vec![4],
        vec![0, 1, 2, 3],
    );
    g.set(
        Context::Corner,
        "uv",
        Attr::new(
            Column::Vec2(Arc::new(vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]])),
            Role::TexCoord,
        ),
    );
    g
}

/// One reference input holding the floor at `/set/floor`, placed at `world`.
fn floor_input(world: glam::Mat4) -> Vec<Reference> {
    vec![Reference {
        paths: vec!["/set".into(), "/set/floor".into()],
        meshes: vec![super::RefMesh {
            path: "/set/floor".into(),
            world,
            geo: super::RefGeo::ready(Arc::new(floor())),
        }],
    }]
}

/// Near Points on the graph's own points: each point's nearest other (the
/// second found, itself the first) and how far it is; how many within a
/// radius; and one origin for all in an Object graph, an array.
#[test]
fn near_points_among_its_own() {
    use super::NEAR_DISTANCES;
    // Along X at 0, 1, 4, 9, 16, 25: each one's nearest other is the one
    // before it (0's is 1).
    let geo = Geo::from_points((0..6).map(|i| [(i * i) as f32, 0.0, 0.0]).collect());
    let mut g = Graph::default();
    let p = g.add(Op::get("P"), vec![]);
    let near = g.add(
        Op::NearPoints,
        vec![
            Input::Value(Value::Float(0.0)),
            wire(p),
            Input::Value(Value::Float(0.0)),
            Input::Value(Value::Int(3)),
        ],
    );
    let other = g.add(
        Op::Array(ArrayOp::Element),
        vec![wire(near), Input::Value(Value::Int(1))],
    );
    let how_far = g.add(
        Op::Array(ArrayOp::Element),
        vec![
            Input::Wire {
                node: near,
                output: NEAR_DISTANCES,
            },
            Input::Value(Value::Int(1)),
        ],
    );
    let within = g.add(
        Op::NearPoints,
        vec![
            Input::Value(Value::Float(0.0)),
            wire(p),
            Input::Value(Value::Float(3.5)),
            Input::Value(Value::Int(0)),
        ],
    );
    let size = g.add(Op::Array(ArrayOp::Size), vec![wire(within)]);
    // Where each one found is (Get Data at the list as its Index), the
    // nearest other's; and at one number, the last point's.
    let at_index = || Op::GetDataAtIndex {
        name: "P".into(),
        context: None,
    };
    let at = g.add(at_index(), vec![wire(near)]);
    let other_p = g.add(Op::Array(ArrayOp::Element), vec![wire(at), Input::Value(Value::Int(1))]);
    let last = g.add(at_index(), vec![Input::Value(Value::Int(5))]);
    let sets = [
        ("other", other),
        ("far", how_far),
        ("within", size),
        ("otherP", other_p),
        ("last", last),
    ]
    .map(|(name, v)| g.add(Op::set(name), vec![wire(v)]));
    g.add(
        Op::Root {
            context: Context::Point,
        },
        sets.iter().map(|&s| wire(s)).collect(),
    );
    let out = run(&compile(&g, &geo).unwrap(), &geo, &no_params(), &[]).geo;
    let ints = |name: &str| {
        out.attr(Context::Point, name)
            .and_then(|a| a.column.ints())
            .unwrap()
            .to_vec()
    };
    assert_eq!(ints("other"), vec![1, 0, 1, 2, 3, 4]);
    let far = out.attr(Context::Point, "far").and_then(|a| a.column.floats()).unwrap();
    assert_eq!(far, &[1.0, 1.0, 3.0, 5.0, 7.0, 9.0]);
    // Within 3.5: 0 has 0 and 1; 1 has 0, 1 and 4; 4 has 1 and 4; the rest
    // themselves.
    assert_eq!(ints("within"), vec![2, 3, 2, 1, 1, 1]);
    let xs = |name: &str| -> Vec<f32> {
        out.attr(Context::Point, name)
            .and_then(|a| a.column.vec3s())
            .unwrap()
            .iter()
            .map(|v| v[0])
            .collect()
    };
    assert_eq!(xs("otherP"), vec![1.0, 0.0, 1.0, 4.0, 9.0, 16.0]);
    assert_eq!(xs("last"), vec![25.0; 6]);

    // In an Object graph, one origin: the two nearest, an array.
    let mut g = Graph::default();
    let near = g.add(
        Op::NearPoints,
        vec![
            Input::Value(Value::Float(0.0)),
            Input::Value(Value::Vec3([10.0, 0.0, 0.0])),
            Input::Value(Value::Float(0.0)),
            Input::Value(Value::Int(2)),
        ],
    );
    let first = g.add(
        Op::Array(ArrayOp::Element),
        vec![wire(near), Input::Value(Value::Int(0))],
    );
    let size = g.add(Op::Array(ArrayOp::Size), vec![wire(near)]);
    let sets = [("first", first), ("n", size)].map(|(name, v)| g.add(Op::set(name), vec![wire(v)]));
    g.add(
        Op::Root {
            context: Context::Object,
        },
        sets.iter().map(|&s| wire(s)).collect(),
    );
    let out = run(&compile(&g, &geo).unwrap(), &geo, &no_params(), &[]).geo;
    let one = |name: &str| out.attr(Context::Object, name).and_then(|a| a.column.ints()).unwrap()[0];
    assert_eq!((one("first"), one("n")), (3, 2), "9 is nearest 10, then 16");
}

/// Lists stored with Set Data: Near Points' lists kept per point (a capture),
/// as long as the longest, the shorter padded (-1 for an int); read back with
/// Get Array Data by a later graph with no search (a deform), and one
/// element's list at an Index (Get Array Data at an Index alone).
#[test]
fn lists_are_stored_and_read_back() {
    use super::NEAR_POINTS;
    let geo = Geo::from_points((0..6).map(|i| [(i * i) as f32, 0.0, 0.0]).collect());
    // The capture: the 3 nearest, and every one within 3.5.
    let mut g = Graph::default();
    let p = g.add(Op::get("P"), vec![]);
    let near = |g: &mut Graph, radius: f32, count: i32| {
        g.add(
            Op::NearPoints,
            vec![
                Input::Value(Value::Float(0.0)),
                wire(p),
                Input::Value(Value::Float(radius)),
                Input::Value(Value::Int(count)),
            ],
        )
    };
    let (three, within) = (near(&mut g, 0.0, 3), near(&mut g, 3.5, 0));
    let keep = |g: &mut Graph, name: &str, from: usize| {
        g.add(
            Op::set(name),
            vec![Input::Wire {
                node: from,
                output: NEAR_POINTS,
            }],
        )
    };
    let sets = [keep(&mut g, "near", three), keep(&mut g, "within", within)];
    g.add(
        Op::Root {
            context: Context::Point,
        },
        sets.iter().map(|&s| wire(s)).collect(),
    );
    let captured = run(&compile(&g, &geo).unwrap(), &geo, &no_params(), &[]).geo;
    captured.validate().unwrap();
    let near_attr = captured.attr(Context::Point, "near").unwrap();
    assert_eq!(near_attr.element_size, 3);
    assert_eq!(&near_attr.column.ints().unwrap()[3..6], &[1, 0, 2], "point 1's");
    let within_attr = captured.attr(Context::Point, "within").unwrap();
    assert_eq!(within_attr.element_size, 3, "the longest: point 1's three");
    assert_eq!(&within_attr.column.ints().unwrap()[9..12], &[3, -1, -1], "padded");

    // The deform: each point's nearest other, read from the stored list.
    let mut g = Graph::default();
    let list = g.add(
        Op::GetArrayData {
            name: "near".into(),
            context: None,
        },
        vec![],
    );
    let other = g.add(
        Op::Array(ArrayOp::Element),
        vec![wire(list), Input::Value(Value::Int(1))],
    );
    let size = g.add(Op::Array(ArrayOp::Size), vec![wire(list)]);
    let sets = [("other", other), ("n", size)].map(|(name, v)| g.add(Op::set(name), vec![wire(v)]));
    g.add(
        Op::Root {
            context: Context::Point,
        },
        sets.iter().map(|&s| wire(s)).collect(),
    );
    let out = run(&compile(&g, &captured).unwrap(), &captured, &no_params(), &[]).geo;
    let ints = |name: &str| {
        out.attr(Context::Point, name)
            .and_then(|a| a.column.ints())
            .unwrap()
            .to_vec()
    };
    assert_eq!(ints("other"), vec![1, 0, 1, 2, 3, 4]);
    assert_eq!(ints("n"), vec![3; 6]);
    // Get Data of a list: refused, pointing at Get Array Data.
    let mut g = Graph::default();
    let read = g.add(Op::get("near"), vec![]);
    let set = g.add(Op::set("x"), vec![wire(read)]);
    g.add(
        Op::Root {
            context: Context::Point,
        },
        vec![wire(set)],
    );
    assert!(compile(&g, &captured).unwrap_err().message.contains("Get Array Data"));

    // One element's list, at an Index alone, in an Object graph.
    let mut g = Graph::default();
    let at = g.add(
        Op::GetArrayDataAtIndex {
            name: "near".into(),
            context: None,
        },
        vec![Input::Value(Value::Int(1))],
    );
    let first = g.add(Op::Array(ArrayOp::Element), vec![wire(at), Input::Value(Value::Int(2))]);
    let set = g.add(Op::set("third"), vec![wire(first)]);
    g.add(
        Op::Root {
            context: Context::Object,
        },
        vec![wire(set)],
    );
    let out = run(&compile(&g, &captured).unwrap(), &captured, &no_params(), &[]).geo;
    let third = out
        .attr(Context::Object, "third")
        .and_then(|a| a.column.ints())
        .unwrap()[0];
    assert_eq!(third, 2, "point 1's third nearest: point 2");
}

/// Each point to the nearest place on the floor: Closest Point on Surface (the
/// group names the mesh below it), then P read there, in the graph's space, the
/// floor's placement taken in.
#[test]
fn closest_point_on_a_reference_mesh() {
    let geo = Geo::from_points(vec![[0.25, 3.0, 0.5], [5.0, 1.0, 0.0], [-0.5, -2.0, -0.5]]);
    let mut g = Graph::default();
    let paths = g.add(
        Op::GetReference {
            input: 1,
            paths: Some(vec!["/set".into()]),
        },
        vec![],
    );
    let p = g.add(Op::get("P"), vec![]);
    let near = g.add(
        Op::ClosestPoint,
        vec![wire(paths), wire(p), Input::Value(Value::Float(0.0))],
    );
    let at = g.add(
        Op::GetDataAt {
            name: "P".into(),
            context: None,
        },
        closest_at(near),
    );
    let far = g.add(
        Op::set("far"),
        vec![Input::Wire {
            node: near,
            output: super::CLOSEST_DISTANCE,
        }],
    );
    let set = g.add(Op::set("P"), vec![wire(at)]);
    g.add(
        Op::Root {
            context: Context::Point,
        },
        vec![wire(set), wire(far)],
    );
    let refs = floor_input(glam::Mat4::from_translation(glam::Vec3::new(0.0, -1.0, 0.0)));
    let plan = super::compile_with(&g, &geo, &refs).unwrap();
    let out = run(&plan, &geo, &no_params(), &refs).geo;
    let want = [[0.25, -1.0, 0.5], [1.0, -1.0, 0.0], [-0.5, -1.0, -0.5]];
    for (got, want) in points(&out).iter().zip(want) {
        for k in 0..3 {
            assert!((got[k] - want[k]).abs() < 1e-5, "{got:?} vs {want:?}");
        }
    }
    let far = out.attr(Context::Point, "far").and_then(|a| a.column.floats()).unwrap();
    assert!(
        (far[0] - 4.0).abs() < 1e-5 && (far[1] - (16.0f32 + 4.0).sqrt()).abs() < 1e-5 && (far[2] - 1.0).abs() < 1e-5,
        "{far:?}"
    );

    // The graph's primitive placed too: the floor is taken into its space.
    let moved = super::run_in(
        &plan,
        &geo,
        glam::Mat4::from_translation(glam::Vec3::new(0.0, 2.0, 0.0)),
        &no_params(),
        &refs,
    )
    .geo;
    assert!((points(&moved)[0][1] - -3.0).abs() < 1e-5, "{:?}", points(&moved)[0]);
}

/// Closest Point on a surface big enough that its search index is built in
/// parallel, from many batches, the graph run again and again on eight of
/// rayon's threads: a batch that built the index would wait on rayon, run
/// another batch meanwhile and wait for the same index on the same thread,
/// never returning. The index is made before the batches; the test fails
/// (rather than hanging) when a run takes too long.
#[test]
fn a_big_surface_searched_from_many_batches_never_hangs() {
    let n = 120;
    let mut ps = vec![];
    for j in 0..=n {
        for i in 0..=n {
            ps.push([i as f32, 0.0, j as f32]);
        }
    }
    let mut corners = vec![];
    for j in 0..n {
        for i in 0..n {
            let a = j * (n + 1) + i;
            corners.extend([a, a + 1, a + n + 2, a + n + 1]);
        }
    }
    let floor = Geo::from_polygons(ps, vec![4; (n * n) as usize], corners);
    let refs = vec![Reference {
        paths: vec!["/floor".into()],
        meshes: vec![super::RefMesh {
            path: "/floor".into(),
            world: glam::Mat4::IDENTITY,
            geo: super::RefGeo::ready(Arc::new(floor)),
        }],
    }];
    let geo = Geo::from_points(
        (0..40_000)
            .map(|i| [(i % 200) as f32 * 0.6, 1.0, (i / 200) as f32 * 0.6])
            .collect(),
    );
    let mut g = Graph::default();
    let paths = g.add(
        Op::GetReference {
            input: 1,
            paths: Some(vec!["/floor".into()]),
        },
        vec![],
    );
    let p = g.add(Op::get("P"), vec![]);
    let near = g.add(
        Op::ClosestPoint,
        vec![wire(paths), wire(p), Input::Value(Value::Float(0.0))],
    );
    let at = g.add(
        Op::GetDataAt {
            name: "P".into(),
            context: None,
        },
        closest_at(near),
    );
    let set = g.add(Op::set("P"), vec![wire(at)]);
    g.add(
        Op::Root {
            context: Context::Point,
        },
        vec![wire(set)],
    );
    let plan = super::compile_with(&g, &geo, &refs).unwrap();
    let (done, finished) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let pool = rayon::ThreadPoolBuilder::new().num_threads(8).build().unwrap();
        pool.install(|| {
            for _ in 0..300 {
                let out = run(&plan, &geo, &no_params(), &refs).geo;
                assert!(points(&out).iter().all(|q| q[1].abs() < 1e-5));
            }
        });
        let _ = done.send(());
    });
    let ran = finished.recv_timeout(std::time::Duration::from_secs(120));
    assert_ne!(
        ran,
        Err(std::sync::mpsc::RecvTimeoutError::Timeout),
        "searching from many batches hung"
    );
    assert_eq!(ran, Ok(()), "a run went wrong");
}

/// Within a radius only: beyond it, a sample of nothing (P reads zero) at the
/// radius; the UVs there blended from the corners.
#[test]
fn closest_point_within_a_radius_and_uvs_there() {
    let geo = Geo::from_points(vec![[0.0, 0.5, 0.0], [0.0, 5.0, 0.0]]);
    let mut g = Graph::default();
    let paths = g.add(Op::GetReference { input: 1, paths: None }, vec![]);
    let p = g.add(Op::get("P"), vec![]);
    let near = g.add(
        Op::ClosestPoint,
        vec![wire(paths), wire(p), Input::Value(Value::Float(1.0))],
    );
    let uv = g.add(
        Op::GetDataAt {
            name: "uv".into(),
            context: None,
        },
        closest_at(near),
    );
    let set_uv = g.add(Op::set("st"), vec![wire(uv)]);
    let far = g.add(
        Op::set("far"),
        vec![Input::Wire {
            node: near,
            output: super::CLOSEST_DISTANCE,
        }],
    );
    g.add(
        Op::Root {
            context: Context::Point,
        },
        vec![wire(set_uv), wire(far)],
    );
    let refs = floor_input(glam::Mat4::IDENTITY);
    let out = run(
        &super::compile_with(&g, &geo, &refs).unwrap(),
        &geo,
        &no_params(),
        &refs,
    )
    .geo;
    let st = out.attr(Context::Point, "st").and_then(|a| a.column.vec2s()).unwrap();
    assert!((st[0][0] - 0.5).abs() < 1e-5 && (st[0][1] - 0.5).abs() < 1e-5, "{st:?}");
    assert_eq!(st[1], [0.0, 0.0], "nothing within the radius: zero");
    let far = out.attr(Context::Point, "far").and_then(|a| a.column.floats()).unwrap();
    assert_eq!(far[1], 1.0);
}

/// Get Array Data at Samples: the face the sample is on, its points kept as a
/// list (four for the quad), their positions averaged back to its middle; a
/// sample of nothing gives an empty list.
#[test]
fn array_data_at_samples() {
    let geo = Geo::from_points(vec![[0.3, 1.0, 0.2]]);
    let mut g = Graph::default();
    let paths = g.add(Op::GetReference { input: 1, paths: None }, vec![]);
    let p = g.add(Op::get("P"), vec![]);
    let near = g.add(
        Op::ClosestPoint,
        vec![wire(paths), wire(p), Input::Value(Value::Float(0.0))],
    );
    let ids = g.add(
        Op::GetArrayDataAt {
            name: "intrinsic:ptIndices".into(),
            context: None,
        },
        closest_at(near),
    );
    let n = g.add(Op::Array(ArrayOp::Size), vec![wire(ids)]);
    let pts = g.add(
        Op::GetArrayDataAt {
            name: "P".into(),
            context: None,
        },
        closest_at(near),
    );
    let mid = g.add(Op::Array(ArrayOp::Average), vec![wire(pts)]);
    let set_n = g.add(Op::set("n"), vec![wire(n)]);
    let set_mid = g.add(Op::set("mid"), vec![wire(mid)]);
    g.add(
        Op::Root {
            context: Context::Point,
        },
        vec![wire(set_n), wire(set_mid)],
    );
    let refs = floor_input(glam::Mat4::from_translation(glam::Vec3::new(1.0, 0.0, 0.0)));
    let out = run(
        &super::compile_with(&g, &geo, &refs).unwrap(),
        &geo,
        &no_params(),
        &refs,
    )
    .geo;
    assert_eq!(
        out.attr(Context::Point, "n").and_then(|a| a.column.ints()).unwrap(),
        &[4]
    );
    let mid = out.attr(Context::Point, "mid").and_then(|a| a.column.vec3s()).unwrap()[0];
    assert!(
        (mid[0] - 1.0).abs() < 1e-5 && mid[1].abs() < 1e-5 && mid[2].abs() < 1e-5,
        "{mid:?}"
    );
}

/// What it does not take: paths that are not Get Reference's, an origin that is
/// not a vector.
#[test]
fn closest_point_says_what_it_takes() {
    let geo = Geo::from_points(vec![[0.0; 3]]);
    let mut g = Graph::default();
    let p = g.add(Op::get("P"), vec![]);
    let near = g.add(
        Op::ClosestPoint,
        vec![wire(p), wire(p), Input::Value(Value::Float(0.0))],
    );
    let at = g.add(
        Op::GetDataAt {
            name: "P".into(),
            context: None,
        },
        closest_at(near),
    );
    let set = g.add(Op::set("P"), vec![wire(at)]);
    g.add(
        Op::Root {
            context: Context::Point,
        },
        vec![wire(set)],
    );
    let e = compile(&g, &geo).unwrap_err();
    assert!(e.message.contains("Get Reference"), "{}", e.message);
}

/// A frame built by hand at each sample, as a binding deformer builds it: the
/// triangle's points (`triP`) weighted by `bary` and summed give the place on
/// the face (the same as P read there); tangent, normal and bitangent from its
/// edges, composed into a matrix; the point taken into that frame (the
/// transpose, for its turn) and back gives the point again.
#[test]
fn a_frame_from_the_triangle_under_each_point() {
    let geo = Geo::from_points(vec![[0.3, 0.7, 0.2], [-0.4, 2.0, 0.6]]);
    let mut g = Graph::default();
    let paths = g.add(Op::GetReference { input: 1, paths: None }, vec![]);
    let p = g.add(Op::get("P"), vec![]);
    let near = g.add(
        Op::ClosestPoint,
        vec![wire(paths), wire(p), Input::Value(Value::Float(0.0))],
    );
    let tri = g.add(
        Op::GetArrayDataAt {
            name: "intrinsic:triP".into(),
            context: None,
        },
        closest_at(near),
    );
    let bary = g.add(
        Op::GetArrayDataAt {
            name: "intrinsic:bary".into(),
            context: None,
        },
        closest_at(near),
    );
    let weighted = g.add(Op::Math(Math::Multiply), vec![wire(tri), wire(bary)]);
    let origin = g.add(Op::Array(ArrayOp::Sum), vec![wire(weighted)]);
    let at = g.add(
        Op::GetDataAt {
            name: "P".into(),
            context: None,
        },
        closest_at(near),
    );
    // The edges, from the triangle's points 0, 1 and 2.
    let pick = |g: &mut Graph, k: i32| {
        g.add(
            Op::Array(ArrayOp::Element),
            vec![wire(tri), Input::Value(Value::Int(k))],
        )
    };
    let (p0, p1, p2) = (pick(&mut g, 0), pick(&mut g, 1), pick(&mut g, 2));
    let e1 = g.add(Op::Math(Math::Subtract), vec![wire(p1), wire(p0)]);
    let e2 = g.add(Op::Math(Math::Subtract), vec![wire(p2), wire(p0)]);
    let tangent = g.add(Op::Math(Math::Normalize), vec![wire(e1)]);
    let cross = g.add(Op::Math(Math::Cross), vec![wire(e1), wire(e2)]);
    let normal = g.add(Op::Math(Math::Normalize), vec![wire(cross)]);
    let bitangent = g.add(Op::Math(Math::Cross), vec![wire(normal), wire(tangent)]);
    let frame = g.add(
        Op::Compose(super::Compose::Matrix),
        vec![wire(tangent), wire(normal), wire(bitangent), wire(origin)],
    );
    // Into the frame: the offset from the origin turned by the transpose.
    let offset = g.add(Op::Math(Math::Subtract), vec![wire(p), wire(origin)]);
    let back = g.add(Op::Math(Math::Transpose), vec![wire(frame)]);
    let local = g.add(Op::Math(Math::TransformVector), vec![wire(back), wire(offset)]);
    // And out again: through the frame, the point it was.
    let again = g.add(Op::Math(Math::TransformPoint), vec![wire(frame), wire(local)]);
    let far = g.add(Op::Math(Math::Distance), vec![wire(again), wire(p)]);
    let gap = g.add(Op::Math(Math::Distance), vec![wire(origin), wire(at)]);
    let sets =
        [("far", far), ("gap", gap), ("local", local), ("frame", frame)].map(|(n, v)| g.add(Op::set(n), vec![wire(v)]));
    g.add(
        Op::Root {
            context: Context::Point,
        },
        sets.iter().map(|&s| wire(s)).collect(),
    );
    let refs = floor_input(glam::Mat4::IDENTITY);
    let out = run(
        &super::compile_with(&g, &geo, &refs).unwrap(),
        &geo,
        &no_params(),
        &refs,
    )
    .geo;
    let floats = |n: &str| {
        out.attr(Context::Point, n)
            .and_then(|a| a.column.floats())
            .unwrap()
            .to_vec()
    };
    for (k, d) in floats("far").iter().enumerate() {
        assert!(*d < 1e-5, "point {k} back where it was: {d}");
    }
    for (k, d) in floats("gap").iter().enumerate() {
        assert!(*d < 1e-5, "point {k}: triP by bary is P there: {d}");
    }
    // Above a flat floor, the local offset is straight up its normal (Y
    // of the frame): the height, nothing along the tangent or bitangent.
    let local = out
        .attr(Context::Point, "local")
        .and_then(|a| a.column.vec3s())
        .unwrap();
    assert!(
        (local[0][1].abs() - 0.7).abs() < 1e-5 && local[0][0].abs() < 1e-5 && local[0][2].abs() < 1e-5,
        "{local:?}"
    );
    // The frame is written as a matrix attribute, as USD's matrix4d.
    assert_eq!(out.attr(Context::Point, "frame").map(|a| a.column.len()), Some(2));
}

/// Matrices on their own: one from axes and an origin moves a point; its
/// inverse brings it back; two multiply; one read from an attribute.
#[test]
fn matrix_maths() {
    let mut geo = Geo::from_points(vec![[1.0, 0.0, 0.0]]);
    let m = glam::Mat4::from_translation(glam::Vec3::new(0.0, 5.0, 0.0))
        .to_cols_array()
        .map(|x| x as f64);
    geo.set(
        Context::Point,
        "xform",
        Attr::new(Column::Mat4(Arc::new(vec![m])), Role::None),
    );
    let mut g = Graph::default();
    let p = g.add(Op::get("P"), vec![]);
    // Turned a quarter about Y (X to -Z), moved up 2.
    let frame = g.add(
        Op::Compose(super::Compose::Matrix),
        vec![
            Input::Value(Value::Vec3([0.0, 0.0, -1.0])),
            Input::Value(Value::Vec3([0.0, 1.0, 0.0])),
            Input::Value(Value::Vec3([1.0, 0.0, 0.0])),
            Input::Value(Value::Vec3([0.0, 2.0, 0.0])),
        ],
    );
    let moved = g.add(Op::Math(Math::TransformPoint), vec![wire(frame), wire(p)]);
    let inv = g.add(Op::Math(Math::Invert), vec![wire(frame)]);
    let back = g.add(Op::Math(Math::TransformPoint), vec![wire(inv), wire(moved)]);
    let stored = g.add(Op::get("xform"), vec![]);
    let both = g.add(Op::Math(Math::Multiply), vec![wire(stored), wire(frame)]);
    let up = g.add(Op::Math(Math::TransformPoint), vec![wire(both), wire(p)]);
    let sets = [("moved", moved), ("back", back), ("up", up)].map(|(n, v)| g.add(Op::set(n), vec![wire(v)]));
    g.add(
        Op::Root {
            context: Context::Point,
        },
        sets.iter().map(|&s| wire(s)).collect(),
    );
    let out = run(&compile(&g, &geo).unwrap(), &geo, &no_params(), &[]).geo;
    let v = |n: &str| out.attr(Context::Point, n).and_then(|a| a.column.vec3s()).unwrap()[0];
    let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-5);
    assert!(near(v("moved"), [0.0, 2.0, -1.0]), "{:?}", v("moved"));
    assert!(near(v("back"), [1.0, 0.0, 0.0]), "{:?}", v("back"));
    assert!(
        near(v("up"), [0.0, 7.0, -1.0]),
        "the stored matrix after the frame: {:?}",
        v("up")
    );
}

/// A rest floor at /rest and its animated copy at /anim: the same quad, lifted
/// 1 and stretched twice as wide along X.
fn rest_and_animated() -> Vec<Reference> {
    let mut anim = floor();
    *anim.points_mut() = vec![[-2.0, 1.0, -1.0], [2.0, 1.0, -1.0], [2.0, 1.0, 1.0], [-2.0, 1.0, 1.0]];
    vec![Reference {
        paths: vec!["/rest".into(), "/anim".into()],
        meshes: vec![
            super::RefMesh {
                path: "/rest".into(),
                world: glam::Mat4::IDENTITY,
                geo: super::RefGeo::ready(Arc::new(floor())),
            },
            super::RefMesh {
                path: "/anim".into(),
                world: glam::Mat4::IDENTITY,
                geo: super::RefGeo::ready(Arc::new(anim)),
            },
        ],
    }]
}

/// Samples found on the rest mesh, read on the animated one: the same face, the
/// same weights, where the animated mesh has them (a binding deformer's step
/// two).
#[test]
fn samples_read_on_another_mesh_of_the_same_topology() {
    let geo = Geo::from_points(vec![[0.5, 3.0, 0.25], [-0.25, -1.0, -0.5]]);
    let mut g = Graph::default();
    let rest = g.add(
        Op::GetReference {
            input: 1,
            paths: Some(vec!["/rest".into()]),
        },
        vec![],
    );
    let anim = g.add(
        Op::GetReference {
            input: 1,
            paths: Some(vec!["/anim".into()]),
        },
        vec![],
    );
    let p = g.add(Op::get("P"), vec![]);
    let near = g.add(
        Op::ClosestPoint,
        vec![wire(rest), wire(p), Input::Value(Value::Float(0.0))],
    );
    let there = g.add(
        Op::GetDataAt {
            name: "P".into(),
            context: None,
        },
        [closest_at(near), vec![wire(anim)]].concat(),
    );
    let tri = g.add(
        Op::GetArrayDataAt {
            name: "intrinsic:triP".into(),
            context: None,
        },
        [closest_at(near), vec![wire(anim)]].concat(),
    );
    let x = g.add(Op::Array(ArrayOp::Average), vec![wire(tri)]);
    let set = g.add(Op::set("P"), vec![wire(there)]);
    let set_x = g.add(Op::set("mid"), vec![wire(x)]);
    g.add(
        Op::Root {
            context: Context::Point,
        },
        vec![wire(set), wire(set_x)],
    );
    let refs = rest_and_animated();
    let out = run(
        &super::compile_with(&g, &geo, &refs).unwrap(),
        &geo,
        &no_params(),
        &refs,
    )
    .geo;
    let want = [[1.0, 1.0, 0.25], [-0.5, 1.0, -0.5]];
    for (got, want) in points(&out).iter().zip(want) {
        for k in 0..3 {
            assert!((got[k] - want[k]).abs() < 1e-5, "{got:?} vs {want:?}");
        }
    }
    let mid = out.attr(Context::Point, "mid").and_then(|a| a.column.vec3s()).unwrap();
    assert!(
        (mid[0][1] - 1.0).abs() < 1e-5,
        "the animated triangle's points: {mid:?}"
    );
}

/// Get Data with a Geometry: an attribute read from another prim, element by
/// element (the transfer by name); a prim of other topology is refused.
#[test]
fn get_data_from_another_prim() {
    let geo = floor();
    let mut g = Graph::default();
    let anim = g.add(
        Op::GetReference {
            input: 1,
            paths: Some(vec!["/anim".into()]),
        },
        vec![],
    );
    let theirs = g.add(
        Op::GetData {
            name: "P".into(),
            context: None,
            resample: super::Resample::Average,
        },
        vec![wire(anim)],
    );
    let uvs = g.add(
        Op::GetArrayData {
            name: "uv".into(),
            context: Some(Context::Corner),
        },
        vec![wire(anim)],
    );
    let n = g.add(Op::Array(ArrayOp::Size), vec![wire(uvs)]);
    let set = g.add(Op::set("animP"), vec![wire(theirs)]);
    let set_n = g.add(Op::set("n"), vec![wire(n)]);
    g.add(
        Op::Root {
            context: Context::Point,
        },
        vec![wire(set), wire(set_n)],
    );
    let refs = rest_and_animated();
    let out = run(
        &super::compile_with(&g, &geo, &refs).unwrap(),
        &geo,
        &no_params(),
        &refs,
    )
    .geo;
    let got = out
        .attr(Context::Point, "animP")
        .and_then(|a| a.column.vec3s())
        .unwrap();
    assert_eq!(
        got,
        &[[-2.0, 1.0, -1.0], [2.0, 1.0, -1.0], [2.0, 1.0, 1.0], [-2.0, 1.0, 1.0]]
    );
    assert_eq!(
        out.attr(Context::Point, "n").and_then(|a| a.column.ints()).unwrap(),
        &[1, 1, 1, 1],
        "each point's corner, one each on a quad"
    );
    // Three points run on, four on the Geometry: not the same topology.
    let three = Geo::from_points(vec![[0.0; 3]; 3]);
    let e = super::compile_with(&g, &three, &refs).unwrap_err();
    assert!(e.message.contains("same topology"), "{}", e.message);
}

/// Two linear curves of three points: at /rest along X at heights 0 and 2, and
/// at /anim the same lifted 1 and stretched twice as long.
fn rest_and_animated_curves() -> Vec<Reference> {
    use xms_geo::{CurveBasis, CurveWrap, Topology};
    let curves = |pts: Vec<[f32; 3]>| {
        let mut g = Geo::from_points(pts);
        g.topology = Topology::curves(vec![3, 3], CurveBasis::Linear, CurveWrap::Nonperiodic);
        Arc::new(g)
    };
    let rest = curves(vec![
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [2.0, 0.0, 0.0],
        [0.0, 2.0, 0.0],
        [1.0, 2.0, 0.0],
        [2.0, 2.0, 0.0],
    ]);
    let anim = curves(vec![
        [0.0, 1.0, 0.0],
        [2.0, 1.0, 0.0],
        [4.0, 1.0, 0.0],
        [0.0, 3.0, 0.0],
        [2.0, 3.0, 0.0],
        [4.0, 3.0, 0.0],
    ]);
    vec![Reference {
        paths: vec!["/rest".into(), "/anim".into()],
        meshes: vec![
            super::RefMesh {
                path: "/rest".into(),
                world: glam::Mat4::IDENTITY,
                geo: super::RefGeo::ready(rest),
            },
            super::RefMesh {
                path: "/anim".into(),
                world: glam::Mat4::IDENTITY,
                geo: super::RefGeo::ready(anim),
            },
        ],
    }]
}

/// Closest Point on Surface on curves: the nearest place on their segments,
/// its curve (`faceIndex` there), and P read there on the curves at rest and on
/// the animated ones of the same topology (how guides carry hair).
#[test]
fn near_points_on_curves_are_read_on_their_animated_copy() {
    let geo = Geo::from_points(vec![[1.5, 0.25, 0.0], [0.5, 1.75, 1.0], [-1.0, 0.0, 0.0]]);
    let mut g = Graph::default();
    let rest = g.add(
        Op::GetReference {
            input: 1,
            paths: Some(vec!["/rest".into()]),
        },
        vec![],
    );
    let anim = g.add(
        Op::GetReference {
            input: 1,
            paths: Some(vec!["/anim".into()]),
        },
        vec![],
    );
    let p = g.add(Op::get("P"), vec![]);
    let near = g.add(
        Op::ClosestPoint,
        vec![wire(rest), wire(p), Input::Value(Value::Float(0.0))],
    );
    let at = |g: &mut Graph, on: Option<usize>| {
        let mut ins = closest_at(near);
        ins.extend(on.map(wire));
        g.add(
            Op::GetDataAt {
                name: "P".into(),
                context: None,
            },
            ins,
        )
    };
    let (there, moved) = (at(&mut g, None), at(&mut g, Some(anim)));
    let curve = g.add(
        Op::GetDataAt {
            name: "intrinsic:faceIndex".into(),
            context: None,
        },
        closest_at(near),
    );
    let far = Input::Wire {
        node: near,
        output: super::graph::CLOSEST_DISTANCE,
    };
    let sets = [
        g.add(Op::set("there"), vec![wire(there)]),
        g.add(Op::set("moved"), vec![wire(moved)]),
        g.add(Op::set("curve"), vec![wire(curve)]),
        g.add(Op::set("far"), vec![far]),
    ];
    g.add(
        Op::Root {
            context: Context::Point,
        },
        sets.iter().map(|&s| wire(s)).collect(),
    );
    let refs = rest_and_animated_curves();
    let out = run(
        &super::compile_with(&g, &geo, &refs).unwrap(),
        &geo,
        &no_params(),
        &refs,
    )
    .geo;
    let v = |n: &str| {
        out.attr(Context::Point, n)
            .and_then(|a| a.column.vec3s())
            .unwrap()
            .to_vec()
    };
    let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-5);
    // On the lower curve's second segment; on the upper's first, from
    // above it; before the lower one's start, its first point.
    let want = [[1.5, 0.0, 0.0], [0.5, 2.0, 0.0], [0.0, 0.0, 0.0]];
    for (got, want) in v("there").into_iter().zip(want) {
        assert!(near(got, want), "{got:?} vs {want:?}");
    }
    // The same places on the animated curves: lifted 1, twice as far along.
    let want = [[3.0, 1.0, 0.0], [1.0, 3.0, 0.0], [0.0, 1.0, 0.0]];
    for (got, want) in v("moved").into_iter().zip(want) {
        assert!(near(got, want), "{got:?} vs {want:?}");
    }
    let curve = out.attr(Context::Point, "curve").and_then(|a| a.column.ints()).unwrap();
    assert_eq!(curve, &[0, 1, 0]);
    let far = out.attr(Context::Point, "far").and_then(|a| a.column.floats()).unwrap();
    let want = [0.25, (0.0625f32 + 1.0).sqrt(), 1.0];
    for (got, want) in far.iter().zip(want) {
        assert!((got - want).abs() < 1e-5, "{got} vs {want}");
    }
}

/// `curveu`, made from the topology: how far along its curve each point is, by
/// length, from 0 to 1; curves only.
#[test]
fn curveu_is_how_far_along_its_curve() {
    use xms_geo::{CurveBasis, CurveWrap, Topology};
    let mut geo = Geo::from_points(vec![
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [4.0, 0.0, 0.0],
        [0.0, 5.0, 0.0],
        [0.0, 7.0, 0.0],
    ]);
    geo.topology = Topology::curves(vec![3, 2], CurveBasis::Linear, CurveWrap::Nonperiodic);
    let mut g = Graph::default();
    let u = g.add(Op::get("intrinsic:curveu"), vec![]);
    let set = g.add(Op::set("u"), vec![wire(u)]);
    g.add(
        Op::Root {
            context: Context::Point,
        },
        vec![wire(set)],
    );
    let out = run(&compile(&g, &geo).unwrap(), &geo, &no_params(), &[]).geo;
    let u = out.attr(Context::Point, "u").and_then(|a| a.column.floats()).unwrap();
    assert_eq!(u, &[0.0, 0.25, 1.0, 0.0, 1.0]);
    // Points that are no curve have none.
    let cloud = Geo::from_points(vec![[0.0; 3]]);
    assert!(compile(&g, &cloud).is_err());
}

#[test]
fn if_moves_the_points_its_condition_holds_for() {
    // heat is the point's number: points 5, 6 and 7 move up, the rest stay.
    let geo = cloud(10);
    let mut g = Graph::default();
    let p = g.add(Op::get("P"), vec![]);
    let heat = g.add(Op::get("heat"), vec![]);
    let over = g.add(Op::Math(Math::Greater), vec![wire(heat), Input::Value(Value::Int(4))]);
    let under = g.add(
        Op::Math(Math::LessOrEqual),
        vec![wire(heat), Input::Value(Value::Float(7.0))],
    );
    let both = g.add(Op::Math(Math::And), vec![wire(over), wire(under)]);
    let up = g.add(
        Op::Math(Math::Add),
        vec![wire(p), Input::Value(Value::Vec3([0.0, 1.0, 0.0]))],
    );
    // If False unwired, a float 0: the type of what it meets, a 3D vector.
    let picked = g.add(
        Op::Math(Math::Select),
        vec![wire(both), wire(up), Input::Value(Value::Float(0.0))],
    );
    let kept = g.add(Op::Math(Math::Not), vec![wire(both)]);
    let out = g.add(Op::Math(Math::Select), vec![wire(kept), wire(p), wire(picked)]);
    let g = setting_p(g, out);

    let plan = compile(&g, &geo).unwrap();
    let moved = run(&plan, &geo, &no_params(), &[]).geo;
    let ys: Vec<f32> = points(&moved).iter().map(|p| p[1]).collect();
    assert_eq!(ys, [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0]);
    assert_eq!(points(&moved)[6], [6.0, 1.0, 0.0]);
}

#[test]
fn comparisons_take_what_they_can_compare() {
    let geo = cloud(3);
    let mut g = Graph::default();
    let n = g.add(Op::get("N"), vec![]);
    let p = g.add(Op::get("P"), vec![]);
    // Vectors are equal or not, but not less than one another.
    let same = g.add(
        Op::Math(Math::Equal),
        vec![wire(n), Input::Value(Value::Vec3([0.0, 1.0, 0.0]))],
    );
    let up = g.add(Op::Math(Math::Select), vec![wire(same), wire(n), wire(p)]);
    let ok = setting_p(g.clone(), up);
    let plan = compile(&ok, &geo).unwrap();
    assert_eq!(points(&run(&plan, &geo, &no_params(), &[]).geo)[2], [0.0, 1.0, 0.0]);

    let less = g.add(Op::Math(Math::Less), vec![wire(n), wire(p)]);
    let bad = g.add(Op::Math(Math::Select), vec![wire(less), wire(n), wire(p)]);
    let bad = setting_p(g, bad);
    assert!(compile(&bad, &geo).is_err());
}

/// Two reference inputs with a prim at the same path: Get Reference on input
/// 2 searches input 2's alone, though input 1's is nearer.
#[test]
fn a_reference_input_s_prims_are_searched_alone() {
    let geo = Geo::from_points(vec![[0.25, 1.0, 0.5]]);
    let mut g = Graph::default();
    let paths = g.add(Op::GetReference { input: 2, paths: None }, vec![]);
    let p = g.add(Op::get("P"), vec![]);
    let near = g.add(
        Op::ClosestPoint,
        vec![wire(paths), wire(p), Input::Value(Value::Float(0.0))],
    );
    let mut at_inputs = closest_at(near);
    at_inputs.push(wire(paths));
    let at = g.add(
        Op::GetDataAt {
            name: "P".into(),
            context: None,
        },
        at_inputs,
    );
    let set = g.add(Op::set("P"), vec![wire(at)]);
    g.add(
        Op::Root {
            context: Context::Point,
        },
        vec![wire(set)],
    );
    let mut refs = floor_input(glam::Mat4::IDENTITY);
    refs.extend(floor_input(glam::Mat4::from_translation(glam::Vec3::new(
        0.0, 5.0, 0.0,
    ))));
    let plan = super::compile_with(&g, &geo, &refs).unwrap();
    let out = run(&plan, &geo, &no_params(), &refs).geo;
    let got = points(&out)[0];
    assert!(
        (got[1] - 5.0).abs() < 1e-5,
        "{got:?}: on input 2's floor, not input 1's"
    );
}

/// Ramp: each point's heat, scaled to 0 to 1, through a float ramp and a
/// colour ramp; an int taken as a float.
#[test]
fn a_ramp_maps_values_through_its_keys() {
    use crate::ramp::{Interp, Key, Ramp, RampOp};
    let geo = cloud(3);
    let run_point = |g: &mut Graph, out: usize| {
        let set = g.add(Op::set("v"), vec![wire(out)]);
        g.add(
            Op::Root {
                context: Context::Point,
            },
            vec![wire(set)],
        );
        run(&compile(g, &geo).unwrap(), &geo, &no_params(), &[])
            .geo
            .attr(Context::Point, "v")
            .unwrap()
            .column
            .clone()
    };
    // Heat 0, 1, 2 halved: 0, 0.5, 1.
    let mut g = Graph::default();
    let heat = g.add(Op::get("heat"), vec![]);
    let t = g.add(
        Op::Math(Math::Multiply),
        vec![wire(heat), Input::Value(Value::Float(0.5))],
    );
    let float = RampOp::Float(Ramp {
        keys: vec![Key { pos: 0.0, value: 1.0 }, Key { pos: 1.0, value: 3.0 }],
        interp: Interp::Linear,
    });
    let r = g.add(Op::Ramp(float), vec![wire(t)]);
    assert_eq!(run_point(&mut g, r).floats().unwrap(), &[1.0, 2.0, 3.0]);
    let mut g = Graph::default();
    let heat = g.add(Op::get("heat"), vec![]);
    let t = g.add(
        Op::Math(Math::Multiply),
        vec![wire(heat), Input::Value(Value::Float(0.5))],
    );
    let r = g.add(Op::Ramp(RampOp::colour()), vec![wire(t)]);
    assert_eq!(
        run_point(&mut g, r).vec3s().unwrap(),
        &[[0.0, 0.0, 0.0], [0.5, 0.5, 0.5], [1.0, 1.0, 1.0]]
    );
    // One value: the ramp at it, for every point.
    let mut g = Graph::default();
    let r = g.add(Op::Ramp(RampOp::float()), vec![Input::Value(Value::Float(0.25))]);
    assert_eq!(run_point(&mut g, r).floats().unwrap(), &[0.25, 0.25, 0.25]);
}

/// Add Points adds a points primitive from Scatter on Surface's positions,
/// with one width for all (none at 0), and leaves the primitive as it was.
#[test]
fn add_points_adds_the_scattered_points() {
    let geo = small_and_big();
    let added = |width: f32| {
        let mut g = Graph::default();
        let at = g.add(
            Op::Scatter {
                seed: 3,
                weight: String::new(),
            },
            vec![Input::Value(Value::Int(300))],
        );
        let add = g.add(
            Op::AddPoints {
                path: "scattered".into(),
            },
            vec![
                Input::Wire {
                    node: at,
                    output: SCATTER_POSITIONS,
                },
                Input::Value(Value::Float(width)),
            ],
        );
        g.add(
            Op::Root {
                context: Context::Object,
            },
            vec![wire(add)],
        );
        run(&compile(&g, &geo).unwrap(), &geo, &no_params(), &[])
    };
    let ran = added(0.05);
    let p = &ran.points[0];
    assert_eq!((p.path.as_str(), p.positions.len()), ("scattered", 300));
    assert_eq!(p.widths, vec![0.05; 300]);
    assert_eq!(ran.geo.points(), geo.points(), "the primitive is as it was");
    assert!(added(0.0).points[0].widths.is_empty(), "0: the Viewer's own size");
    // Not in an Object graph: refused.
    let mut g = Graph::default();
    let at = g.add(
        Op::Scatter {
            seed: 3,
            weight: String::new(),
        },
        vec![Input::Value(Value::Int(3))],
    );
    let add = g.add(
        Op::AddPoints {
            path: "scattered".into(),
        },
        vec![
            Input::Wire {
                node: at,
                output: SCATTER_POSITIONS,
            },
            Input::Value(Value::Float(0.0)),
        ],
    );
    g.add(
        Op::Root {
            context: Context::Point,
        },
        vec![wire(add)],
    );
    assert!(compile(&g, &geo).is_err());
}

/// Points added from Scatter on Surface's positions carry the primitive's
/// attributes read where each lands: a point's number blended (here its x, so
/// the point's own x), a face's its face's, an int its nearest, roles kept.
#[test]
fn added_points_carry_the_surface_attributes() {
    let mut geo = small_and_big();
    let xs: Vec<f32> = geo.points().iter().map(|p| p[0]).collect();
    geo.set(Context::Point, "x", Attr::new(Column::Float(Arc::new(xs)), Role::None));
    geo.set(
        Context::Point,
        "N",
        Attr::new(Column::Vec3(Arc::new(vec![[0.0, 1.0, 0.0]; 6])), Role::Normal),
    );
    geo.set(
        Context::Point,
        "piece",
        Attr::new(Column::Int(Arc::new(vec![3, 3, 3, 3, 8, 8])), Role::None),
    );
    let mut g = Graph::default();
    let at = g.add(
        Op::Scatter {
            seed: 1,
            weight: String::new(),
        },
        vec![Input::Value(Value::Int(200))],
    );
    let add = g.add(
        Op::AddPoints {
            path: "scattered".into(),
        },
        vec![
            Input::Wire {
                node: at,
                output: SCATTER_POSITIONS,
            },
            Input::Value(Value::Float(0.0)),
        ],
    );
    g.add(
        Op::Root {
            context: Context::Object,
        },
        vec![wire(add)],
    );
    let ran = run(&compile(&g, &geo).unwrap(), &geo, &no_params(), &[]);
    let p = &ran.points[0];
    let get = |name: &str| {
        p.attributes
            .iter()
            .find(|a| a.0 == name)
            .unwrap_or_else(|| panic!("no {name}"))
    };
    let x = get("x").1.floats().unwrap();
    let id = get("id").1.floats().unwrap();
    for (k, pos) in p.positions.iter().enumerate() {
        assert!((x[k] - pos[0]).abs() < 1e-5, "x blended where it landed");
        assert_eq!(id[k], if pos[0] < 1.0 { 0.0 } else { 1.0 }, "its face's id");
    }
    let Column::Int(piece) = &get("piece").1 else { panic!() };
    // A point on the big face nearer its far side takes 8, on the small one 3.
    for (k, pos) in p.positions.iter().enumerate() {
        if pos[0] < 1.0 {
            assert_eq!(piece[k], 3);
        } else if pos[0] > 3.0 {
            assert_eq!(piece[k], 8);
        }
    }
    let n = get("N");
    assert_eq!(n.2, Role::Normal, "N stays a normal");
    assert!(p.attributes.iter().all(|a| a.0 != "P"), "P is the positions");
}

/// Points scattered on curves carry how far along its curve each landed, as
/// curveu: along a straight curve from x 0 to 4, x / 4.
#[test]
fn points_added_on_curves_carry_curveu() {
    let mut geo = Geo::from_points((0..5).map(|k| [k as f32, 0.0, 0.0]).collect());
    geo.topology = xms_geo::Topology::curves(vec![5], xms_geo::CurveBasis::Linear, xms_geo::CurveWrap::Nonperiodic);
    let mut g = Graph::default();
    let at = g.add(
        Op::Scatter {
            seed: 2,
            weight: String::new(),
        },
        vec![Input::Value(Value::Int(50))],
    );
    let add = g.add(
        Op::AddPoints { path: "beads".into() },
        vec![
            Input::Wire {
                node: at,
                output: SCATTER_POSITIONS,
            },
            Input::Value(Value::Float(0.0)),
        ],
    );
    g.add(
        Op::Root {
            context: Context::Object,
        },
        vec![wire(add)],
    );
    let ran = run(&compile(&g, &geo).unwrap(), &geo, &no_params(), &[]);
    let p = &ran.points[0];
    let u = p
        .attributes
        .iter()
        .find(|a| a.0 == "curveu")
        .unwrap()
        .1
        .floats()
        .unwrap();
    for (k, pos) in p.positions.iter().enumerate() {
        assert!((u[k] - pos[0] / 4.0).abs() < 1e-4, "{} at x {}", u[k], pos[0]);
    }
}

/// Painted as Mesh Colors only inside the small polygon (its points all 0):
/// Scatter on Surface weighted by it puts its places there, by the value
/// where each lands, and Add Points carries the value read from the samples.
#[test]
fn mesh_colors_are_read_at_places() {
    use xms_geo::mesh_colors::{Layout, MeshColors};
    let mut geo = small_and_big();
    let layout = Arc::new(Layout::new(&geo.topology, geo.point_count(), vec![3, 3]).unwrap());
    let mut values = vec![0.0f32; layout.len()];
    let mut samples = vec![];
    layout.samples(0, &mut samples);
    for &(s, _) in &samples {
        if s >= geo.point_count() {
            values[s] = 1.0;
        }
    }
    let colors = MeshColors {
        layout,
        values: Arc::new(values),
    };
    geo.set_mesh_colors("density", colors.clone());
    assert!(
        geo.attr(Context::Point, "density")
            .unwrap()
            .column
            .floats()
            .unwrap()
            .iter()
            .all(|&v| v == 0.0),
        "nothing at the points"
    );
    let mut g = Graph::default();
    let at = g.add(
        Op::Scatter {
            seed: 4,
            weight: "density".into(),
        },
        vec![Input::Value(Value::Int(400))],
    );
    let add = g.add(
        Op::AddPoints { path: "p".into() },
        vec![
            Input::Wire {
                node: at,
                output: SCATTER_POSITIONS,
            },
            Input::Value(Value::Float(0.0)),
        ],
    );
    g.add(
        Op::Root {
            context: Context::Object,
        },
        vec![wire(add)],
    );
    let ran = run(&compile(&g, &geo).unwrap(), &geo, &no_params(), &[]);
    let p = &ran.points[0];
    assert_eq!(p.positions.len(), 400, "as many as asked for");
    let small = p.positions.iter().filter(|q| q[0] <= 1.0).count();
    assert!(small >= 360, "{small} of 400 on the painted polygon");
    let carried = p
        .attributes
        .iter()
        .find(|a| a.0 == "density")
        .unwrap()
        .1
        .floats()
        .unwrap()
        .to_vec();
    assert!(
        carried.iter().all(|&v| v > 0.0),
        "each read where it landed, from the samples"
    );
}
