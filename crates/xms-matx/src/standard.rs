//! A UsdPreviewSurface network as standard MaterialX nodes: `standard_surface`,
//! `image`, `geompropvalue`, the math of `UsdTransform2d`. Every renderer
//! reading MaterialX takes these, and they are the nodes Imago's MaterialX
//! editor shows. Values stay what USD meant: a surface's defaults that differ
//! from `standard_surface`'s (a 0.18 grey, roughness 0.5) are set.

use crate::graph::{Binding, Graph};
use crate::library::Library;
use crate::types::Value;

/// `g` with its UsdPreviewSurface family as standard nodes, and what could not
/// be carried over. None when it has none of that family.
pub fn standard_from_preview(g: &Graph, lib: &Library) -> Option<(Graph, Vec<String>)> {
    let family = |n: &str| {
        matches!(
            n,
            "UsdPreviewSurface" | "UsdUVTexture" | "UsdPrimvarReader" | "UsdTransform2d"
        )
    };
    if !g.nodes.iter().any(|n| family(&n.node)) {
        return None;
    }
    let mut out = g.clone();
    let mut notes = vec![];
    // (old node, its output) → (new node, its output), for every wire
    let mut moved: Vec<((u32, String), (u32, String))> = vec![];
    let old: Vec<_> = g.nodes.iter().filter(|n| family(&n.node)).cloned().collect();

    let floats = |n: &crate::graph::Node, input: &str| match n.binding(input) {
        Some(Binding::Value(Value::Floats(v))) => Some(v.clone()),
        _ => None,
    };
    let text = |n: &crate::graph::Node, input: &str| match n.binding(input) {
        Some(Binding::Value(Value::String(s))) => Some(s.clone()),
        _ => None,
    };
    let wire = |n: &crate::graph::Node, input: &str| match n.binding(input) {
        Some(Binding::Connect { node, output }) => Some((*node, output.clone())),
        _ => None,
    };
    // Which outputs of a node anything reads, and whether only the surface's
    // normal reads it
    let readers = |id: u32| -> Vec<(u32, String, String)> {
        g.nodes
            .iter()
            .flat_map(|n| {
                n.inputs.iter().filter_map(move |(input, b)| match b {
                    Binding::Connect { node, output } if *node == id => Some((n.id, input.clone(), output.clone())),
                    _ => None,
                })
            })
            .collect()
    };

    for n in &old {
        let at = n.pos;
        let name = |s: &str| format!("{}_{s}", n.name);
        match n.node.as_str() {
            "UsdPrimvarReader" => {
                let ty = n.def.rsplit('_').next().unwrap_or("vector2").to_string();
                let def = format!("ND_geompropvalue_{ty}");
                if lib.def(&def).is_none() {
                    notes.push(format!("{}: a primvar reader of {ty} has no geompropvalue", n.name));
                    continue;
                }
                let id = out.push(out.unique_name(&n.name), "geompropvalue".into(), def, at);
                if let Some(v) = text(n, "varname") {
                    out.set_value(id, "geomprop", Value::String(v));
                }
                if let Some(Binding::Value(v)) = n.binding("fallback") {
                    out.set_value(id, "default", v.clone());
                }
                moved.push(((n.id, "out".into()), (id, "out".into())));
            }
            "UsdTransform2d" => {
                // As the library's IMP_UsdTransform2d: scale, rotate by minus
                // the rotation, then translate
                let sc = out.push(
                    out.unique_name(&name("scale")),
                    "multiply".into(),
                    "ND_multiply_vector2".into(),
                    at,
                );
                out.set_value(sc, "in2", Value::Floats(floats(n, "scale").unwrap_or(vec![1.0, 1.0])));
                let rot = out.push(
                    out.unique_name(&name("rotate")),
                    "rotate2d".into(),
                    "ND_rotate2d_vector2".into(),
                    [at[0] + 40.0, at[1]],
                );
                let deg = floats(n, "rotation").and_then(|v| v.first().copied()).unwrap_or(0.0);
                out.set_value(rot, "amount", Value::Floats(vec![-deg]));
                out.bind(
                    rot,
                    "in",
                    Binding::Connect {
                        node: sc,
                        output: "out".into(),
                    },
                );
                let tr = out.push(
                    out.unique_name(&name("translate")),
                    "add".into(),
                    "ND_add_vector2".into(),
                    [at[0] + 80.0, at[1]],
                );
                out.set_value(
                    tr,
                    "in2",
                    Value::Floats(floats(n, "translation").unwrap_or(vec![0.0, 0.0])),
                );
                out.bind(
                    tr,
                    "in1",
                    Binding::Connect {
                        node: rot,
                        output: "out".into(),
                    },
                );
                if let Some(src) = wire(n, "in") {
                    moved.push(((u32::MAX, format!("{}:{}", sc, "in1")), src));
                } else if let Some(v) = floats(n, "in") {
                    out.set_value(sc, "in1", Value::Floats(v));
                }
                if matches!(n.binding("rotation"), Some(Binding::Connect { .. })) {
                    notes.push(format!("{}: its rotation was wired; kept as a value", n.name));
                }
                moved.push(((n.id, "out".into()), (tr, "out".into())));
            }
            "UsdUVTexture" => {
                let reads = readers(n.id);
                let scale = floats(n, "scale").unwrap_or(vec![1.0; 4]);
                let bias = floats(n, "bias").unwrap_or(vec![0.0; 4]);
                let plain = scale.iter().all(|v| (*v - 1.0).abs() < 1e-6) && bias.iter().all(|v| v.abs() < 1e-6);
                // A normal map: read as a vector, through normalmap
                let as_normal = !plain
                    && !reads.is_empty()
                    && reads.iter().all(|(r, input, _)| {
                        input == "normal" && g.node(*r).is_some_and(|x| x.node == "UsdPreviewSurface")
                    });
                let image = |out: &mut Graph, def: &str| {
                    let id = out.push(out.unique_name(&n.name), "image".into(), def.into(), at);
                    if let Some(f) = text(n, "file") {
                        out.set_value(id, "file", Value::String(f));
                    }
                    if let Some(node) = out.node_mut(id) {
                        node.set_space("file", n.space("file"));
                    }
                    for (from, to) in [("wrapS", "uaddressmode"), ("wrapT", "vaddressmode")] {
                        if let Some(w) = text(n, from) {
                            let w = if w == "black" { "constant".to_string() } else { w };
                            out.set_value(id, to, Value::String(w));
                        }
                    }
                    id
                };
                let st = wire(n, "st");
                let texcoord = |id: u32| st.clone().map(|src| ((u32::MAX, format!("{id}:texcoord")), src));
                if as_normal {
                    let img = image(&mut out, "ND_image_vector3");
                    moved.extend(texcoord(img));
                    let nm = out.push(
                        out.unique_name(&name("normalmap")),
                        "normalmap".into(),
                        "ND_normalmap_float".into(),
                        [at[0] + 40.0, at[1]],
                    );
                    out.bind(
                        nm,
                        "in",
                        Binding::Connect {
                            node: img,
                            output: "out".into(),
                        },
                    );
                    moved.push(((n.id, "rgb".into()), (nm, "out".into())));
                    continue;
                }
                let only_rgb = reads.iter().all(|(_, _, o)| o == "rgb");
                if plain && only_rgb {
                    let img = image(&mut out, "ND_image_color3");
                    moved.extend(texcoord(img));
                    if let Some(fb) = floats(n, "fallback") {
                        out.set_value(img, "default", Value::Floats(fb.into_iter().take(3).collect()));
                    }
                    moved.push(((n.id, "rgb".into()), (img, "out".into())));
                    continue;
                }
                // Channels, or scale and bias: as the library's IMP_UsdUVTexture
                let img = image(&mut out, "ND_image_color4");
                moved.extend(texcoord(img));
                if let Some(fb) = floats(n, "fallback") {
                    out.set_value(img, "default", Value::Floats(fb));
                }
                let mut last = img;
                if !plain {
                    let m = out.push(
                        out.unique_name(&name("scale")),
                        "multiply".into(),
                        "ND_multiply_color4".into(),
                        [at[0] + 40.0, at[1]],
                    );
                    out.bind(
                        m,
                        "in1",
                        Binding::Connect {
                            node: last,
                            output: "out".into(),
                        },
                    );
                    out.set_value(m, "in2", Value::Floats(scale));
                    let a = out.push(
                        out.unique_name(&name("bias")),
                        "add".into(),
                        "ND_add_color4".into(),
                        [at[0] + 80.0, at[1]],
                    );
                    out.bind(
                        a,
                        "in1",
                        Binding::Connect {
                            node: m,
                            output: "out".into(),
                        },
                    );
                    out.set_value(a, "in2", Value::Floats(bias));
                    last = a;
                }
                if reads.iter().any(|(_, _, o)| o == "rgb") {
                    let c = out.push(
                        out.unique_name(&name("rgb")),
                        "convert".into(),
                        "ND_convert_color4_color3".into(),
                        [at[0] + 120.0, at[1]],
                    );
                    out.bind(
                        c,
                        "in",
                        Binding::Connect {
                            node: last,
                            output: "out".into(),
                        },
                    );
                    moved.push(((n.id, "rgb".into()), (c, "out".into())));
                }
                if reads
                    .iter()
                    .any(|(_, _, o)| matches!(o.as_str(), "r" | "g" | "b" | "a"))
                {
                    let s = out.push(
                        out.unique_name(&name("channels")),
                        "separate4".into(),
                        "ND_separate4_color4".into(),
                        [at[0] + 120.0, at[1] + 40.0],
                    );
                    out.bind(
                        s,
                        "in",
                        Binding::Connect {
                            node: last,
                            output: "out".into(),
                        },
                    );
                    for ch in ["r", "g", "b", "a"] {
                        moved.push(((n.id, ch.into()), (s, format!("out{ch}"))));
                    }
                }
            }
            "UsdPreviewSurface" => {
                let ss = out.push(
                    out.unique_name(&n.name),
                    "standard_surface".into(),
                    "ND_standard_surface_surfaceshader".into(),
                    at,
                );
                // USD's defaults where standard_surface's differ
                out.set_value(ss, "base", Value::Floats(vec![1.0]));
                out.set_value(ss, "base_color", Value::Floats(vec![0.18; 3]));
                out.set_value(ss, "specular_roughness", Value::Floats(vec![0.5]));
                out.set_value(ss, "coat_roughness", Value::Floats(vec![0.01]));
                let specular_flow = matches!(
                    n.binding("useSpecularWorkflow"),
                    Some(Binding::Value(Value::Integer(1)))
                );
                let mut map: Vec<(&str, &str)> = vec![
                    ("diffuseColor", "base_color"),
                    ("emissiveColor", "emission_color"),
                    ("roughness", "specular_roughness"),
                    ("clearcoat", "coat"),
                    ("clearcoatRoughness", "coat_roughness"),
                    ("ior", "specular_IOR"),
                    ("normal", "normal"),
                ];
                map.push(if specular_flow {
                    ("specularColor", "specular_color")
                } else {
                    ("metallic", "metalness")
                });
                for (from, to) in map {
                    match n.binding(from) {
                        Some(Binding::Value(v)) if from != "normal" => out.set_value(ss, to, v.clone()),
                        Some(Binding::Connect { node, output }) => {
                            moved.push(((u32::MAX, format!("{ss}:{to}")), (*node, output.clone())));
                        }
                        _ => {}
                    }
                }
                // Emission: on, when it has a colour
                let lit = match n.binding("emissiveColor") {
                    Some(Binding::Value(Value::Floats(v))) => v.iter().any(|x| *x > 0.0),
                    Some(Binding::Connect { .. }) => true,
                    _ => false,
                };
                if lit {
                    out.set_value(ss, "emission", Value::Floats(vec![1.0]));
                }
                // Opacity: a float, standard_surface's a colour
                match n.binding("opacity") {
                    Some(Binding::Value(Value::Floats(v))) => {
                        let o = v.first().copied().unwrap_or(1.0);
                        out.set_value(ss, "opacity", Value::Floats(vec![o; 3]));
                    }
                    Some(Binding::Connect { node, output }) => {
                        let c = out.push(
                            out.unique_name(&name("opacity")),
                            "convert".into(),
                            "ND_convert_float_color3".into(),
                            [at[0] - 40.0, at[1] + 60.0],
                        );
                        out.bind(
                            ss,
                            "opacity",
                            Binding::Connect {
                                node: c,
                                output: "out".into(),
                            },
                        );
                        moved.push(((u32::MAX, format!("{c}:in")), (*node, output.clone())));
                    }
                    _ => {}
                }
                if n.binding("displacement").is_some() {
                    notes.push(format!("{}: its displacement left out", n.name));
                }
                if n.binding("occlusion").is_some() {
                    notes.push(format!(
                        "{}: its occlusion left out (standard_surface has none)",
                        n.name
                    ));
                }
                if specular_flow && n.binding("metallic").is_some() {
                    notes.push(format!("{}: specular workflow, its metallic left out", n.name));
                }
                moved.push(((n.id, "surface".into()), (ss, "out".into())));
                moved.push(((n.id, "out".into()), (ss, "out".into())));
            }
            _ => {}
        }
    }

    // Wires into the new nodes from old ones: `(u32::MAX, "id:input")` → the
    // old source, sent on to where it went
    let resolve = |src: &(u32, String)| -> (u32, String) {
        moved
            .iter()
            .find(|(from, _)| from.0 == src.0 && from.1 == src.1)
            .map(|(_, to)| to.clone())
            .unwrap_or_else(|| src.clone())
    };
    let into: Vec<(u32, String, (u32, String))> = moved
        .iter()
        .filter(|(from, _)| from.0 == u32::MAX)
        .filter_map(|(from, src)| {
            let (id, input) = from.1.split_once(':')?;
            Some((id.parse().ok()?, input.to_string(), resolve(src)))
        })
        .collect();
    for (id, input, (node, output)) in into {
        out.bind(id, &input, Binding::Connect { node, output });
    }
    // Wires from old nodes into the rest of the graph (the material, other
    // MaterialX nodes): to the new ones
    let old_ids: Vec<u32> = old.iter().map(|n| n.id).collect();
    for node in out.nodes.iter_mut() {
        for (_, b) in node.inputs.iter_mut() {
            if let Binding::Connect { node: from, output } = b {
                if old_ids.contains(from) {
                    let (n2, o2) = resolve(&(*from, output.clone()));
                    *from = n2;
                    *output = o2;
                }
            }
        }
    }
    for id in old_ids {
        out.remove(id);
    }
    out.arrange();
    Some((out, notes))
}
