//! Each operator's public parameters for Python: their names, labels and where
//! their values are. Declared here, never derived from Rust's fields, so a
//! field renamed does not break a script. Lights and render settings take
//! theirs from the definitions they are drawn from (`assets/usdlux.json`, the
//! renderers' JSON): an attribute's name, its namespace off, in snake_case.

use crate::core::properties::Value;
use crate::types::NodeType;

/// Where a parameter's value is.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    /// A path in the operator's parameters (`xform/translate`, `grade/gain`),
    /// as keys and references name theirs.
    Path(&'static str),
    /// A light's attribute (`inputs:intensity`): set, or the schema's.
    Light(String),
    /// A Render Settings' renderer setting (`rray:samples`): set, or the
    /// renderer's default.
    Renderer(String),
    /// A compound's promoted parameter, by its definition's name for it: set
    /// on the instance (`values`), or the definition's default.
    Promoted(String),
}

/// One public parameter.
#[derive(Clone, Debug)]
pub struct Parm {
    /// Its Python name: `focal_length`.
    pub name: String,
    /// Its label in Parameters: `Focal Length`.
    pub label: String,
    pub source: Source,
    /// A colour: its channels `_r`, `_g`, `_b` (`_a`), else `_x`, `_y`, `_z`
    /// (`_w`).
    pub colour: bool,
}

fn p(name: &str, label: &str, path: &'static str) -> Parm {
    Parm {
        name: name.into(),
        label: label.into(),
        source: Source::Path(path),
        colour: false,
    }
}

fn rgb(name: &str, label: &str, path: &'static str) -> Parm {
    Parm {
        colour: true,
        ..p(name, label, path)
    }
}

/// A Primitive Location and a transform group (saved flattened into the
/// operator).
fn placed(location: &'static str) -> Vec<Parm> {
    vec![
        p("location", "Primitive Location", location),
        p("translate", "Translate", "translate"),
        p("rotate", "Rotate", "rotate"),
        p("scale", "Scale", "scale"),
        p("pivot", "Pivot", "pivot"),
        p("rotate_order", "Rotate Order", "order"),
    ]
}

/// `camelCase:name` made `camel_case_name`.
pub fn snake(name: &str) -> String {
    let mut out = String::new();
    let mut last_lower = false;
    for c in name.chars() {
        if c == ':' || c == '.' || c == ' ' || c == '-' {
            if !out.ends_with('_') {
                out.push('_');
            }
            last_lower = false;
        } else if c.is_ascii_uppercase() {
            if last_lower {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
            last_lower = false;
        } else {
            out.push(c);
            last_lower = c.is_ascii_lowercase() || c.is_ascii_digit();
        }
    }
    out.trim_matches('_').to_string()
}

/// A light attribute's Python name: `inputs:` off (`intensity`,
/// `shaping_cone_angle`).
pub fn light_name(attr: &str) -> String {
    snake(attr.strip_prefix("inputs:").unwrap_or(attr))
}

/// A renderer setting's Python name: its namespace off (`rray:samples` →
/// `samples`, `arnold:AA_samples` → `aa_samples`).
pub fn renderer_name(attr: &str) -> String {
    let bare = attr.split_once(':').map_or(attr, |(_, rest)| rest);
    snake(bare).to_ascii_lowercase()
}

/// The public parameters of an operator of type `t` (its renderer's or
/// light type's included). Empty: none declared yet.
/// A compound definition's promoted parameters, by the names it gives them.
pub fn promoted(parameters: &[crate::compounds::Parameter]) -> Vec<Parm> {
    parameters
        .iter()
        .map(|q| Parm {
            name: q.name.clone(),
            label: if q.label.is_empty() {
                q.name.clone()
            } else {
                q.label.clone()
            },
            source: Source::Promoted(q.name.clone()),
            colour: q.kind == crate::compounds::ParameterType::Colour,
        })
        .collect()
}

/// An ICE node's settings, by Python name. Its unwired inputs' values are
/// parameters too, by their ports' names (`python::ice`); a compound's
/// promoted parameters by its definition's names.
pub fn ice_table(t: &crate::types::IceGraphNodeType) -> Vec<Parm> {
    use crate::types::IceGraphNodeType as I;
    match t {
        I::Root { .. } => vec![p("context", "Context", "context")],
        I::GetData { .. } | I::SetData { .. } => vec![
            p("name", "Attribute", "name"),
            p("context", "Context", "context"),
            p("resample", "Resample", "resample"),
        ],
        I::GetArrayData { .. } => vec![p("name", "Attribute", "name"), p("context", "Context", "context")],
        I::Constant { .. } => vec![p("value", "Value", "value")],
        I::Random { .. } | I::RandomOrientation { .. } => vec![p("seed", "Seed", "seed")],
        I::Scatter { .. } => vec![p("seed", "Seed", "seed"), p("weight", "Weight", "weight")],
        I::GetReference { .. } => vec![
            p("input", "Reference", "input"),
            p("paths", "Primitive Locations", "paths"),
        ],
        I::Instancer { .. } => vec![
            p("path", "Primitive Location", "path"),
            p("seed", "Seed", "seed"),
            p("draw_mode", "Draw Mode", "draw_mode"),
        ],
        I::AddPoints { .. } => vec![p("path", "Primitive Location", "path")],
        I::Snippet { .. } => vec![p("text", "Snippet", "text"), p("run_over", "Run Over", "run_over")],
        I::Parameter { .. } => vec![p("name", "Name", "name"), p("default", "Default", "default")],
        I::CompoundInput { .. } => vec![p("name", "Name", "name"), p("value", "Value", "value")],
        I::CompoundOutput { .. } => vec![p("name", "Name", "name")],
        I::Compound { .. } => crate::ice::compound::definition(t)
            .map(|d| promoted(&d.parameters))
            .unwrap_or_default(),
        _ => vec![],
    }
}

pub fn table(t: &NodeType) -> Vec<Parm> {
    match t {
        NodeType::Compound { .. } => {
            crate::node_graph::compound::with_definition(t, |d| promoted(&d.parameters)).unwrap_or_default()
        }
        NodeType::CreateCube { .. } => [placed("location"), vec![p("size", "Size", "size")]].concat(),
        NodeType::CreateSphere { .. } => [
            placed("location"),
            vec![p("radius", "Radius", "radius"), p("segments", "Segments", "segments")],
        ]
        .concat(),
        NodeType::CreateGrid { .. } => [
            placed("location"),
            vec![
                p("rows", "Rows", "rows"),
                p("columns", "Columns", "cols"),
                p("size", "Size", "size"),
            ],
        ]
        .concat(),
        NodeType::Transform { .. } => vec![
            p("translate", "Translate", "translation"),
            p("rotate", "Rotate", "rotation"),
            p("scale", "Scale", "scale"),
            p("pivot", "Pivot", "pivot"),
            p("rotate_order", "Rotate Order", "order"),
        ],
        NodeType::Merge { .. } => vec![p("mode", "Mode", "mode"), p("inputs", "Inputs", "inputs")],
        NodeType::Camera { .. } => [
            placed("location"),
            vec![
                p("projection", "Projection", "camera/projection"),
                p("focal_length", "Focal Length", "camera/focal_length"),
                p(
                    "horizontal_aperture",
                    "Horizontal Aperture",
                    "camera/horizontal_aperture",
                ),
                p("vertical_aperture", "Vertical Aperture", "camera/vertical_aperture"),
                p(
                    "horizontal_aperture_offset",
                    "Horizontal Aperture Offset",
                    "camera/horizontal_aperture_offset",
                ),
                p(
                    "vertical_aperture_offset",
                    "Vertical Aperture Offset",
                    "camera/vertical_aperture_offset",
                ),
                p("clipping_range", "Clipping Range", "camera/clipping_range"),
                p("f_stop", "F-Stop", "camera/f_stop"),
                p("focus_distance", "Focus Distance", "camera/focus_distance"),
                p("shutter_open", "Shutter Open", "camera/shutter_open"),
                p("shutter_close", "Shutter Close", "camera/shutter_close"),
            ],
        ]
        .concat(),
        NodeType::Light { light, .. } => {
            let mut out = placed("location");
            out.push(p("light_type", "Type", "light/kind"));
            for d in light.params() {
                out.push(Parm {
                    name: light_name(&d.name),
                    label: d.shown().to_string(),
                    source: Source::Light(d.name.clone()),
                    colour: d.ty.starts_with("color"),
                });
            }
            out
        }
        NodeType::LoadUsd { .. } => vec![
            p("path", "File", "path"),
            p("mode", "Mode", "mode"),
            p("location", "Primitive Location", "location"),
            p("prim", "Prim", "prim"),
            p("convert", "Convert", "convert"),
        ],
        NodeType::GatherAssets { .. } => vec![
            p("group_by", "Group By", "group_by"),
            p("location", "Location", "location"),
            p("mode", "Mode", "mode"),
        ],
        NodeType::WriteUsd { .. } => vec![
            p("path", "File", "path"),
            p("frames", "Frames", "frames"),
            p("start", "Start", "start"),
            p("end", "End", "end"),
            p("step", "Step", "step"),
            p("flatten", "Flatten", "flatten"),
        ],
        NodeType::RenderCommand { .. } => vec![
            p("command", "Command", "command/line"),
            p("write_first", "Write USD First", "command/write_first"),
            p("per_frame", "Per Frame", "command/per_frame"),
            p("custom_range", "Custom Range", "command/custom_range"),
            p("start", "Start", "command/start"),
            p("end", "End", "command/end"),
            p("folder", "Folder", "command/folder"),
        ],
        NodeType::RenderNode { .. } => vec![
            p("mode", "Mode", "mode"),
            p("inputs", "Inputs", "inputs"),
            p("path", "Path", "description"),
            p("frames", "Frames", "frames"),
            p("start", "Start", "start"),
            p("end", "End", "end"),
            p("step", "Step", "step"),
        ],
        NodeType::RenderSettings { renderer } => {
            let mut out = vec![
                p("location", "Primitive Location", "renderer/location"),
                p("renderer", "Renderer", "renderer/renderer"),
                p("half_float", "Half float", "renderer/half"),
            ];
            if let Some(def) = crate::core::renderers::definition(&renderer.renderer) {
                for d in &def.params {
                    out.push(Parm {
                        name: renderer_name(&d.name),
                        label: d.shown().to_string(),
                        source: Source::Renderer(d.name.clone()),
                        colour: d.ty.starts_with("color"),
                    });
                }
            }
            out
        }
        // Images
        NodeType::LoadImage { .. } => vec![p("path", "File", "path"), p("colour_space", "Colour space", "colour")],
        NodeType::WriteImage { .. } => vec![
            p("path", "File", "path"),
            p("colour_space", "Colour space", "colour"),
            p("frames", "Frames", "frames"),
            p("start", "Start", "start"),
            p("end", "End", "end"),
        ],
        NodeType::ImageMerge { .. } => vec![
            p("operation", "Operation", "op"),
            p("mix", "Mix", "mix"),
            p("bounds", "Bounds", "bounds"),
            p("inputs", "Inputs", "inputs"),
        ],
        NodeType::ColourCorrect { .. } => vec![
            p("exposure", "Exposure", "grade/exposure"),
            p("contrast", "Contrast", "grade/contrast"),
            p("pivot", "Pivot", "grade/pivot"),
            p("saturation", "Saturation", "grade/saturation"),
            p("gamma", "Gamma", "grade/gamma"),
            rgb("gain", "Gain", "grade/gain"),
            rgb("offset", "Offset", "grade/offset"),
            p("clamp_black", "Clamp black", "grade/clamp_black"),
            p("clamp_white", "Clamp white", "grade/clamp_white"),
            p("layers", "Layers", "layers"),
        ],
        NodeType::Shuffle { .. } => vec![
            p("red", "Red", "sources/0"),
            p("green", "Green", "sources/1"),
            p("blue", "Blue", "sources/2"),
            p("alpha", "Alpha", "sources/3"),
            p("into_layer", "Into layer", "to"),
        ],
        NodeType::DeleteChannels { .. } => vec![
            p("channels", "Channels", "pattern"),
            p("keep", "Keep only them", "keep"),
        ],
        NodeType::Constant { .. } => vec![
            rgb("colour", "Colour", "colour"),
            p("width", "Width", "width"),
            p("height", "Height", "height"),
        ],
        NodeType::Crop { .. } => vec![
            p("x", "Corner X", "x"),
            p("y", "Corner Y", "y"),
            p("width", "Width", "width"),
            p("height", "Height", "height"),
            p("set_frame", "Set the frame", "frame"),
        ],
        NodeType::Reformat { .. } => vec![
            p("width", "Width", "width"),
            p("height", "Height", "height"),
            p("fit", "Fit", "fit"),
            p("filter", "Filter", "filter"),
            p("black_outside", "Black outside", "black_outside"),
            p("clamp", "Clamp", "clamp"),
            p("preserve_bbox", "Preserve bounding box", "preserve_bbox"),
        ],
        NodeType::Transform2D { .. } => vec![
            p("translate", "Translate", "translate"),
            p("rotate", "Rotate", "rotate"),
            p("scale", "Scale", "scale"),
            p("pivot", "Pivot", "pivot"),
            p("filter", "Filter", "filter"),
        ],
        NodeType::Blur { .. } => vec![p("size", "Size", "size"), p("gaussian", "Gaussian", "gaussian")],
        NodeType::Defocus { .. } => vec![p("size", "Size", "size"), p("aspect", "Aspect", "aspect")],
        NodeType::Invert { .. } => vec![p("channels", "Channels", "channels")],
        NodeType::Premultiply { .. } => vec![p("undo", "Unpremultiply", "undo")],
        NodeType::GenerateCurves { .. } => vec![
            p("location", "Primitive Location", "location"),
            p("count", "Count", "count"),
            p("density", "Density", "density"),
            p("length", "Length", "length"),
            p("length_map", "Length Map", "length_map"),
            p("width", "Width", "width"),
            p("points", "Points", "points"),
            p("seed", "Seed", "seed"),
            p("guides", "Guides", "guides"),
            p("radius", "Radius", "radius"),
        ],
        _ => vec![],
    }
}

/// A value of a light's or renderer's definition as JSON: numbers, strings,
/// lists, as Python takes them.
pub fn value_json(v: &Value) -> serde_json::Value {
    use serde_json::json;
    match v {
        Value::Bool(b) => json!(b),
        Value::Int(i) => json!(i),
        Value::Float(f) => json!(f),
        Value::Double(f) => json!(f),
        Value::String(s) | Value::Token(s) | Value::Asset(s) => json!(s),
        Value::Float2(a) => json!(a),
        Value::Float3(a) | Value::Color3f(a) => json!(a),
        Value::Float4(a) => json!(a),
        Value::IntArray(a) => json!(a),
        Value::FloatArray(a) => json!(a),
        Value::Float3Array(a) | Value::Color3fArray(a) => json!(a),
        Value::StringArray(a) | Value::TokenArray(a) => json!(a),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_snake_case_without_namespaces() {
        assert_eq!(light_name("inputs:shaping:cone:angle"), "shaping_cone_angle");
        assert_eq!(light_name("inputs:texture:file"), "texture_file");
        assert_eq!(light_name("treatAsPoint"), "treat_as_point");
        assert_eq!(renderer_name("rray:samples"), "samples");
        assert_eq!(renderer_name("arnold:AA_samples"), "aa_samples");
        assert_eq!(renderer_name("rray:subsurfaceGuiding"), "subsurface_guiding");
    }

    /// Every declared path is one the operator has: read from it, written back.
    #[test]
    fn every_declared_path_is_there() {
        for (_, _, entries) in crate::node_graph::ui::catalog() {
            for (t, _) in entries {
                let v = serde_json::to_value(&t).unwrap();
                for parm in table(&t) {
                    if let Source::Path(path) = parm.source {
                        assert!(
                            crate::compounds::get(&v, path).is_some(),
                            "{}: {} has no {path}",
                            crate::node_graph::ui::default_name(&t),
                            parm.name
                        );
                    }
                }
                // Names unique per operator
                let mut names: Vec<String> = table(&t).into_iter().map(|p| p.name).collect();
                names.sort();
                let n = names.len();
                names.dedup();
                assert_eq!(
                    n,
                    names.len(),
                    "{}: a name twice",
                    crate::node_graph::ui::default_name(&t)
                );
            }
        }
    }
}
