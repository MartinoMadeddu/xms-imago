use crate::core::geo_mesh::GeoMesh;
use glam::Vec3;

// SHARED IDs

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct NodeId(pub usize);

/// Primitive paths dragged out of the Scene Explorer (the selected rows, or the
/// one row dragged): dropped on an operator, its Prims Location tab or its "+
/// Add Location", they join the operator's Primitive Locations.
#[derive(Clone, Debug)]
pub struct DraggedPrims(pub Vec<String>);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ConnectionId(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct IceGraphId(pub usize);

// Scene object ID — one per visible object in the scene explorer
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SceneObjectId(pub usize);

// OUTER NODE TYPES

/// Vec3 stored as a plain array in saved graphs.
mod vec3_array {
    use glam::Vec3;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    pub fn serialize<S: Serializer>(v: &Vec3, s: S) -> Result<S::Ok, S::Error> {
        v.to_array().serialize(s)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec3, D::Error> {
        <[f32; 3]>::deserialize(d).map(Vec3::from_array)
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum NodeType {
    /// The shapes. `location` is the Primitive Location: the path of the
    /// primitive the shape is, in the scene (`/cube`, `/set/props/box1`). Its
    /// parents are plain Xforms. Graphs saved before it existed get the
    /// default.
    CreateCube {
        size: f32,
        #[serde(default = "cube_location")]
        location: String,
        #[serde(flatten)]
        xform: Xform,
    },
    CreateSphere {
        radius: f32,
        segments: u32,
        #[serde(default = "sphere_location")]
        location: String,
        #[serde(flatten)]
        xform: Xform,
    },
    CreateGrid {
        rows: u32,
        cols: u32,
        size: f32,
        #[serde(default = "grid_location")]
        location: String,
        #[serde(flatten)]
        xform: Xform,
    },
    /// A camera at its Primitive Location (`/camera` by default), placed by
    /// its `xform` (no scale), looking down its -Z. Its lens, gate and
    /// clipping as USD has them. See `core::camera`.
    Camera {
        #[serde(default = "camera_location")]
        location: String,
        #[serde(flatten)]
        xform: Xform,
        #[serde(default)]
        camera: crate::core::camera::Camera,
    },
    /// A UsdLux light at its Primitive Location (`/lights/$OPNAME` by default),
    /// placed by its `xform` (its size is its own: width, height, radius):
    /// Dome,
    /// Rect, Sphere (a point light when treated as one), Disk, Cylinder,
    /// Distant, chosen by its Type. The add menu has an entry per type, each
    /// this operator set to it. See `core::light`.
    Light {
        #[serde(default)]
        location: String,
        #[serde(flatten)]
        xform: Xform,
        #[serde(default)]
        light: crate::core::light::Light,
    },
    /// An OpenVDB file, or one of a sequence (`smoke.$F4.vdb`, `####`): a
    /// USD `Volume` at its Primitive Location (`/volumes/$OPNAME` by
    /// default), a field per grid. See `core::volume`.
    LoadVdb {
        path: String,
        #[serde(default)]
        location: String,
    },
    /// An image file, or one of a sequence (`plate.####.exr`, `$F4`): its
    /// pixels, every layer of an EXR. What the Image Viewer shows when it is
    /// viewed. `colour`: the colour space it is in, from the config; empty, by
    /// the file (an EXR or HDR in the rendering space, others as sRGB).
    LoadImage {
        path: String,
        #[serde(default)]
        colour: String,
    },
    /// Image operators (`core::image_ops`): images in, an image out, in the
    /// rendering space, alpha premultiplied.
    ///
    /// B, then each A laid over it (`inputs`: how many, B and the As, one
    /// kept free).
    ImageMerge {
        #[serde(default = "two_inputs")]
        inputs: u32,
        #[serde(default)]
        op: crate::core::image_ops::MergeOp,
        #[serde(default = "one_f32")]
        mix: f32,
        #[serde(default)]
        bounds: crate::core::image_ops::Bounds,
    },
    /// Exposure, contrast, saturation, gamma, gain and offset; the beauty, and
    /// layers matching `layers`.
    ColourCorrect {
        #[serde(default)]
        grade: crate::core::image_ops::Grade,
        #[serde(default)]
        layers: String,
    },
    /// Red, green, blue and alpha each from a channel of the image (`R`,
    /// `diffuse.r`), of the second input (`2:R`), or 0 or 1; written into the
    /// beauty or the layer `to`.
    Shuffle {
        #[serde(default)]
        sources: [String; 4],
        #[serde(default)]
        to: String,
    },
    /// Channels matching `pattern` deleted, or (`keep`) only those kept.
    DeleteChannels {
        #[serde(default)]
        pattern: String,
        #[serde(default)]
        keep: bool,
    },
    /// A flat colour, `width` by `height`.
    Constant {
        colour: [f32; 4],
        width: u32,
        height: u32,
    },
    /// The pixels inside a box of the frame; with `frame`, the frame the box.
    Crop {
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        #[serde(default = "true_bool")]
        frame: bool,
    },
    /// A new frame size, the picture fitted, filled or stretched.
    Reformat {
        width: u32,
        height: u32,
        #[serde(default)]
        fit: crate::core::image_ops::Fit,
        #[serde(default)]
        filter: crate::core::image_ops::Filter,
        /// Pixels beyond the new frame kept
        #[serde(default)]
        preserve_bbox: bool,
        /// Outside the source black; off, its edge carried on
        #[serde(default = "true_bool")]
        black_outside: bool,
        /// A sharp filter kept from haloing
        #[serde(default)]
        clamp: bool,
    },
    /// Moved, turned (degrees) and scaled about a pivot, in frame pixels.
    Transform2D {
        translate: [f32; 2],
        rotate: f32,
        scale: [f32; 2],
        pivot: [f32; 2],
        #[serde(default)]
        filter: crate::core::image_ops::Filter,
    },
    /// Blurred by `size` pixels across and down.
    Blur {
        size: [f32; 2],
        #[serde(default = "true_bool")]
        gaussian: bool,
    },
    /// The beauty's channels `channels` turned over (1 − v).
    Invert {
        #[serde(default)]
        channels: crate::core::image_ops::InvertChannels,
    },
    /// Out of focus: spread over a disc `size` pixels across, `aspect` its
    /// height over its width.
    Defocus {
        size: f32,
        #[serde(default = "one_f32")]
        aspect: f32,
    },
    /// The beauty's colour multiplied by its alpha, or (`undo`) divided.
    Premultiply {
        #[serde(default)]
        undo: bool,
    },
    /// Write its image to a file, a frame or a range (`$F4` in the name), in
    /// colour space `colour` (empty: by the file, EXR in the rendering space,
    /// others sRGB). Its image passes through.
    WriteImage {
        path: String,
        #[serde(default)]
        colour: String,
        #[serde(default)]
        frames: WriteFrames,
        #[serde(default = "one_i64")]
        start: i64,
        #[serde(default = "one_i64")]
        end: i64,
    },
    /// A USD file. `mode`: sublayered at its own paths, or one prim of it
    /// (`prim`, else its default prim) referenced or payloaded at `location`
    /// (`/root` by default). Graphs saved before the modes sublayer.
    LoadUsd {
        path: String,
        #[serde(default)]
        mode: crate::usd_scene::LoadMode,
        #[serde(default = "reference_location")]
        location: String,
        #[serde(default)]
        prim: String,
        /// Turn the stage to Y-up and metres by its `upAxis` and
        /// `metersPerUnit`. Off: as authored, as USD composes it and renderers
        /// read it.
        #[serde(default)]
        convert: bool,
        /// The population mask: only the prims at these paths, what is below
        /// them and the prims above them are read. Empty: the whole stage.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        mask: Vec<String>,
        /// Which payloads are loaded: all (graphs saved before), or none,
        /// then those loaded and unloaded on Scene Explorer rows.
        #[serde(default, skip_serializing_if = "crate::usd_scene::Payloads::is_default")]
        payloads: crate::usd_scene::Payloads,
    },
    /// What belongs to a shot, gathered: the files a source lists (a folder
    /// pattern, or a manifest), grouped into items, each loaded as Load USD
    /// loads a file (referenced at its location by default) and merged with
    /// what comes in. Cooked from a snapshot kept with the graph, one per
    /// query: Refresh asks the source again. See `core::gather`.
    GatherAssets {
        #[serde(default)]
        source: crate::core::gather::Source,
        /// The fields that make an item one thing, comma-separated.
        #[serde(default = "gather_group_by")]
        group_by: String,
        /// Where each item goes, its `{fields}` filled in.
        #[serde(default = "gather_location")]
        location: String,
        #[serde(default = "gather_mode")]
        mode: crate::usd_scene::LoadMode,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        overrides: Vec<crate::core::gather::Override>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        added: Vec<crate::core::gather::Added>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        snapshots: Vec<crate::core::gather::Snapshot>,
    },
    /// Write what the network changed in its stages as a USD override layer,
    /// over `frames`: what changes from frame to frame as time samples.
    WriteUsd {
        path: String,
        #[serde(default)]
        frames: WriteFrames,
        /// A custom range's first and last frames, and the step between.
        #[serde(default = "one_i64")]
        start: i64,
        #[serde(default = "hundred_twenty")]
        end: i64,
        #[serde(default = "one_f32")]
        step: f32,
        /// One file of the whole scene, the stages and Imago's changes
        /// composed (USD's flatten), not an override layer over the files.
        #[serde(default)]
        flatten: bool,
    },
    /// Mark packed primitives whose path matches a pattern as picked.
    PickPrims {
        pattern: String,
    },
    /// Remove packed primitives whose path matches a pattern, or keep only
    /// those.
    PrunePrims {
        pattern: String,
        keep: bool,
    },
    /// One value per primitive, set on the prims its Prims Location tab names:
    /// a constant primvar (Object) or the prim's own attribute or metadata
    /// (Property), one per row. See `core::set_attribute`.
    SetAttribute {
        rows: Vec<crate::core::set_attribute::SetRow>,
    },
    /// The prims its Primitive Locations name, edited as what they are
    /// (`kind`: Xform, Mesh, Curves, Points, Camera, Light): its form shows the
    /// target's values; those changed (`edits`, by name, as plain JSON) are
    /// overrides, the only values applied. See `core::edit_primitive`.
    EditPrimitive {
        #[serde(default)]
        kind: crate::core::edit_primitive::EditKind,
        #[serde(default)]
        edits: std::collections::BTreeMap<String, serde_json::Value>,
    },
    /// What is done to prims from the Viewer and the Selection bar, kept as
    /// steps of absolute overrides by prim (`core::interactive_edit_session`): one
    /// operator for a session of edits, where each would otherwise be an
    /// Edit Primitive.
    #[serde(alias = "EditSession")]
    InteractiveEditSession {
        #[serde(default)]
        steps: Vec<crate::core::interactive_edit_session::Step>,
    },
    /// Prims moved under `parent` (made as an Xform when the scene has none),
    /// each with what is below it: those its Prims Location tab names, or
    /// every root prim (`mode`). `keep_world`: they stay where they were in
    /// the world. See `core::reparent`.
    Reparent {
        #[serde(default)]
        parent: String,
        #[serde(default)]
        mode: crate::core::reparent::ReparentMode,
        #[serde(default = "yes")]
        keep_world: bool,
    },
    /// Prims the Prims Location tab names, renamed: `find` replaced by
    /// `replace`, then `prefix` and `suffix` added. See `core::rename`.
    Rename {
        #[serde(default)]
        find: String,
        #[serde(default)]
        replace: String,
        #[serde(default)]
        prefix: String,
        #[serde(default)]
        suffix: String,
    },
    /// Copies of the prims the Prims Location tab names, beside them, each
    /// with what is below it. See `core::rename`.
    Duplicate {
        #[serde(default)]
        copies: crate::core::rename::Copies,
    },
    /// Attributes of the primitives' geometry the `names` pattern names taken
    /// away, in `context` or any. See `core::attribute_edit`.
    DeleteAttribute {
        #[serde(default)]
        names: String,
        #[serde(default)]
        context: Option<crate::core::geo::Context>,
    },
    /// Attributes of the primitives' geometry renamed: each word of `from` to
    /// the word of `to` in its place. See `core::attribute_edit`.
    RenameAttribute {
        #[serde(default)]
        from: String,
        #[serde(default)]
        to: String,
        #[serde(default)]
        context: Option<crate::core::geo::Context>,
    },
    /// Normals made from the primitives' geometry, per `context` (Point,
    /// Corner or Face): the faces around each weighed by `weighting`; per
    /// Corner, hard where they meet at more than `cusp` degrees. See
    /// `core::frames`.
    Normals {
        #[serde(default = "point_context")]
        context: crate::core::geo::Context,
        #[serde(default)]
        weighting: crate::core::geo::frames::Weighting,
        #[serde(default = "default_cusp")]
        cusp: f32,
    },
    /// Tangents made from the primitives' geometry, per `context` (Point or
    /// Corner): a mesh's along U of `uv` (else `st`) or its edges, a curve's
    /// along it; `bitangents` too when on. See `core::frames`.
    Tangents {
        #[serde(default = "point_context")]
        context: crate::core::geo::Context,
        #[serde(default)]
        from: crate::core::geo::frames::TangentsFrom,
        #[serde(default)]
        uv: String,
        #[serde(default)]
        bitangents: bool,
    },
    /// Values painted on prims' points in the Viewer, put on its output as
    /// point attributes, one per channel (`core::paint`). The values are kept
    /// in their own file beside the graph. Was `Paint`.
    #[serde(alias = "Paint")]
    PaintAttribute {
        channels: Vec<crate::core::paint::Channel>,
        /// The channel the brush paints and the Viewer shows.
        #[serde(default)]
        active: usize,
        data: crate::core::paint::PaintData,
        /// Per point, or Mesh Colors at a density.
        #[serde(default)]
        resolution: crate::core::paint::Resolution,
    },
    /// Curves grown on the skins coming in (the picked meshes, or every
    /// one), each carrying its root, shaped by the curves on its second
    /// input, Guide Curves, when there are some. See `core::groom`.
    GenerateCurves {
        #[serde(flatten)]
        settings: crate::core::groom::Generate,
    },
    /// Clump spines grown from the hair coming in: Generate Curves' code,
    /// set for spines (`core::groom::spines_preset`), the hair taking the
    /// guides' place. See `core::groom::generate_spines`.
    GenerateSpines {
        #[serde(flatten)]
        settings: crate::core::groom::Generate,
    },
    /// Broad smooth noise on curves, breaking up their flow. See
    /// `core::groom_fx`.
    Scraggle {
        #[serde(flatten)]
        settings: crate::core::groom_fx::Scraggle,
    },
    /// Curves drawn by hand on a skin in the Viewer, root to tip, lifted off
    /// it: quick flow curves to guide Generate Curves. See
    /// `core::draw_curves`.
    DrawCurves {
        #[serde(flatten)]
        settings: crate::core::draw_curves::DrawCurves,
    },
    /// Hairs pulled together around the spines wired into its Clump Curves.
    /// See `core::groom_clump`.
    Clump {
        #[serde(flatten)]
        settings: crate::core::groom_clump::Clump,
    },
    /// A mask made once (painted maps, noise, a ramp along the curves, a
    /// random share) and written on the curves by name, for other
    /// operators' masks to read. See `core::groom_mask`.
    GroomMask {
        #[serde(flatten)]
        settings: crate::core::groom_mask::GroomMask,
    },
    /// Curves turned rigidly about their roots, towards the skin's normal or
    /// away. See `core::groom_fx::lift`.
    Lift {
        #[serde(flatten)]
        settings: crate::core::groom_fx::Lift,
    },
    /// Curves made longer or shorter: scaled, or trimmed and extended. See
    /// `core::groom_fx::lengthen`.
    Length {
        #[serde(flatten)]
        settings: crate::core::groom_fx::Length,
    },
    /// Fine fast jitter along curves. See `core::groom_fx`.
    Frizz {
        #[serde(flatten)]
        settings: crate::core::groom_fx::Frizz,
    },
    /// Curves brushed in the Viewer (comb, length, cut, smooth, lift,
    /// delete), kept as layers of offsets by each curve's root, so changes
    /// upstream show through. See `core::groom_session`.
    #[serde(alias = "GroomSession", alias = "InteractiveGroom")]
    GroomBrushes {
        #[serde(flatten)]
        session: crate::core::groom_session::Session,
    },
    /// Interactive Groom: groom operators as a stack of layers inside one
    /// node, run top to bottom. See `core::groom_stack`.
    /// Bend: curves curled smoothly towards the skin. See `core::groom_fx`.
    Bend {
        #[serde(flatten)]
        settings: crate::core::groom_fx::Bend,
    },
    /// Collide: hair kept out of its skin. See `core::groom_collide`.
    Collide {
        #[serde(flatten)]
        settings: crate::core::groom_collide::Collide,
    },
    GroomStack {
        #[serde(flatten)]
        stack: crate::core::groom_stack::GroomStack,
    },
    /// Light linking as a table: a row per link, its lights and prims (paths,
    /// patterns, `%collection`) with Light and Shadow on, off or as they come
    /// in. Written as the lights' `lightLink` and `shadowLink` collections.
    /// See `core::light_link`.
    LightLinker {
        #[serde(default)]
        links: Vec<crate::core::light_link::Link>,
    },
    /// A collection `name` on the prim at `location` (made where there is none):
    /// the prims `includes` names (paths or patterns, `%other`) less those
    /// `excludes` names, with what is below them unless `explicit_only`.
    /// Taken by `%name` in any Prims Location list. See `core::collections`.
    Collection {
        #[serde(default)]
        name: String,
        #[serde(default = "collection_location", alias = "holder")]
        location: String,
        #[serde(default)]
        includes: Vec<String>,
        #[serde(default)]
        excludes: Vec<String>,
        #[serde(default)]
        explicit_only: bool,
    },
    /// Variants of the stages coming in: `choices` chooses them (Select),
    /// composing the stage again. See `core::variant`.
    /// Create: a variant set `set` on the prim at `location`, a variant per
    /// input after the scene (named by `names`), `selected` shown.
    Variant {
        #[serde(default)]
        mode: crate::core::variant::VariantMode,
        #[serde(default)]
        choices: Vec<crate::core::variant::Choice>,
        #[serde(default)]
        location: String,
        #[serde(default)]
        set: String,
        #[serde(default)]
        names: Vec<String>,
        #[serde(default)]
        selected: String,
    },
    /// A UsdPreviewSurface material with fixed inputs, named by the operator.
    /// Material Binding puts it in the scene. See `core::material`.
    Material {
        #[serde(default)]
        surface: crate::core::material::PreviewSurface,
    },
    /// A material made from a graph of MaterialX nodes, named by the operator,
    /// as Material is. The graph is saved as the MaterialX document it is. See
    /// `materialx`.
    MaterialX {
        #[serde(with = "crate::materialx::saved")]
        graph: xms_matx::Graph,
    },
    /// Materials put in the scene and bound to prims. Input 0 is the scene;
    /// inputs 1 and on, on the node's left, one material each. Each row of its
    /// Prims Location tab binds what its `bindings` entry says: the material
    /// input of the row's number unless chosen. `library`: the Material Library
    /// Location the materials go under. `inputs`: how many material inputs (one
    /// more is added when the last is wired). See `core::material::bind`.
    MaterialBinding {
        #[serde(default = "material_library")]
        library: String,
        #[serde(default = "one_input")]
        inputs: u32,
        #[serde(default)]
        bindings: Vec<crate::core::material::BindTo>,
        /// Each row's purpose and strength, by row.
        #[serde(default)]
        options: Vec<crate::core::material::BindOptions>,
    },
    // Render
    /// The RenderSettings prim (what is rendered: camera, resolution, overscan,
    /// motion blur, depth of field, purposes) and a RenderProduct (the image
    /// file). The one the layer names. See `core::render`. Was RenderScene
    /// Settings: graphs saved with that name still open.
    #[serde(alias = "RenderSceneSettings")]
    RenderCommons {
        #[serde(default)]
        scene: crate::core::render::SceneSettings,
    },
    /// A renderer's settings (Karma, Arnold, one from a definition file, or
    /// Custom with settings typed in) on the RenderSettings prim the scene has,
    /// and its standard AOVs ticked as RenderVars.
    RenderSettings {
        #[serde(default)]
        renderer: crate::core::render::RendererSettings,
    },
    /// Renderers' settings per prim (Rray's, Arnold's: subdivision,
    /// displacement, visibility…), on the prims its Prims Location names, as
    /// Solaris' Render Geometry Settings. Only the values ticked are set, by
    /// attribute name; each renderer reads its own.
    GeometryRenderSettings {
        #[serde(default)]
        values: std::collections::BTreeMap<String, crate::core::properties::Value>,
    },
    /// RenderVars (AOVs) of a product, set or overridden row by row.
    RenderVariables {
        #[serde(default)]
        vars: crate::core::render::Variables,
    },
    /// A command line run on the system when its Run is pressed, never on cook:
    /// husk on the layer the Write USD above it writes (`{usd}`). What comes in
    /// is handed on. See `core::command`.
    RenderCommand {
        #[serde(default)]
        command: crate::core::render::CommandSettings,
    },
    /// Renders what comes into it, its inputs merged as Merge's (a scene, A,
    /// B, C… one more when the last is wired), when Local Submit is pressed
    /// or from the command line (`xms --headless … --node NAME`), never on
    /// cook. `mode`: Imago's renderer, to the Render Settings' products; or
    /// the scene description written to `description`, for another command;
    /// or Custom (nothing yet). Over `frames` (its own `start`, `end`, `step`
    /// when Custom). What comes in goes out.
    RenderNode {
        #[serde(default)]
        mode: RenderMode,
        #[serde(default = "two_inputs")]
        inputs: u32,
        #[serde(default = "description_path")]
        description: String,
        #[serde(default)]
        frames: WriteFrames,
        #[serde(default = "one_i64")]
        start: i64,
        #[serde(default = "hundred_twenty")]
        end: i64,
        #[serde(default = "one_f32")]
        step: f32,
    },
    /// `{name}` variables of its own for every operator below it (see
    /// `node_graph::from_above`): a shot, a variant. What comes in is handed
    /// on.
    SetVariable {
        #[serde(default)]
        vars: Vec<crate::core::vars::Variable>,
    },
    /// Merge packed primitives into one mesh.
    UnpackPrims,
    /// Moves whatever comes in: a mesh, packed primitives (the picked ones, or
    /// every one), or a clip. A clip moves by its top joints, so a skinned mesh
    /// follows its skeleton once and is not moved a second time. `rotation` in
    /// radians, turned in `order`; scale and rotation about `pivot`, as USD's
    /// xformOp:translate:pivot does.
    Transform {
        #[serde(with = "vec3_array")]
        translation: Vec3,
        #[serde(with = "vec3_array")]
        rotation: Vec3,
        #[serde(with = "vec3_array")]
        scale: Vec3,
        #[serde(default, with = "vec3_array")]
        pivot: Vec3,
        /// Graphs saved before there was a choice turned as ZYX does.
        #[serde(default = "RotationOrder::before_orders")]
        order: RotationOrder,
    },
    /// Its inputs as one, in order: on the same path the later input is the
    /// stronger. What it does follows `mode`: see `MergeMode`. Graphs saved
    /// before the mode existed get Auto (`graph_io`). `inputs`: how many (one
    /// more is added when the last is wired); two in graphs saved before.
    Merge {
        #[serde(default)]
        mode: MergeMode,
        #[serde(default = "two_inputs")]
        inputs: u32,
    },
    /// Keys on the parameters of the operator wired into it, in a time of its
    /// own: the keys are on local frames, local frame 0 falls on scene frame
    /// `start`, and the animation lasts until `end` (held before and after).
    /// Its output is that operator cooked again with those parameters.
    /// `inherited`: that operator's parameters, kept in step with it, so they
    /// can be keyed here (`node_graph::local`).
    LocalAnimation {
        start: i64,
        end: i64,
        #[serde(default)]
        inherited: serde_json::Value,
    },
    /// Its inputs as one, as Merge does, each animation first moved or
    /// stretched in time as `align` says, against input A's range or the
    /// longest or shortest. `match_rate`: clips coming in are resampled to the
    /// scene's rate first. `inputs`: how many, one more added when the last is
    /// wired.
    MergeAnimation {
        #[serde(default)]
        align: AnimAlign,
        #[serde(default)]
        match_rate: bool,
        #[serde(default = "two_inputs")]
        inputs: u32,
    },
    /// An ICE node: an ICE graph run on what comes in. Saved as "Subnet" by
    /// earlier versions.
    #[serde(alias = "Subnet")]
    /// An ICE graph run on the geometry coming in. `references`: how many
    /// reference inputs follow the geometry (one kept free), whose primitives
    /// the graph reads by number (Get Reference).
    /// `params`: its parameters' values, by name, as JSON: the value it gives
    /// each Parameter node of its graph (kept for every one, its default
    /// until set: `ice::compound::keep_params`), and those of its graph's
    /// node settings promoted to it (`IceGraph::parameters`; a default is not
    /// kept). What a scene compound's promoted parameter can drive.
    Ice {
        id: IceGraphId,
        name: String,
        #[serde(default = "one_reference")]
        references: u32,
        #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
        params: std::collections::BTreeMap<String, serde_json::Value>,
        /// An ISnippet: its graph one Snippet node, locked (not gone inside),
        /// its pane the snippet's; Make ICE Graph gives its nodes as an
        /// ICreationEngine of their own.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        snippet: bool,
        /// An Interactive Groom: its graph an Object graph of groom nodes on
        /// the skin, its Parameters the groom's layer tree
        /// (`properties::groom_graph`).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        groom: bool,
    },
    // The Output node is gone: the view flag says what the scene is. Graphs
    // saved with one have it taken out when read (`graph_io`).

    // Animation
    // Each of these outputs a whole clip. Time is not a parameter: the
    // timeline samples the clip of the selected node.
    LoadFbx {
        path: String,
        take: u32,
    },
    TestClip {
        seconds: f32,
        fps_num: u32,
        fps_den: u32,
    },
    RenameJoints {
        find: String,
        replace: String,
        strip_namespace: bool,
        prefix: String,
    },
    /// Frames removed from the head and the tail of the incoming clip.
    TrimClip {
        head: u32,
        tail: u32,
    },
    Retime {
        fps_num: u32,
        fps_den: u32,
        mode: RetimeMode,
    },
    SetTimecode {
        hours: u32,
        minutes: u32,
        seconds: u32,
        frames: u32,
        drop_frame: bool,
    },

    // Batch / export
    /// One FBX out of a folder, chosen by index into the sorted file list.
    LoadFbxDir {
        dir: String,
        index: u32,
        take: u32,
    },
    /// One output per entry: the picked joint and everything below it.
    SplitSkeleton {
        picks: Vec<SplitPick>,
    },
    /// Single-frame neutral pose. `hip_height` is in centimetres.
    AutoTPose {
        set_hip_height: bool,
        hip_height: f32,
    },
    /// Manual corrections on top of a pose.
    FixPose {
        edits: Vec<crate::core::anim::PoseEdit>,
    },
    /// Spheres and cylinders bound to the skeleton.
    ProxySkin {
        thickness: f32,
    },
    /// Passes the clip through. Writing happens from the properties panel.
    /// `mesh`: also write the skinned mesh, skin and bind pose. Off, the file
    /// holds the skeleton and its motion only, which is what an engine imports
    /// onto a skeleton it already has. Graphs saved before the switch existed
    /// wrote the mesh, and still do.
    WriteFbx {
        path: String,
        #[serde(default = "yes")]
        mesh: bool,
    },

    // Mocap tools
    /// Swap left and right.
    MirrorClip,
    /// Gaussian filter over time. `radius` in frames.
    SmoothClip {
        radius: u32,
        amount: f32,
        translations: bool,
    },
    /// Hold the hips over their starting point.
    InPlace {
        keep_height: bool,
        to_root: bool,
    },
    /// Graphs saved before Transform took clips. Read, then turned into a
    /// Transform node (`graph_io`).
    TransformClip {
        translate: [f32; 3],
        rotate: [f32; 3],
        scale: f32,
    },
    /// First input followed by the second, cross-faded over `blend` frames.
    BlendClips {
        blend: u32,
        align: bool,
    },
    /// Ease the end into the start so the clip cycles.
    LoopClip {
        blend: u32,
    },
    /// Motion of the first input on the skeleton of the second.
    Retarget,
    /// Says which joint is which part of a human, where the names do not. Slots
    /// not picked are read from the names. Body Collide and Retarget go by what
    /// the clip carries.
    Characterize {
        picks: crate::core::human::Picks,
    },
    /// Hands and feet of the first input sent where the second input (the
    /// motion before a retarget) has them, scaled; then the human pass.
    Reach {
        settings: crate::core::reach::ReachSettings,
    },
    /// The Body Collide node's human pass on its own: the first input put back
    /// within human limits against the second (the clip before it was moved).
    HumanLimits {
        limits: crate::core::human_ik::Limits,
    },
    /// A node that does not exist yet: named inputs and outputs, each input
    /// handed to the output of the same number unchanged, and a description of
    /// what it should do. Saved with the graph, to show how a new node should
    /// work.
    Placeholder {
        inputs: Vec<String>,
        outputs: Vec<String>,
        #[serde(default)]
        description: String,
        /// An operator this Imago cannot read (a newer Imago's), as the file
        /// had it: written back in its place on saving, so nothing is lost.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unknown: Option<serde_json::Value>,
    },
    /// Hands what comes in on to what follows, unchanged: geometry, a clip, a
    /// material. For laying out big graphs: a place to gather wires, a named
    /// point to branch from. Drawn narrower and square-cornered.
    PassThrough,
    /// What comes in goes on unchanged; a Write USD below it writes only what
    /// the operators after it change, as Solaris' Layer Break: the opinions
    /// above it, and the stages' files above it, are not in its layer. For a
    /// layer to compose over another (a shot's over its assets').
    LayerBreak,
    /// A compound placed in the graph (see `docs/dev/compounds.md`): it cooks the
    /// graph of its definition, found in the library by name, or of its own
    /// copy once made editable. Its ports, and its definition's version and
    /// hash, are kept as last seen: its wires stay while the definition cannot
    /// be found, and a changed definition is told.
    Compound {
        definition: String,
        #[serde(default)]
        version: u32,
        #[serde(default)]
        hash: u64,
        #[serde(default)]
        inputs: Vec<String>,
        #[serde(default)]
        outputs: Vec<String>,
        /// Its promoted parameters' values, by name.
        #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
        values: std::collections::BTreeMap<String, serde_json::Value>,
        /// Made editable: its own definition, no longer the library's.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        editable: Option<Box<crate::compounds::Definition>>,
    },
    /// Inside a compound: what comes into its input port `name`.
    CompoundInput {
        name: String,
    },
    /// Inside a compound: what goes out of its output port `name`. What comes
    /// in goes on.
    CompoundOutput {
        name: String,
    },
    /// Skin weights by proximity: each point of the geometry weighted to the
    /// nearest bones of the skeleton, in the skeleton's first frame.
    Capture {
        falloff: f32,
    },
    /// Geometry with skin weights, the skeleton it was weighted in, and an
    /// animation: the animation with that skin, joints matched by name.
    Skin,

    // Rigging (`core::rig`)
    /// One component's guide locators (a spine, an arm, a leg…), fitted to
    /// the mesh, added to the guides that come in.
    RigGuide {
        component: crate::core::rig::Component,
        #[serde(default)]
        side: crate::core::rig::Side,
        #[serde(default)]
        index: u32,
        /// The locator it hangs from; empty, the component's usual one.
        #[serde(default)]
        attach: String,
        autofit: bool,
        /// Spine or neck joints.
        segments: u32,
        /// Twist joints along each bone of an arm or a leg.
        twists: u32,
        fingers: Vec<crate::core::rig::Finger>,
        metacarpals: bool,
        /// Locators moved by hand after autofit.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        edits: Vec<crate::core::rig::guides::GuideEdit>,
        /// Its own word in its name (`aileron_L0`); empty, the component's.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        label: String,
        /// A machine part's or a chain's limits, travel, count, steering and
        /// the primitives it fits to.
        #[serde(default)]
        mech: crate::core::rig::MechParams,
    },
    /// A deform skeleton from guides, named and oriented for a target.
    BuildSkeleton {
        settings: crate::core::rig::build::BuildSettings,
    },
    /// Every point of the geometry to one joint, by regions grown along the
    /// surface.
    HardBind,
    /// Where joints' regions end, moved, tilted, grown or shrunk.
    Envelope {
        #[serde(default)]
        edits: Vec<crate::core::rig::bind::EnvelopeEdit>,
    },
    /// Each joint swept within its limits, then whole-body poses.
    RangeOfMotion {
        settings: crate::core::rig::rom::RomSettings,
    },
    /// The Base's topology fitted onto the Scan, R3DS Wrap's way, through
    /// the landmarks wired in (`core::wrap`).
    Wrap {
        #[serde(default)]
        settings: crate::core::wrap::WrapSettings,
    },
    /// Pairs of points, a point of the Base and its place on the Scan: found
    /// by shape, set or corrected in the Viewer, the two drawn side by side
    /// (`core::wrap`).
    WrapLandmarks {
        #[serde(default)]
        settings: crate::core::wrap::LandmarkSettings,
    },
    /// The Scan moved, turned and scaled onto the Base by the landmarks.
    AlignScan {
        #[serde(default)]
        settings: crate::core::wrap::AlignSettings,
    },
    /// The geometry skinned at the playhead, smoothed, its detail kept.
    DeltaMush {
        settings: crate::core::rig::mush::MushSettings,
    },
    /// Smooth weights fitted to the hard skin mushed over a range of motion.
    BakeWeights {
        settings: crate::core::rig::mush::MushSettings,
        samples: u32,
    },
    /// Each primitive bound whole to one joint: by rows, else the nearest.
    RigidBind {
        #[serde(default)]
        rows: Vec<crate::core::rig::rigid::RigidRow>,
    },
    /// Bound primitives moved by their joints at the playhead.
    RigidSkin,
    /// Simple shapes for a skeleton, each bound to its joint.
    RigProxy,
    TimeWarp {
        speed: f32,
        reverse: bool,
    },
    /// Remove joints whose name contains one of the comma-separated words.
    PruneJoints {
        words: String,
    },
    /// Put the lowest point of the clip at `height` (metres).
    FloorClip {
        height: f32,
    },

    // Ragdoll
    /// Every mesh of an FBX file, as packed primitives: a set to collide with.
    LoadFbxMesh {
        path: String,
    },
    /// Graphs saved before Body Collide showed its own bodies. Read, then
    /// folded into the Body Collide node before it (`graph_io`).
    Calamari {
        hulls: bool,
        detail: u32,
    },
    /// Body Collide: keeps the character out of a collider mesh and out of
    /// itself. Solving is started from the properties panel. Saved under its
    /// first name, so older graphs open. `view` is what the viewport draws of
    /// the character, not what the node puts out.
    Ragdoll {
        settings: crate::ragdoll::Settings,
        #[serde(default)]
        view: BodyView,
        /// The human pass on the result: not part of the solve.
        #[serde(default)]
        limits: crate::core::human_ik::Limits,
    },

    // UV
    /// Make texture coordinates. `angle` (degrees) limits how far a chart's
    /// normals may spread; `margin` is the gap between charts.
    UvUnwrap {
        method: crate::core::uv::UvMethod,
        angle: f32,
        margin: f32,
        axis: usize,
        /// UDIM tiles to spread the elements over. One: everything in the unit
        /// square.
        #[serde(default = "one_tile")]
        tiles: u32,
    },
    /// Move, turn and scale the whole UV layout.
    UvTransform {
        offset: [f32; 2],
        rotate: f32,
        scale: [f32; 2],
    },
    /// Move, turn and scale single UV islands.
    UvEdit {
        edits: Vec<crate::core::uv::IslandEdit>,
    },

    // Modelling
    /// Polygon modelling in one node: an ordered list of operations, each with
    /// its own selection, like the history of an Edit Poly modifier.
    EditPoly {
        ops: Vec<crate::core::poly::PolyOp>,
        /// Selection being built for the next operation.
        pending: crate::core::poly::PolySelection,
        /// Operation whose selection is being edited in the viewport, which
        /// then shows the mesh as it enters that operation. None: `pending`.
        edit: Option<usize>,
        /// Collapse every earlier operation when a new one is added.
        #[serde(default)]
        auto_collapse: bool,
    },
}

/// What the viewport draws of a character that Body Collide works on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum BodyView {
    /// Its skin, as the clip carries it.
    #[default]
    Skin,
    /// The skin cut into one rigid piece per body.
    Pieces,
    /// The convex hull of each body, as the solver collides it.
    Hulls,
}

/// What one output of the Split node keeps.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum SplitPick {
    /// Nth character found in the clip. Survives name changes between files.
    Character(u32),
    /// Joint with this exact name.
    Joint(String),
}

pub const DEFAULT_WRITE_PATH: &str = "{dir}/split/{file}_{char}.fbx";

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RetimeMode {
    /// Keep duration, interpolate new samples.
    Resample,
    /// Keep samples, relabel the rate (changes speed).
    Reinterpret,
}

/// How Merge Animation lines its inputs up in time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AnimAlign {
    /// Each where it is: frame for frame.
    #[default]
    FrameToFrame,
    /// Every input starts where input A starts.
    First,
    /// Every input ends where input A ends.
    Last,
    /// Every input's middle on input A's middle.
    Middle,
    /// Every input stretched over the longest one's range.
    Stretch,
    /// Every input squeezed into the shortest one's range.
    Shrink,
}

impl AnimAlign {
    pub const ALL: [AnimAlign; 6] = [
        AnimAlign::FrameToFrame,
        AnimAlign::First,
        AnimAlign::Last,
        AnimAlign::Middle,
        AnimAlign::Stretch,
        AnimAlign::Shrink,
    ];
    pub fn label(self) -> &'static str {
        match self {
            AnimAlign::FrameToFrame => "Frame to frame",
            AnimAlign::First => "First frame",
            AnimAlign::Last => "Last frame",
            AnimAlign::Middle => "Middle",
            AnimAlign::Stretch => "Stretch to the longest",
            AnimAlign::Shrink => "Shrink to the shortest",
        }
    }
}

/// What a RenderNode does with what comes into it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum RenderMode {
    /// Imago's renderer (the Render Settings' own: Rray, or Arnold), the
    /// images to the Render Settings' products.
    #[default]
    ImagoRender,
    /// The scene description (a .usda layer) written, for another command.
    SceneDescription,
    /// Nothing yet.
    Custom,
}

/// A RenderNode's scene description, by default.
fn description_path() -> String {
    "$GDIR/$OPNAME.usda".into()
}

/// The frames Write USD writes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum WriteFrames {
    /// Every frame of the scene's range.
    #[default]
    Scene,
    /// The frame shown: single values.
    Current,
    /// Its own first and last frames and step.
    Custom,
}

fn true_bool() -> bool {
    true
}

fn one_i64() -> i64 {
    1
}
fn hundred_twenty() -> i64 {
    120
}
fn one_f32() -> f32 {
    1.0
}

/// How a Merge joins its inputs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MergeMode {
    /// By what comes into the first input: primitives are merged as primitives,
    /// a plain mesh or a clip is flattened.
    #[default]
    Auto,
    /// Primitives side by side, each keeping its path. On the same path the
    /// second input is the stronger one.
    Primitives,
    /// Everything as one plain mesh, as Unpack would make it.
    Flatten,
}

/// A Primitive Location as typed, made a valid USD path: segments split on `/`
/// (empty ones dropped), each a USD identifier (letters, digits and `_`, not
/// starting with a digit; anything else becomes `_`). Nothing usable gives
/// `fallback`, its variables put in the same way.
pub fn prim_location(text: &str, fallback: &str) -> String {
    // `/root/$OPNAME`, `/shots/$GNAME`: its variables put in.
    let text = if crate::core::vars::has_vars(text) {
        crate::core::vars::expand(text, &[])
    } else {
        text.to_string()
    };
    let segments: Vec<String> = text
        .split('/')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|seg| {
            let mut id: String = seg
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
                .collect();
            if id.starts_with(|c: char| c.is_ascii_digit()) {
                id.insert(0, '_');
            }
            id
        })
        .collect();
    if segments.is_empty() {
        if crate::core::vars::has_vars(fallback) {
            prim_location(fallback, "/")
        } else {
            fallback.to_string()
        }
    } else {
        format!("/{}", segments.join("/"))
    }
}

pub fn cube_location() -> String {
    "/cube".into()
}
pub fn material_library() -> String {
    "/materials".into()
}
pub fn reference_location() -> String {
    "/root".into()
}
fn gather_group_by() -> String {
    "asset".into()
}
fn gather_location() -> String {
    "/shot/{type}/{asset}".into()
}
fn gather_mode() -> crate::usd_scene::LoadMode {
    crate::usd_scene::LoadMode::Reference
}
fn one_input() -> u32 {
    1
}
fn two_inputs() -> u32 {
    2
}
pub fn sphere_location() -> String {
    "/sphere".into()
}
pub fn grid_location() -> String {
    "/grid".into()
}
pub fn camera_location() -> String {
    "/camera".into()
}

impl NodeType {
    /// A cube at its default Primitive Location.
    /// A Write USD writing to `path`, over the scene's range.
    /// A RenderNode: Imago's renderer, over the scene's frames.
    pub fn render_node() -> Self {
        NodeType::RenderNode {
            mode: RenderMode::ImagoRender,
            inputs: 2,
            description: description_path(),
            frames: WriteFrames::Scene,
            start: 1,
            end: 120,
            step: 1.0,
        }
    }

    pub fn write_usd(path: impl Into<String>) -> Self {
        NodeType::WriteUsd {
            path: path.into(),
            frames: WriteFrames::Scene,
            start: 1,
            end: 120,
            step: 1.0,
            flatten: false,
        }
    }
    pub fn cube(size: f32) -> Self {
        NodeType::CreateCube {
            size,
            location: cube_location(),
            xform: Default::default(),
        }
    }
    /// A Paint operator: a float channel `density` and an ID channel `biome`
    /// (grass, fern, rock), its file named by a fresh stem.
    pub fn paint() -> NodeType {
        use crate::core::paint::{Channel, PaintData};
        // Unique enough: the time it was made, in nanoseconds.
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        let stem = format!("paint_{:08x}", (now ^ (now >> 32)) as u32);
        NodeType::PaintAttribute {
            channels: vec![Channel::float("density")],
            active: 0,
            data: PaintData::new(&stem),
            resolution: Default::default(),
        }
    }

    /// Whether it makes a prim and holds that prim's own transform as
    /// parameters: what the Selection bar writes into.
    pub fn holds_xform(&self) -> bool {
        self.xform().is_some()
    }

    /// The prim's own transform it holds, and whether a scale changes the
    /// prim (not a camera's, a dome's or a distant light's).
    pub fn xform(&self) -> Option<(&Xform, bool)> {
        match self {
            NodeType::CreateCube { xform, .. }
            | NodeType::CreateSphere { xform, .. }
            | NodeType::CreateGrid { xform, .. } => Some((xform, true)),
            NodeType::Camera { xform, .. } => Some((xform, false)),
            NodeType::Light { xform, light, .. } => Some((xform, crate::core::light::scales(light.kind))),
            _ => None,
        }
    }

    /// `xform`, to change.
    pub fn xform_mut(&mut self) -> Option<(&mut Xform, bool)> {
        match self {
            NodeType::CreateCube { xform, .. }
            | NodeType::CreateSphere { xform, .. }
            | NodeType::CreateGrid { xform, .. } => Some((xform, true)),
            NodeType::Camera { xform, .. } => Some((xform, false)),
            NodeType::Light { xform, light, .. } => {
                let scales = crate::core::light::scales(light.kind);
                Some((xform, scales))
            }
            _ => None,
        }
    }
    /// A sphere at its default Primitive Location.
    pub fn sphere(radius: f32, segments: u32) -> Self {
        NodeType::CreateSphere {
            radius,
            segments,
            location: sphere_location(),
            xform: Default::default(),
        }
    }
    /// A grid at its default Primitive Location.
    pub fn grid(rows: u32, cols: u32, size: f32) -> Self {
        NodeType::CreateGrid {
            rows,
            cols,
            size,
            location: grid_location(),
            xform: Default::default(),
        }
    }
    /// A Merge that goes by its first input. A camera at its default Primitive
    /// Location, at the origin looking down -Z.
    pub fn camera() -> Self {
        NodeType::Camera {
            location: camera_location(),
            // At the origin, unturned: placed by hand, or from the view
            xform: crate::types::Xform::at([0.0; 3], [0.0; 3]),
            camera: Default::default(),
        }
    }

    /// A light of this kind at its default Primitive Location, 2 m up and 4 m
    /// back, turned 30° down, facing the origin (a dome sits at the origin).
    pub fn light(mut light: crate::core::light::Light) -> Self {
        light.operator_defaults();
        let dome = light.kind == crate::core::light::LightType::Dome;
        NodeType::Light {
            location: crate::core::light::DEFAULT_LOCATION.into(),
            xform: crate::types::Xform::at(
                if dome { [0.0; 3] } else { [0.0, 2.0, 4.0] },
                if dome { [0.0; 3] } else { [-30.0, 0.0, 0.0] },
            ),
            light,
        }
    }

    /// Gather Assets on a source, nothing gathered yet.
    pub fn gather_assets(source: crate::core::gather::Source) -> Self {
        NodeType::GatherAssets {
            source,
            group_by: gather_group_by(),
            location: gather_location(),
            mode: gather_mode(),
            overrides: vec![],
            added: vec![],
            snapshots: vec![],
        }
    }

    /// Load USD on a file, sublayered.
    pub fn load_usd(path: String) -> Self {
        NodeType::LoadUsd {
            path,
            mode: Default::default(),
            location: reference_location(),
            prim: String::new(),
            convert: false,
            mask: vec![],
            payloads: Default::default(),
        }
    }

    pub fn merge() -> Self {
        NodeType::Merge {
            mode: MergeMode::Auto,
            inputs: 2,
        }
    }

    /// A MaterialX operator with a new graph: an open_pbr_surface into a
    /// surfacematerial.
    pub fn materialx() -> Self {
        NodeType::MaterialX {
            graph: crate::materialx::new_graph(),
        }
    }

    /// A Variant, in `mode`, with nothing chosen or made yet.
    pub fn variant(mode: crate::core::variant::VariantMode) -> Self {
        NodeType::Variant {
            mode,
            choices: vec![],
            location: String::new(),
            set: String::new(),
            names: vec![],
            selected: String::new(),
        }
    }

    /// Nodes that create animation data with no input.
    /// Whether it gives an image (Load Image, the image operators): what the
    /// Image Viewer shows when it is viewed.
    /// An image operator with a Mask input (on its right side): its change
    /// only where the mask's alpha is.
    pub fn takes_mask(&self) -> bool {
        matches!(
            self,
            NodeType::ColourCorrect { .. } | NodeType::Blur { .. } | NodeType::Invert { .. } | NodeType::Defocus { .. }
        )
    }

    pub fn gives_image(&self) -> bool {
        matches!(
            self,
            NodeType::LoadImage { .. }
                | NodeType::ImageMerge { .. }
                | NodeType::ColourCorrect { .. }
                | NodeType::Shuffle { .. }
                | NodeType::DeleteChannels { .. }
                | NodeType::Constant { .. }
                | NodeType::Crop { .. }
                | NodeType::Reformat { .. }
                | NodeType::Transform2D { .. }
                | NodeType::Blur { .. }
                | NodeType::Invert { .. }
                | NodeType::Defocus { .. }
                | NodeType::Premultiply { .. }
                | NodeType::WriteImage { .. }
        )
    }

    pub fn is_anim_generator(&self) -> bool {
        matches!(
            self,
            NodeType::LoadFbx { .. } | NodeType::LoadFbxDir { .. } | NodeType::TestClip { .. }
        )
    }

    /// Nodes a clip goes through: the clip nodes, and Transform.
    pub fn passes_clips(&self) -> bool {
        self.is_anim()
            || matches!(
                self,
                NodeType::Transform { .. }
                    | NodeType::Placeholder { .. }
                    | NodeType::PassThrough
                    | NodeType::LocalAnimation { .. }
                    | NodeType::MergeAnimation { .. }
            )
    }

    /// Nodes whose output is a clip.
    pub fn is_anim(&self) -> bool {
        self.is_anim_generator()
            || matches!(
                self,
                NodeType::RenameJoints { .. }
                    | NodeType::TrimClip { .. }
                    | NodeType::Retime { .. }
                    | NodeType::SetTimecode { .. }
                    | NodeType::SplitSkeleton { .. }
                    | NodeType::AutoTPose { .. }
                    | NodeType::FixPose { .. }
                    | NodeType::ProxySkin { .. }
                    | NodeType::WriteFbx { .. }
                    | NodeType::MirrorClip
                    | NodeType::SmoothClip { .. }
                    | NodeType::InPlace { .. }
                    | NodeType::TransformClip { .. }
                    | NodeType::BlendClips { .. }
                    | NodeType::LoopClip { .. }
                    | NodeType::Retarget
                    | NodeType::Characterize { .. }
                    | NodeType::Reach { .. }
                    | NodeType::HumanLimits { .. }
                    | NodeType::Skin
                    | NodeType::RigGuide { .. }
                    | NodeType::BuildSkeleton { .. }
                    | NodeType::RangeOfMotion { .. }
                    | NodeType::TimeWarp { .. }
                    | NodeType::PruneJoints { .. }
                    | NodeType::FloorClip { .. }
                    | NodeType::Calamari { .. }
                    | NodeType::Ragdoll { .. }
            )
    }
}

/// A node's icon (`crate::icons`, Phosphor Light), on its title and in the
/// add menu.
pub fn node_type_icon(t: &NodeType) -> &'static str {
    match t {
        NodeType::CreateCube { .. } => crate::icons::CUBE,
        NodeType::CreateSphere { .. } => crate::icons::SPHERE,
        NodeType::CreateGrid { .. } => crate::icons::GRID_FOUR,
        NodeType::Camera { .. } => crate::icons::VIDEO_CAMERA,
        NodeType::Light { .. } => crate::icons::LIGHTBULB,
        NodeType::LoadUsd { .. } => crate::icons::STACK,
        NodeType::GatherAssets { .. } => crate::icons::FOLDERS,
        NodeType::LoadImage { .. } => crate::icons::IMAGE,
        NodeType::LoadVdb { .. } => crate::icons::CLOUD,
        NodeType::ImageMerge { .. } => crate::icons::INTERSECT_SQUARE,
        NodeType::ColourCorrect { .. } => crate::icons::FADERS,
        NodeType::Shuffle { .. } => crate::icons::SHUFFLE,
        NodeType::DeleteChannels { .. } => crate::icons::ERASER,
        NodeType::Constant { .. } => crate::icons::SQUARE,
        NodeType::Crop { .. } => crate::icons::CROP,
        NodeType::Reformat { .. } => crate::icons::RESIZE,
        NodeType::Transform2D { .. } => crate::icons::ARROWS_OUT_SIMPLE,
        NodeType::Blur { .. } => crate::icons::DROP_HALF,
        NodeType::Premultiply { .. } => crate::icons::CIRCLE_HALF,
        NodeType::Invert { .. } => crate::icons::CIRCLE_HALF,
        NodeType::Defocus { .. } => crate::icons::CIRCLE_DASHED,
        NodeType::WriteImage { .. } => crate::icons::FLOPPY_DISK,
        NodeType::WriteUsd { .. } => crate::icons::EXPORT,
        NodeType::PickPrims { .. } => crate::icons::CURSOR_CLICK,
        NodeType::PrunePrims { .. } => crate::icons::PROHIBIT,
        NodeType::SetAttribute { .. } => crate::icons::TAG,
        NodeType::EditPrimitive { .. } => crate::icons::PENCIL_SIMPLE,
        NodeType::InteractiveEditSession { .. } => crate::icons::ARROWS_OUT_CARDINAL,
        NodeType::Reparent { .. } => crate::icons::TREE_STRUCTURE,
        NodeType::Rename { .. } => crate::icons::TEXT_AA,
        NodeType::Duplicate { .. } => crate::icons::COPY,
        NodeType::DeleteAttribute { .. } => crate::icons::BACKSPACE,
        NodeType::RenameAttribute { .. } => crate::icons::TEXTBOX,
        NodeType::Normals { .. } => crate::icons::ARROW_FAT_LINE_UP,
        NodeType::Tangents { .. } => crate::icons::ARROWS_HORIZONTAL,
        NodeType::Collection { .. } => crate::icons::SELECTION_ALL,
        NodeType::LightLinker { .. } => crate::icons::FLASHLIGHT,
        NodeType::PaintAttribute { .. } => crate::icons::PAINT_BRUSH,
        NodeType::GenerateCurves { .. } => crate::icons::GRAINS,
        NodeType::GenerateSpines { .. } => crate::icons::GIT_FORK,
        NodeType::GroomBrushes { .. } => crate::icons::HAND_GRABBING,
        NodeType::GroomStack { .. } => crate::icons::STACK,
        NodeType::Scraggle { .. } => crate::icons::WAVE_SINE,
        NodeType::Frizz { .. } => crate::icons::LIGHTNING,
        NodeType::Lift { .. } => crate::icons::ARROW_UP,
        NodeType::Collide { .. } => crate::icons::SPHERE,
        NodeType::Bend { .. } => crate::icons::ARROW_BEND_DOWN_RIGHT,
        NodeType::Length { .. } => crate::icons::ARROWS_OUT_LINE_HORIZONTAL,
        NodeType::Clump { .. } => crate::icons::CIRCLES_THREE,
        NodeType::DrawCurves { .. } => crate::icons::PENCIL_SIMPLE,
        NodeType::GroomMask { .. } => crate::icons::CIRCLE_HALF,
        NodeType::Variant { .. } => crate::icons::GIT_FORK,
        NodeType::Material { .. } => crate::icons::PALETTE,
        NodeType::MaterialX { .. } => crate::icons::SWATCHES,
        NodeType::MaterialBinding { .. } => crate::icons::PAINT_BUCKET,
        NodeType::RenderCommons { .. } => crate::icons::FILM_SLATE,
        NodeType::RenderSettings { .. } => crate::icons::SLIDERS_HORIZONTAL,
        NodeType::RenderVariables { .. } => crate::icons::ROWS,
        NodeType::GeometryRenderSettings { .. } => crate::icons::SLIDERS,
        NodeType::RenderCommand { .. } => crate::icons::TERMINAL_WINDOW,
        NodeType::RenderNode { .. } => crate::icons::FILM_STRIP,
        NodeType::SetVariable { .. } => crate::icons::BRACKETS_CURLY,
        NodeType::Compound { .. } => crate::icons::DIAMOND,
        NodeType::CompoundInput { .. } => crate::icons::SIGN_IN,
        NodeType::CompoundOutput { .. } => crate::icons::SIGN_OUT,
        NodeType::UnpackPrims => crate::icons::PACKAGE,
        NodeType::Transform { .. } => crate::icons::ARROWS_OUT_CARDINAL,
        NodeType::Merge { .. } => crate::icons::ARROWS_MERGE,
        NodeType::LocalAnimation { .. } => crate::icons::PATH,
        NodeType::MergeAnimation { .. } => crate::icons::GIT_MERGE,
        NodeType::Ice { snippet: true, .. } => crate::icons::CODE,
        NodeType::Ice { groom: true, .. } => crate::icons::STACK,
        NodeType::Ice { .. } => crate::icons::GRAPH,
        NodeType::Placeholder { .. } => crate::icons::PLACEHOLDER,
        NodeType::PassThrough => crate::icons::ARROW_DOWN,
        NodeType::LayerBreak => crate::icons::STACK_MINUS,
        NodeType::LoadFbx { .. } => crate::icons::FILM_STRIP,
        NodeType::TestClip { .. } => crate::icons::PERSON_SIMPLE_WALK,
        NodeType::RenameJoints { .. } => crate::icons::TEXT_AA,
        NodeType::TrimClip { .. } => crate::icons::SCISSORS,
        NodeType::Retime { .. } => crate::icons::TIMER,
        NodeType::SetTimecode { .. } => crate::icons::CLOCK,
        NodeType::LoadFbxDir { .. } => crate::icons::FOLDERS,
        NodeType::SplitSkeleton { .. } => crate::icons::ARROWS_SPLIT,
        NodeType::AutoTPose { .. } => crate::icons::PERSON_ARMS_SPREAD,
        NodeType::FixPose { .. } => crate::icons::WRENCH,
        NodeType::ProxySkin { .. } => crate::icons::POLYGON,
        NodeType::WriteFbx { .. } => crate::icons::FLOPPY_DISK_BACK,
        NodeType::EditPoly { .. } => crate::icons::COMPASS_TOOL,
        NodeType::MirrorClip => crate::icons::FLIP_HORIZONTAL,
        NodeType::SmoothClip { .. } => crate::icons::WAVE_SINE,
        NodeType::InPlace { .. } => crate::icons::MAP_PIN,
        NodeType::TransformClip { .. } => crate::icons::ARROWS_CLOCKWISE,
        NodeType::BlendClips { .. } => crate::icons::INTERSECT,
        NodeType::LoopClip { .. } => crate::icons::REPEAT,
        NodeType::Retarget => crate::icons::USER_SWITCH,
        NodeType::Characterize { .. } => crate::icons::USER_FOCUS,
        NodeType::Reach { .. } => crate::icons::TARGET,
        NodeType::HumanLimits { .. } => crate::icons::GAUGE,
        NodeType::Capture { .. } => crate::icons::LINK,
        NodeType::Skin => crate::icons::T_SHIRT,
        NodeType::RigGuide { .. } => crate::icons::CROSSHAIR_SIMPLE,
        NodeType::BuildSkeleton { .. } => crate::icons::BONE,
        NodeType::HardBind => crate::icons::LOCK_SIMPLE,
        NodeType::Envelope { .. } => crate::icons::CIRCLE_DASHED,
        NodeType::RangeOfMotion { .. } => crate::icons::PERSON_SIMPLE_TAI_CHI,
        NodeType::DeltaMush { .. } => crate::icons::DROP,
        NodeType::Wrap { .. } => crate::icons::TARGET,
        NodeType::WrapLandmarks { .. } => crate::icons::MAP_PIN,
        NodeType::AlignScan { .. } => crate::icons::ARROWS_OUT,
        NodeType::BakeWeights { .. } => crate::icons::FIRE,
        NodeType::RigidBind { .. } => crate::icons::NUT,
        NodeType::RigidSkin => crate::icons::CAR_SIMPLE,
        NodeType::RigProxy => crate::icons::CUBE_TRANSPARENT,
        NodeType::TimeWarp { .. } => crate::icons::FAST_FORWARD,
        NodeType::PruneJoints { .. } => crate::icons::GIT_BRANCH,
        NodeType::FloorClip { .. } => crate::icons::ARROW_LINE_DOWN,
        NodeType::LoadFbxMesh { .. } => crate::icons::FILE_ARROW_DOWN,
        NodeType::Calamari { .. } => crate::icons::KNIFE,
        NodeType::Ragdoll { .. } => crate::icons::LIGHTNING,
        NodeType::UvUnwrap { .. } => crate::icons::MAP_TRIFOLD,
        NodeType::UvTransform { .. } => crate::icons::ARROWS_OUT,
        NodeType::UvEdit { .. } => crate::icons::HAND_GRABBING,
    }
}

pub fn node_type_label(t: &NodeType) -> &'static str {
    match t {
        NodeType::CreateCube { .. } => "Cube",
        NodeType::CreateSphere { .. } => "Sphere",
        NodeType::CreateGrid { .. } => "Grid",
        NodeType::Camera { .. } => "Camera",
        NodeType::Light { light, .. } => light.label(),
        NodeType::LoadUsd { .. } => "Load USD",
        NodeType::GatherAssets { .. } => "Gather Assets",
        NodeType::LoadImage { .. } => "Load Image",
        NodeType::LoadVdb { .. } => "Load VDB",
        NodeType::ImageMerge { .. } => "Image Merge",
        NodeType::ColourCorrect { .. } => "Colour Correct",
        NodeType::Shuffle { .. } => "Shuffle",
        NodeType::DeleteChannels { .. } => "Delete Channels",
        NodeType::Constant { .. } => "Constant",
        NodeType::Crop { .. } => "Crop",
        NodeType::Reformat { .. } => "Reformat",
        NodeType::Transform2D { .. } => "Transform 2D",
        NodeType::Blur { .. } => "Blur",
        NodeType::Invert { .. } => "Invert",
        NodeType::Defocus { .. } => "Defocus",
        NodeType::Premultiply { undo: false } => "Premultiply",
        NodeType::Premultiply { undo: true } => "Unpremultiply",
        NodeType::WriteImage { .. } => "Write Image",
        NodeType::WriteUsd { .. } => "Write USD",
        NodeType::PickPrims { .. } => "Pick Primitives",
        NodeType::PrunePrims { .. } => "Prune Primitives",
        NodeType::SetAttribute { .. } => "Set Attribute",
        NodeType::EditPrimitive { .. } => "Edit Primitive",
        NodeType::InteractiveEditSession { .. } => "Interactive Edit Session",
        NodeType::Reparent { .. } => "Reparent",
        NodeType::Rename { .. } => "Rename",
        NodeType::Duplicate { .. } => "Duplicate",
        NodeType::DeleteAttribute { .. } => "Delete Attribute",
        NodeType::RenameAttribute { .. } => "Rename Attribute",
        NodeType::Normals { .. } => "Normals",
        NodeType::Tangents { .. } => "Tangents",
        NodeType::Collection { .. } => "Collection",
        NodeType::LightLinker { .. } => "Light Linker",
        NodeType::PaintAttribute { .. } => "Paint Attribute",
        NodeType::GenerateCurves { .. } => "Generate Curves",
        NodeType::GenerateSpines { .. } => "Generate Spines",
        NodeType::GroomBrushes { .. } => "Groom Brushes",
        NodeType::GroomStack { .. } => "Interactive Groom (Layers)",
        NodeType::Scraggle { .. } => "Scraggle",
        NodeType::Frizz { .. } => "Frizz",
        NodeType::Lift { .. } => "Lift",
        NodeType::Collide { .. } => "Collide",
        NodeType::Bend { .. } => "Bend",
        NodeType::Length { .. } => "Length",
        NodeType::Clump { .. } => "Clump",
        NodeType::DrawCurves { .. } => "Draw Curves",
        NodeType::GroomMask { .. } => "Groom Mask",
        NodeType::Variant { .. } => "Variant",
        NodeType::Material { .. } => "Material",
        NodeType::MaterialX { .. } => "MaterialX",
        NodeType::MaterialBinding { .. } => "Material Binding",
        NodeType::RenderCommons { .. } => "Render Commons",
        NodeType::RenderSettings { .. } => "Render Settings",
        NodeType::RenderVariables { .. } => "Render Variables",
        NodeType::GeometryRenderSettings { .. } => "Geometry Render Settings",
        NodeType::RenderCommand { .. } => "Render Command",
        NodeType::RenderNode { .. } => "RenderNode",
        NodeType::SetVariable { .. } => "Set Variable",
        NodeType::Compound { .. } => "Compound",
        NodeType::CompoundInput { .. } => "Compound Input",
        NodeType::CompoundOutput { .. } => "Compound Output",
        NodeType::UnpackPrims => "Unpack",
        NodeType::Transform { .. } => "Transform",
        NodeType::Merge { .. } => "Merge",
        NodeType::LocalAnimation { .. } => "Local Animation",
        NodeType::MergeAnimation { .. } => "Merge Animation",
        NodeType::Ice { snippet: true, .. } => "ISnippet",
        NodeType::Ice { groom: true, .. } => "Interactive Groom",
        NodeType::Ice { .. } => "ICreationEngine",
        NodeType::Placeholder { .. } => "Placeholder",
        NodeType::PassThrough => "Pass Through",
        NodeType::LayerBreak => "Layer Break",
        NodeType::LoadFbx { .. } => "Load FBX",
        NodeType::TestClip { .. } => "Test Clip",
        NodeType::RenameJoints { .. } => "Rename Joints",
        NodeType::TrimClip { .. } => "Trim",
        NodeType::Retime { .. } => "Retime",
        NodeType::SetTimecode { .. } => "Set Timecode",
        NodeType::LoadFbxDir { .. } => "Load FBX Folder",
        NodeType::SplitSkeleton { .. } => "Split Characters",
        NodeType::AutoTPose { .. } => "Auto T-Pose",
        NodeType::FixPose { .. } => "Fix Pose",
        NodeType::ProxySkin { .. } => "Proxy Skin",
        NodeType::WriteFbx { .. } => "Write FBX",
        NodeType::EditPoly { .. } => "Edit Poly",
        NodeType::MirrorClip => "Mirror",
        NodeType::SmoothClip { .. } => "Smooth",
        NodeType::InPlace { .. } => "In Place",
        NodeType::TransformClip { .. } => "Transform Clip",
        NodeType::BlendClips { .. } => "Blend",
        NodeType::LoopClip { .. } => "Loop",
        NodeType::Retarget => "Retarget",
        NodeType::Characterize { .. } => "Characterize",
        NodeType::Reach { .. } => "Reach",
        NodeType::HumanLimits { .. } => "Human Limits",
        NodeType::Capture { .. } => "Capture",
        NodeType::Skin => "Skin",
        NodeType::RigGuide { component, .. } => match component {
            crate::core::rig::Component::Spine => "Spine Guide",
            crate::core::rig::Component::Neck => "Neck Guide",
            crate::core::rig::Component::Arm => "Arm Guide",
            crate::core::rig::Component::Hand => "Hand Guide",
            crate::core::rig::Component::Leg => "Leg Guide",
            crate::core::rig::Component::AnimalLeg => "Animal Leg Guide",
            crate::core::rig::Component::Chain => "Chain Guide",
            crate::core::rig::Component::Body => "Body Guide",
            crate::core::rig::Component::Hinge => "Hinge Guide",
            crate::core::rig::Component::Rotor => "Rotor Guide",
            crate::core::rig::Component::Piston => "Piston Guide",
            crate::core::rig::Component::Wheel => "Wheel Guide",
            crate::core::rig::Component::Gear => "Gear Guide",
            crate::core::rig::Component::Tread => "Tread Guide",
        },
        NodeType::BuildSkeleton { .. } => "Build Skeleton",
        NodeType::HardBind => "Hard Bind",
        NodeType::Envelope { .. } => "Envelope",
        NodeType::RangeOfMotion { .. } => "Range of Motion",
        NodeType::DeltaMush { .. } => "Delta Mush",
        NodeType::Wrap { .. } => "Wrap",
        NodeType::WrapLandmarks { .. } => "Wrap Landmarks",
        NodeType::AlignScan { .. } => "Align Scan",
        NodeType::BakeWeights { .. } => "Bake Weights",
        NodeType::RigidBind { .. } => "Rigid Bind",
        NodeType::RigidSkin => "Rigid Skin",
        NodeType::RigProxy => "Rig Proxy",
        NodeType::TimeWarp { .. } => "Time Warp",
        NodeType::PruneJoints { .. } => "Prune Joints",
        NodeType::FloorClip { .. } => "Floor",
        NodeType::LoadFbxMesh { .. } => "Load FBX Mesh",
        NodeType::Calamari { .. } => "Calamari",
        NodeType::Ragdoll { .. } => "Body Collide",
        NodeType::UvUnwrap { .. } => "UV Unwrap",
        NodeType::UvTransform { .. } => "UV Transform",
        NodeType::UvEdit { .. } => "UV Edit",
    }
}

// ICE GRAPH NODE TYPES

/// The kinds of node in an ICE graph. Each is run by the ICE engine
/// (`xms_ice::Op`); the editor adds names, positions and values.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum IceGraphNodeType {
    /// The graph's end: Execute ports, run in order, over every element of
    /// `context`.
    Root {
        context: crate::core::geo::Context,
    },
    /// An attribute of the geometry (`P` is the points), read in the graph's
    /// own context, or from `context` across (see `xms_ice::Op::GetData`), the
    /// values an element touches made one by `resample`. With its Polygon
    /// (and Param UV) wired, read at that place instead (`xms_ice::Op::GetDataAt`),
    /// from `context` when one is set. Graphs saved with a Get Data at Samples
    /// node read it as this.
    #[serde(alias = "GetDataAt")]
    GetData {
        name: String,
        #[serde(default)]
        context: Option<crate::core::geo::Context>,
        #[serde(default, alias = "reduce")]
        resample: xms_ice::Resample,
    },
    /// Set an attribute; its Execute goes into the root. Written in the graph's
    /// own context, or into `context` (see `xms_ice::Op::SetData`), the values
    /// each element there touches made one by `resample`.
    SetData {
        name: String,
        #[serde(default)]
        context: Option<crate::core::geo::Context>,
        #[serde(default, alias = "reduce")]
        resample: xms_ice::Resample,
    },
    Constant {
        value: xms_ice::Value,
    },
    Math {
        op: xms_ice::Math,
    },
    /// Random values between a min and a max: one per element, or an array of a
    /// count (see `xms_ice::Op::Random`).
    Random {
        seed: u32,
    },
    /// An array's size, an element, its sum or average.
    Array {
        op: xms_ice::ArrayOp,
    },
    /// A value along a ramp: In (0 to 1 along it) through its keys, a float
    /// or a colour (see `xms_ice::ramp`, `xms_ice::Op::Ramp`).
    Ramp {
        ramp: xms_ice::ramp::RampOp,
    },
    /// A vector from its parts (see `xms_ice::Compose`).
    Compose {
        op: xms_ice::Compose,
    },
    /// A vector taken apart, an output per part (see `xms_ice::Decompose`).
    Decompose {
        op: xms_ice::Decompose,
    },
    /// Places on the surface, spread by area: their positions, the normals
    /// there, and their Polygons and Param UVs (see `xms_ice::Op::Scatter`).
    Scatter {
        seed: u32,
        #[serde(default)]
        weight: String,
    },
    /// Get Array Data: an attribute read as a list per element, every value it
    /// touches in `context` kept (see `xms_ice::Op::GetArrayData`). With its
    /// Samples input wired, at each sample the values of the face it is on
    /// (`xms_ice::Op::GetArrayDataAt`). Graphs saved with a Get Array Data at
    /// Samples node read it as this one.
    #[serde(alias = "GetArrayDataAt")]
    GetArrayData {
        name: String,
        #[serde(default)]
        context: Option<crate::core::geo::Context>,
    },
    /// Closest Point on Surface: the nearest places on reference meshes and
    /// curves (Geometry, Get Reference's paths) to each Origin, within a Radius, and
    /// how far each is (see `xms_ice::Op::ClosestPoint`).
    ClosestPoint,
    /// Get Bounds: the box around the prims of a reference input (Geometry,
    /// Get Reference's paths), in the graph's space: its Min and Max corners
    /// (see `xms_ice::Op::GetBounds`).
    GetBounds,
    /// Near Points: the points nearest each Origin, of reference prims
    /// (Geometry) or the graph's own, up to a Count within a Radius, as a list
    /// per element of their numbers and distances (see
    /// `xms_ice::Op::NearPoints`). Saved as `ClosestPoints` before its
    /// name changed.
    #[serde(alias = "ClosestPoints")]
    NearPoints,
    /// Random rotations up along normals, one per element or an array (see
    /// `xms_ice::Op::RandomOrientation`).
    RandomOrientation {
        seed: u32,
    },
    /// Arrays one after the other (see `xms_ice::Op::Concat`); it keeps one
    /// input free.
    Concat,
    /// Prims on the operator's reference input `input` (from 1): every one, or
    /// those its rows name, in their order. A row is a path, or a pattern as in
    /// Primitive Locations (`*`, `?`, `**`), naming the prim itself, a group as
    /// much as a mesh (see `xms_ice::Op::GetReference`).
    GetReference {
        input: u32,
        #[serde(default)]
        paths: Vec<String>,
    },
    /// An instance of an ICE compound (see `ice::compound`): the nodes of its
    /// definition, run in its place. Its inputs are the definition's input
    /// ports (their values used while nothing is wired in), its outputs the
    /// output ports. `inputs` and `outputs`: the port names when last seen,
    /// kept while the definition cannot be found. As the scene graph's
    /// Compound: locked, it follows the library's definition of its name;
    /// `editable`, its own.
    Compound {
        definition: String,
        #[serde(default)]
        version: u32,
        #[serde(default)]
        hash: u64,
        #[serde(default)]
        inputs: Vec<String>,
        #[serde(default)]
        outputs: Vec<String>,
        /// Its promoted parameters' values (node settings inside), by name.
        #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
        values: std::collections::BTreeMap<String, serde_json::Value>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        editable: Option<Box<crate::compounds::Definition>>,
    },
    /// Inside an ICE compound: what comes into its input port `name`, `value`
    /// while nothing is wired to the instance's port.
    CompoundInput {
        name: String,
        value: xms_ice::Value,
    },
    /// Inside an ICE compound: what goes out of its output port `name`.
    CompoundOutput {
        name: String,
    },
    /// A value its ICE operator sets, by name (`NodeType::Ice::params`), else
    /// `default` (see `xms_ice::Op::Parameter`).
    Parameter {
        name: String,
        default: xms_ice::Value,
    },
    /// Make a point instancer, an Execute: prototypes at positions (see
    /// `xms_ice::Op::Instancer`). `path`: the instancer's; relative, beside the
    /// primitive the graph runs on. `draw_mode`: how viewports draw its
    /// prototypes (`model:drawMode` on each, with `model:applyDrawMode` and
    /// kind component); Geometry sets none.
    Instancer {
        #[serde(alias = "name")]
        path: String,
        seed: u32,
        #[serde(default)]
        draw_mode: DrawMode,
    },
    /// Add points to the stage, an Execute: a `Points` prim at the positions
    /// given (see `xms_ice::Op::AddPoints`). `path`: the prim's; relative,
    /// beside the primitive the graph runs on.
    AddPoints {
        path: String,
    },
    /// A groom operator, an Execute of an Object graph on the skin: Generate
    /// Curves grows the groom's curves, the others work on them (see
    /// `core::groom_ice`).
    Groom {
        op: crate::core::groom_ice::GroomOp,
        /// Run (an Interactive Groom layer's eye): off, the groom passes by
        /// it unchanged.
        #[serde(default = "crate::core::groom_ice::yes", skip_serializing_if = "Clone::clone")]
        on: bool,
    },
    /// An ICE snippet: code in ISL, the ICE Scripting Language
    /// (`xms_ice::lang`, `docs/isl.md`), lowered into the engine's own nodes when the
    /// graph compiles. Its ports come from its signature: an input per
    /// parameter, an output per `output` parameter, then an Execute (the
    /// attributes it sets). `run_over`: the context its body runs over; `None`,
    /// the graph's own (or the one its text pins). `references`: which prims
    /// each unwired `geometry` parameter reads on its reference input, as Get
    /// Reference's rows (none kept for one: all of them).
    Snippet {
        text: String,
        #[serde(default)]
        run_over: Option<crate::core::geo::Context>,
        #[serde(default)]
        references: Vec<SnippetReference>,
    },
}

/// Which prims a Snippet's `geometry` parameter reads while nothing is wired
/// to it, as a Get Reference's rows: of those on its reference input (its
/// default in the text, `geometry ground = 1`) the ones `paths` names; no
/// rows, all of them.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SnippetReference {
    pub name: String,
    #[serde(default)]
    pub paths: Vec<String>,
}

impl IceGraphNodeType {
    /// Get Data of an attribute, in the graph's own context.
    pub fn get(name: &str) -> Self {
        IceGraphNodeType::GetData {
            name: name.into(),
            context: None,
            resample: Default::default(),
        }
    }

    /// Set Data of an attribute, in the graph's own context.
    pub fn set(name: &str) -> Self {
        IceGraphNodeType::SetData {
            name: name.into(),
            context: None,
            resample: Default::default(),
        }
    }
}

/// An ICE operator starts with one reference input.
fn one_reference() -> u32 {
    1
}

pub fn subnet_node_label(t: &IceGraphNodeType) -> &'static str {
    use xms_ice::{Math, Value};
    match t {
        IceGraphNodeType::Root { .. } => "Execution Ports",
        IceGraphNodeType::GetData { .. } => "Get Data",
        IceGraphNodeType::SetData { .. } => "Set Data",
        IceGraphNodeType::Constant { value } => match value {
            Value::Bool(_) => "Boolean",
            Value::Int(_) => "Integer",
            Value::Float(_) => "Scalar",
            Value::Vec2(_) => "2D Vector",
            Value::Vec3(_) => "3D Vector",
            Value::Vec4(_) => "4D Vector",
            Value::Quat(_) => "Rotation",
            Value::Mat4(_) => "Matrix",
            Value::Sample(_) => "Surface Sample",
        },
        IceGraphNodeType::Math { op } => match op {
            Math::Add => "Add",
            Math::Subtract => "Subtract",
            Math::Multiply => "Multiply",
            Math::Divide => "Divide",
            Math::Min => "Minimum",
            Math::Max => "Maximum",
            Math::Lerp => "Linear Interpolate",
            Math::Negate => "Negate",
            Math::Abs => "Absolute Value",
            Math::Sin => "Sine",
            Math::Cos => "Cosine",
            Math::Dot => "Dot Product",
            Math::Cross => "Cross Product",
            Math::Length => "Length",
            Math::Normalize => "Normalize",
            Math::Rotate => "Rotate Vector",
            Math::AxisAngle => "Rotation from Axis and Angle",
            Math::Euler => "Rotation from Euler Angles",
            Math::Distance => "Distance",
            Math::Invert => "Invert Matrix",
            Math::Transpose => "Transpose Matrix",
            Math::TransformPoint => "Transform Point",
            Math::TransformVector => "Transform Vector",
            Math::Less => "Less Than",
            Math::LessOrEqual => "Less Than or Equal",
            Math::Greater => "Greater Than",
            Math::GreaterOrEqual => "Greater Than or Equal",
            Math::Equal => "Equal",
            Math::NotEqual => "Not Equal",
            Math::And => "And",
            Math::Or => "Or",
            Math::Not => "Not",
            Math::Select => "If",
            Math::Sqrt => "Square Root",
            Math::Pow => "Power",
            Math::Exp => "Exponential",
            Math::Log => "Logarithm",
            Math::Floor => "Floor",
            Math::Ceil => "Ceiling",
            Math::Round => "Round",
            Math::Sign => "Sign",
            Math::Mod => "Modulo",
            Math::Tan => "Tangent",
            Math::Asin => "Arcsine",
            Math::Acos => "Arccosine",
            Math::Atan2 => "Arctangent of Y over X",
            Math::Perlin => "Perlin Noise",
            Math::Simplex => "Simplex Noise",
            Math::CellNoise => "Cell Noise",
            Math::ToInt => "To Integer",
            Math::ToFloat => "To Float",
            Math::ToVector => "To Vector",
        },
        IceGraphNodeType::Random { .. } => "Random Value",
        IceGraphNodeType::Scatter { .. } => "Scatter on Surface",
        IceGraphNodeType::ClosestPoint => "Closest Point on Surface",
        IceGraphNodeType::GetBounds => "Get Bounds",
        IceGraphNodeType::NearPoints => "Near Points",
        IceGraphNodeType::GetArrayData { .. } => "Get Array Data",
        IceGraphNodeType::RandomOrientation { .. } => "Random Orientation",
        IceGraphNodeType::Concat => "Concatenate Arrays",
        IceGraphNodeType::Snippet { .. } => "Snippet",
        IceGraphNodeType::GetReference { .. } => "Get Reference",
        IceGraphNodeType::Instancer { .. } => "Instancer",
        IceGraphNodeType::AddPoints { .. } => "Add Points",
        IceGraphNodeType::Groom { op, .. } => node_type_label(&op.0),
        IceGraphNodeType::Compose {
            op: xms_ice::Compose::Matrix,
        } => "Compose Matrix",
        IceGraphNodeType::Compose { .. } => "Compose",
        IceGraphNodeType::Ramp {
            ramp: xms_ice::ramp::RampOp::Float(_),
        } => "Ramp",
        IceGraphNodeType::Ramp { .. } => "Colour Ramp",
        IceGraphNodeType::Decompose {
            op: xms_ice::Decompose::Matrix,
        } => "Decompose Matrix",
        IceGraphNodeType::Decompose { .. } => "Decompose",
        IceGraphNodeType::Compound { .. } => "Compound",
        IceGraphNodeType::CompoundInput { .. } => "Compound Input",
        IceGraphNodeType::CompoundOutput { .. } => "Compound Output",
        IceGraphNodeType::Parameter { .. } => "Parameter",
        IceGraphNodeType::Array { op } => match op {
            xms_ice::ArrayOp::Size => "Array Size",
            xms_ice::ArrayOp::Element => "Select in Array",
            xms_ice::ArrayOp::Sum => "Array Sum",
            xms_ice::ArrayOp::Average => "Array Average",
        },
    }
}

/// An ICE node's icon (`crate::icons`).
pub fn subnet_node_icon(t: &IceGraphNodeType) -> &'static str {
    match t {
        IceGraphNodeType::Root { .. } => crate::icons::FLAG_CHECKERED,
        IceGraphNodeType::GetData { .. } => crate::icons::ARROW_SQUARE_IN,
        IceGraphNodeType::SetData { .. } => crate::icons::ARROW_SQUARE_OUT,
        IceGraphNodeType::Constant { .. } => crate::icons::CIRCLE,
        IceGraphNodeType::Math { .. } => crate::icons::MATH_OPERATIONS,
        IceGraphNodeType::Random { .. } => crate::icons::DICE_FIVE,
        IceGraphNodeType::Scatter { .. } => crate::icons::GRAINS,
        IceGraphNodeType::ClosestPoint => crate::icons::CROSSHAIR,
        IceGraphNodeType::GetBounds => crate::icons::CUBE,
        IceGraphNodeType::NearPoints => crate::icons::CIRCLES_THREE,
        IceGraphNodeType::GetArrayData { .. } => crate::icons::BRACKETS_SQUARE,
        IceGraphNodeType::RandomOrientation { .. } => crate::icons::COMPASS,
        IceGraphNodeType::Concat => crate::icons::LIST_PLUS,
        IceGraphNodeType::GetReference { .. } => crate::icons::LINK_SIMPLE,
        IceGraphNodeType::Instancer { .. } => crate::icons::COPY,
        IceGraphNodeType::AddPoints { .. } => crate::icons::DOTS_NINE,
        IceGraphNodeType::Groom { op, .. } => node_type_icon(&op.0),
        IceGraphNodeType::Array { .. } => crate::icons::LIST_NUMBERS,
        IceGraphNodeType::Compose { .. } => crate::icons::ARROWS_IN_LINE_HORIZONTAL,
        IceGraphNodeType::Ramp { .. } => crate::icons::GRADIENT,
        IceGraphNodeType::Decompose { .. } => crate::icons::ARROWS_OUT_LINE_HORIZONTAL,
        IceGraphNodeType::Compound { .. } => crate::icons::DIAMOND,
        IceGraphNodeType::CompoundInput { .. } => crate::icons::SIGN_IN,
        IceGraphNodeType::CompoundOutput { .. } => crate::icons::SIGN_OUT,
        IceGraphNodeType::Parameter { .. } => crate::icons::SLIDERS,
        IceGraphNodeType::Snippet { .. } => crate::icons::CODE,
    }
}

// MESH DATA

// A single named primvar channel. The outer Vec is per-element
/// (vertex, face, or facevarying), the inner Vec is the tuple width (1, 2, 3,
/// 4).
#[derive(Clone, Debug, Default)]
pub struct PrimVar {
    pub name: String,
    pub interp: PrimVarInterp,
    pub values: Vec<Vec<f32>>, // values[elem_idx][component]
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum PrimVarInterp {
    #[default]
    Vertex, // one value per vertex/point
    Uniform,     // one value per face
    FaceVarying, // one value per face-vertex
    Constant,    // one value for the whole prim
}

#[derive(Clone, Debug, Default)]
pub struct MeshData {
    pub vertices: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
    pub points: Vec<[f32; 3]>,  // scatter / point-cloud points
    pub normals: Vec<[f32; 3]>, // per-vertex normals (may be empty)
    pub primvars: Vec<PrimVar>, // arbitrary extra channels
    /// Original face-vertex counts before triangulation (for face count
    /// display)
    pub face_count: usize,
    /// Polygons as vertex loops, when the mesh has them. `indices` then holds
    /// their triangulation. Empty for meshes that are only triangles.
    pub polys: Vec<Vec<u32>>,
    /// Texture coordinates, one pair per triangle corner in the order of
    /// `indices`. Empty when the mesh has none.
    pub uvs: Vec<[f32; 2]>,
    /// Curves: their control points end to end, and how many each one has.
    pub curve_points: Vec<[f32; 3]>,
    pub curve_counts: Vec<u32>,
    /// How the curves pass through their control points (USD BasisCurves).
    pub curve_basis: CurveBasis,
    pub curve_wrap: CurveWrap,
    /// Width of each of `points`, or one for them all. Empty, or 0 for a point:
    /// drawn at a size of the viewport's choosing.
    pub widths: Vec<f32>,
}

// The curve enums live with the geometry model (`xms-geo`).
/// The order a rotation's three angles turn in, as USD's `xformOp:rotateXYZ`
/// and its five others, Maya's and Houdini's orders: `XYZ` turns about X
/// first, then Y, then Z, each about the world's axes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RotationOrder {
    #[default]
    XYZ,
    XZY,
    YXZ,
    YZX,
    ZXY,
    ZYX,
}

impl RotationOrder {
    pub const ALL: [RotationOrder; 6] = [
        RotationOrder::XYZ,
        RotationOrder::XZY,
        RotationOrder::YXZ,
        RotationOrder::YZX,
        RotationOrder::ZXY,
        RotationOrder::ZYX,
    ];

    /// What Transform turned in before it had an order.
    pub fn before_orders() -> RotationOrder {
        RotationOrder::ZYX
    }

    pub fn label(self) -> &'static str {
        match self {
            RotationOrder::XYZ => "XYZ",
            RotationOrder::XZY => "XZY",
            RotationOrder::YXZ => "YXZ",
            RotationOrder::YZX => "YZX",
            RotationOrder::ZXY => "ZXY",
            RotationOrder::ZYX => "ZYX",
        }
    }

    /// The axes in the order they turn, first first.
    fn axes(self) -> [usize; 3] {
        match self {
            RotationOrder::XYZ => [0, 1, 2],
            RotationOrder::XZY => [0, 2, 1],
            RotationOrder::YXZ => [1, 0, 2],
            RotationOrder::YZX => [1, 2, 0],
            RotationOrder::ZXY => [2, 0, 1],
            RotationOrder::ZYX => [2, 1, 0],
        }
    }

    /// The same turns as glam's angles about moving axes: the last axis
    /// first.
    fn glam(self) -> glam::EulerRot {
        use glam::EulerRot;
        match self {
            RotationOrder::XYZ => EulerRot::ZYX,
            RotationOrder::XZY => EulerRot::YZX,
            RotationOrder::YXZ => EulerRot::ZXY,
            RotationOrder::YZX => EulerRot::XZY,
            RotationOrder::ZXY => EulerRot::YXZ,
            RotationOrder::ZYX => EulerRot::XYZ,
        }
    }

    /// The rotation of angles `r` (radians, about X, Y and Z).
    pub fn quat(self, r: Vec3) -> glam::Quat {
        let [a, b, c] = self.axes();
        glam::Quat::from_euler(self.glam(), r[c], r[b], r[a])
    }

    /// The angles about X, Y and Z (radians) of rotation `q`.
    pub fn angles(self, q: glam::Quat) -> Vec3 {
        let [a, b, c] = self.axes();
        let (k, j, i) = q.to_euler(self.glam());
        let mut r = Vec3::ZERO;
        (r[c], r[b], r[a]) = (k, j, i);
        r
    }
}

/// A prim's own transform, as the operators that make a prim hold it (Cube,
/// Sphere, Grid, Camera, Light): scale, then rotate (degrees) in `order`, both
/// about `pivot`, then translate. USD's translate, pivot, rotate, scale and
/// the pivot back, as the Transform operator does. Saved flattened into the
/// operator, so a Camera's or Light's `translate` and `rotate` saved before
/// it existed read as they were (and turned as they did: ZYX in Rotate
/// Order's terms, the order a saved one without `order` gets).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Xform {
    #[serde(default)]
    pub translate: [f32; 3],
    #[serde(default)]
    pub rotate: [f32; 3],
    #[serde(default = "ones")]
    pub scale: [f32; 3],
    #[serde(default)]
    pub pivot: [f32; 3],
    #[serde(default = "RotationOrder::before_orders")]
    pub order: RotationOrder,
}

fn ones() -> [f32; 3] {
    [1.0; 3]
}

impl Default for Xform {
    fn default() -> Self {
        Xform {
            translate: [0.0; 3],
            rotate: [0.0; 3],
            scale: [1.0; 3],
            pivot: [0.0; 3],
            order: RotationOrder::XYZ,
        }
    }
}

impl Xform {
    /// At `translate`, turned by `rotate` (degrees), in the default order.
    pub fn at(translate: [f32; 3], rotate: [f32; 3]) -> Self {
        Xform {
            translate,
            rotate,
            ..Default::default()
        }
    }

    /// The rotation.
    pub fn quat(&self) -> glam::Quat {
        self.order.quat(Vec3::from(self.rotate.map(f32::to_radians)))
    }

    /// Its matrix: the prim's placement under its parents.
    pub fn matrix(&self) -> glam::Mat4 {
        let p = Vec3::from(self.pivot);
        glam::Mat4::from_translation(Vec3::from(self.translate) + p)
            * glam::Mat4::from_quat(self.quat())
            * glam::Mat4::from_scale(Vec3::from(self.scale))
            * glam::Mat4::from_translation(-p)
    }

    /// The pivot moved to `p`, the prim staying where it is: its translate
    /// made up for it, as Maya's Center Pivot does.
    pub fn set_pivot(&mut self, p: [f32; 3]) {
        let m = self.matrix();
        self.pivot = p;
        self.set_matrix(m);
    }

    /// Its values made to give matrix `m`, its pivot and order kept: what
    /// typing a place in the Selection bar (in the world, say) puts in it.
    pub fn set_matrix(&mut self, m: glam::Mat4) {
        let (s, r, t) = m.to_scale_rotation_translation();
        let p = Vec3::from(self.pivot);
        // m x = R S (x - p) + translate + p, so m's translation is
        // translate + p - R S p.
        let translate = t - p + r * (s * p);
        let a = self.order.angles(r);
        self.translate = (translate + Vec3::ZERO).to_array();
        self.rotate = [a.x.to_degrees() + 0.0, a.y.to_degrees() + 0.0, a.z.to_degrees() + 0.0];
        self.scale = s.to_array();
    }
}

pub use xms_geo::{CurveBasis, CurveWrap};

impl MeshData {
    pub fn from_triangles(vertices: Vec<[f32; 3]>, indices: Vec<u32>) -> Self {
        let face_count = indices.len() / 3;
        Self {
            vertices,
            indices,
            face_count,
            ..Default::default()
        }
    }

    /// Mesh from polygons of any size. Triangulates them for drawing and keeps
    /// the polygons for modelling.
    pub fn from_polys(vertices: Vec<[f32; 3]>, polys: Vec<Vec<u32>>) -> Self {
        let mut indices = Vec::new();
        for poly in &polys {
            for i in 1..poly.len().saturating_sub(1) {
                indices.extend([poly[0], poly[i], poly[i + 1]]);
            }
        }
        let mut m = Self {
            vertices,
            indices,
            face_count: polys.len(),
            polys,
            ..Default::default()
        };
        m.compute_normals();
        m
    }

    /// The mesh's polygons: the stored ones, or its triangles.
    pub fn polygons(&self) -> Vec<Vec<u32>> {
        if !self.polys.is_empty() {
            return self.polys.clone();
        }
        self.indices.chunks_exact(3).map(|t| t.to_vec()).collect()
    }

    /// Positions, normals and triangle indices for drawing. A mesh with
    /// polygons is drawn with hard edges where neighbouring polygons meet at
    /// more than 40 degrees and smooth shading elsewhere, so a box looks like a
    /// box and a sphere like a sphere.
    pub fn render_buffers(&self) -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<u32>) {
        use glam::Vec3;
        if self.polys.is_empty() {
            let normals = if self.normals.len() == self.vertices.len() {
                self.normals.clone()
            } else {
                self.vertices.iter().map(|_| [0.0f32, 1.0, 0.0]).collect()
            };
            return (self.vertices.clone(), normals, self.indices.clone());
        }
        let v = |i: u32| Vec3::from_array(self.vertices[i as usize]);
        let face_n: Vec<Vec3> = self
            .polys
            .iter()
            .map(|poly| {
                let mut n = Vec3::ZERO;
                for i in 0..poly.len() {
                    n += v(poly[i]).cross(v(poly[(i + 1) % poly.len()]));
                }
                n
            })
            .collect();
        let unit: Vec<Vec3> = face_n.iter().map(|n| n.normalize_or_zero()).collect();
        // The faces around each point, in face order, as one list: point i's
        // are `around[start[i]..start[i + 1]]` (one allocation, however many
        // points: a deforming mesh is made again every frame).
        let n = self.vertices.len();
        let mut start = vec![0usize; n + 1];
        for poly in &self.polys {
            for &i in poly {
                start[i as usize + 1] += 1;
            }
        }
        for i in 0..n {
            start[i + 1] += start[i];
        }
        let mut around = vec![0u32; start[n]];
        let mut fill = start.clone();
        for (p, poly) in self.polys.iter().enumerate() {
            for &i in poly {
                around[fill[i as usize]] = p as u32;
                fill[i as usize] += 1;
            }
        }
        let limit = 40f32.to_radians().cos();
        let corners = start[n];
        let (mut pos, mut nrm, mut idx) = (
            Vec::with_capacity(corners),
            Vec::with_capacity(corners),
            Vec::with_capacity(corners * 3),
        );
        for (p, poly) in self.polys.iter().enumerate() {
            let own = unit[p];
            let base = pos.len() as u32;
            for &i in poly {
                // Area-weighted average over the neighbours within the angle limit.
                let n: Vec3 = around[start[i as usize]..start[i as usize + 1]]
                    .iter()
                    .filter(|q| unit[**q as usize].dot(own) >= limit)
                    .map(|q| face_n[*q as usize])
                    .sum();
                pos.push(self.vertices[i as usize]);
                nrm.push(if n.length_squared() > 0.0 {
                    n.normalize().to_array()
                } else {
                    own.to_array()
                });
            }
            for i in 1..poly.len().saturating_sub(1) {
                idx.extend([base, base + i as u32, base + i as u32 + 1]);
            }
        }
        (pos, nrm, idx)
    }

    /// Compute flat (per-triangle) normals and store them as a Vertex primvar.
    /// Called by generators after building geometry.
    pub fn compute_normals(&mut self) {
        use glam::Vec3;
        let n = self.vertices.len();
        let mut normals = vec![Vec3::ZERO; n];
        let mut counts = vec![0u32; n];

        for tri in self.indices.chunks(3) {
            if tri.len() < 3 {
                continue;
            }
            let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            if a >= n || b >= n || c >= n {
                continue;
            }
            let va = Vec3::from(self.vertices[a]);
            let vb = Vec3::from(self.vertices[b]);
            let vc = Vec3::from(self.vertices[c]);
            let face_n = (vb - va).cross(vc - va);
            normals[a] += face_n;
            counts[a] += 1;
            normals[b] += face_n;
            counts[b] += 1;
            normals[c] += face_n;
            counts[c] += 1;
        }

        self.normals = normals
            .iter()
            .zip(&counts)
            .map(|(n, &c)| {
                // A vertex used only by triangles with no area has no direction of its own.
                if c > 0 && n.length_squared() > 0.0 {
                    n.normalize().to_array()
                } else {
                    [0.0, 1.0, 0.0]
                }
            })
            .collect();

        // Also store as a primvar so the inspector can show it
        self.primvars.retain(|p| p.name != "N");
        self.primvars.push(PrimVar {
            name: "N".into(),
            interp: PrimVarInterp::Vertex,
            values: self.normals.iter().map(|n| vec![n[0], n[1], n[2]]).collect(),
        });
    }

    /// Total number of faces (triangles after triangulation).
    pub fn num_faces(&self) -> usize {
        self.face_count
    }

    /// Every point, numbered as the Primitive Inspector lists them: polygon
    /// vertices, then curve control points, then free points.
    pub fn point_count(&self) -> usize {
        self.vertices.len() + self.curve_points.len() + self.points.len()
    }

    /// Polygon corners: one per point of each polygon, as `Geo` stores them
    /// (`Topology::Mesh::indices`), not the corners of the triangles drawn.
    pub fn corner_count(&self) -> usize {
        if self.polys.is_empty() {
            self.indices.len()
        } else {
            self.polys.iter().map(|p| p.len()).sum()
        }
    }

    /// The point of each polygon corner, polygon after polygon.
    pub fn corner_points(&self) -> Vec<u32> {
        if self.polys.is_empty() {
            self.indices.clone()
        } else {
            self.polys.iter().flatten().copied().collect()
        }
    }

    /// The UV of each polygon corner, in the order of `corner_points`, read
    /// back from `uvs` (one per triangle corner, each polygon a fan from its
    /// first corner, as `from_polys` and `Geo::to_mesh` triangulate). `None`
    /// when the mesh has no UVs or they do not follow that triangulation.
    pub fn corner_uvs(&self) -> Option<Vec<[f32; 2]>> {
        if self.uvs.is_empty() || self.uvs.len() != self.indices.len() {
            return None;
        }
        if self.polys.is_empty() {
            return Some(self.uvs.clone());
        }
        let tris: usize = self.polys.iter().map(|p| p.len().saturating_sub(2)).sum();
        if tris * 3 != self.uvs.len() {
            return None;
        }
        let mut out = Vec::with_capacity(self.corner_count());
        let mut t = 0usize; // first triangle of the polygon
        for p in &self.polys {
            let n = p.len();
            if n < 3 {
                out.extend(std::iter::repeat([0.0; 2]).take(n));
                continue;
            }
            // Corner 0 starts every triangle; corner k (1..n-1) is the second
            // corner of triangle k-1, and the last is the third of the last.
            out.push(self.uvs[t * 3]);
            for k in 1..n - 1 {
                out.push(self.uvs[(t + k - 1) * 3 + 1]);
            }
            out.push(self.uvs[(t + n - 3) * 3 + 2]);
            t += n - 2;
        }
        Some(out)
    }

    /// The segments of the curves' control hulls: each pair of control points
    /// that follow each other along a curve, and the last back to the first on
    /// a periodic curve. Indices are into `curve_points`.
    pub fn curve_segments(&self) -> Vec<[u32; 2]> {
        let closed = self.curve_wrap == CurveWrap::Periodic;
        let mut out = Vec::with_capacity(self.curve_points.len());
        let mut at = 0u32;
        for &n in &self.curve_counts {
            for k in 1..n {
                out.push([at + k - 1, at + k]);
            }
            if closed && n > 2 {
                out.push([at + n - 1, at]);
            }
            at += n;
        }
        out
    }
}

// EVAL RESULT

#[derive(Clone, Debug)]
pub struct Prim {
    pub path: String,
    /// Shared: a packed primitive is passed along without being copied.
    pub mesh: std::sync::Arc<MeshData>,
    /// Chosen by a Pick Primitives node. Nodes that change a mesh then work on
    /// the picked primitives and pass the others through untouched.
    pub picked: bool,
    /// Path of the material bound to it in the file it came from.
    pub material: Option<String>,
    /// Its preview and full bindings, and their strengths, when Material
    /// Binding set any (`core::material::Bindings`).
    pub bindings: Option<std::sync::Arc<crate::core::material::Bindings>>,
    /// The material the Viewer draws (the preview binding's, else
    /// `material`'s), as far as it can show it.
    pub look: Option<std::sync::Arc<Look>>,
    /// The hierarchy of the stage it came from, shared with every other
    /// primitive of that stage. The scene explorer lists the stage from it.
    pub stage: Option<std::sync::Arc<crate::usd_scene::StageTree>>,
    /// The geometry `mesh` is a view of, in its own space with every attribute.
    /// `None` once a node rebuilds the mesh outside it (merging several
    /// primitives into one, for instance).
    pub geo: Option<std::sync::Arc<crate::core::geo::Geo>>,
    /// The primitive as it was loaded, shared by everything made from it: what
    /// its edits are measured against (see `crate::edits`). `None` for
    /// primitives that did not come from a composed stage.
    pub source: Option<std::sync::Arc<Source>>,
    /// Where `mesh` is drawn: as it is, or as copies of a shared mesh.
    pub place: Placement,
    /// Its USD purpose, which the scene explorer's purpose toggles filter by.
    pub purpose: Purpose,
    /// Properties set on it by Set Attribute (attributes and metadata by name:
    /// `visibility`, `kind`, `doubleSided`…), written by Write USD. Empty as
    /// loaded. Shared, as the mesh is.
    pub props: std::sync::Arc<std::collections::BTreeMap<String, crate::core::properties::Value>>,
    /// Values Set Attribute set on the prims Imago made above it (the Xforms of
    /// its Primitive Location), by path. Every primitive below such a prim
    /// carries them; Write USD writes them once, on the Xform.
    pub above: std::sync::Arc<std::collections::BTreeMap<String, crate::core::properties::Opinions>>,
    /// A point instancer: its points are its instances, and these are its
    /// prototypes' paths by `protoIndex`. It is not drawn, nor merged into a
    /// mesh: its prototypes are drawn at its points. `None` for the rest.
    pub instancing: Option<std::sync::Arc<Vec<String>>>,
    /// A point instancer's prototype mesh: its placements are made from the
    /// instancer's points that use its prototype (`core::instancing::sync`), so
    /// what moves the points moves the copies. `None` for the rest.
    pub instanced_by: Option<std::sync::Arc<InstancedBy>>,
    /// A material Material Binding put in the scene: this prim is it (a USD
    /// `Material`), with no geometry. `None` for the rest.
    pub shading: Option<std::sync::Arc<crate::core::material::Material>>,
    /// A camera: this prim is one (a USD `Camera`), with no geometry; where it
    /// is and looks is its placement. `None` for the rest.
    pub camera: Option<std::sync::Arc<crate::core::camera::Camera>>,
    /// A render prim: this prim is a RenderSettings, RenderProduct or
    /// RenderVar, with no geometry (`core::render`). `None` for the rest.
    pub render: Option<std::sync::Arc<crate::core::render::RenderPrim>>,
    /// A light: this prim is one (a UsdLux light), with no geometry; where it
    /// is and which way it faces is its placement. `None` for the rest.
    pub light: Option<std::sync::Arc<crate::core::light::Light>>,
    /// A volume: this prim is one (a USD `Volume`, its fields in a VDB file),
    /// with no geometry of its own. `None` for the rest.
    pub volume: Option<std::sync::Arc<crate::core::volume::Volume>>,
    /// The collections it holds (Collection): written as its `CollectionAPI`s.
    /// A prim made only to hold them (`is_holder`) is a Scope.
    pub collections: Option<std::sync::Arc<Vec<crate::core::collections::Collection>>>,
}

/// Which instancer a prototype mesh is drawn by, and what its placements were
/// last made from.
#[derive(Clone, Debug)]
pub struct InstancedBy {
    /// The instancer's path.
    pub instancer: String,
    /// The `protoIndex` of the mesh's prototype.
    pub index: u32,
    /// The mesh's transform inside its prototype.
    pub inside: glam::Mat4,
    /// Instances not drawn (`invisibleIds`).
    pub hidden: std::sync::Arc<Vec<i64>>,
    /// The instancer's points and placement the placements were made from.
    pub geo: std::sync::Arc<crate::core::geo::Geo>,
    pub place: Placement,
    /// For a prototype an Instancer took from a file: the file's prim it is.
    pub file: Option<std::sync::Arc<ProtoFile>>,
}

/// A prototype an Instancer took from a stage: what Write USD references in
/// place of writing its geometry, while its prims are as they were read.
#[derive(Clone, Debug)]
pub struct ProtoFile {
    /// The prototype's root under the instancer (`/scatter/Prototypes/tree`).
    pub root: String,
    /// The stage's file, and its prim the prototype is.
    pub source: std::path::PathBuf,
    pub prim: String,
    /// Where that prim is in its stage's world, in Imago's space: the root's
    /// transform within the prototype.
    pub world: glam::DMat4,
    /// This prim as the Instancer took it: its geometry and material, and
    /// whether they were the file's then.
    pub geo: Option<std::sync::Arc<crate::core::geo::Geo>>,
    pub material: Option<String>,
    pub as_read: bool,
}

/// A packed primitive as it was loaded from its stage.
#[derive(Clone, Debug)]
pub struct Source {
    pub geo: std::sync::Arc<crate::core::geo::Geo>,
    pub place: Placement,
    pub material: Option<String>,
    pub purpose: Purpose,
}

/// A packed primitive's USD purpose: what kind of drawing it is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Purpose {
    /// No purpose: always drawn.
    #[default]
    Default,
    /// Final geometry. `has_proxy`: its asset also carries proxy geometry,
    /// drawn in its place while proxies are shown.
    Render { has_proxy: bool },
    /// A light stand-in for render geometry.
    Proxy,
    /// A helper, never rendered.
    Guide,
}

/// The purposes the viewport can show or hide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PurposeKind {
    Render,
    Proxy,
    Guide,
}

/// Where a packed primitive's mesh is drawn.
///
/// Instanced primitives share one mesh in its own space and differ only in
/// where they are placed: a native USD instance is one copy, a point
/// instancer's prototype is many. Moving them moves the placements, not the
/// points; a node that changes the mesh itself works on the placed copies.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Placement {
    /// The mesh is already where it is drawn.
    #[default]
    InPlace,
    /// One copy of a shared mesh.
    One(glam::Mat4),
    /// Many copies of a shared mesh.
    Many(std::sync::Arc<[glam::Mat4]>),
}

impl Placement {
    pub fn is_placed(&self) -> bool {
        !matches!(self, Placement::InPlace)
    }

    /// How many times the mesh is drawn.
    pub fn copies(&self) -> usize {
        match self {
            Placement::Many(m) => m.len(),
            _ => 1,
        }
    }

    /// The placements, empty when the mesh is in place.
    pub fn matrices(&self) -> &[glam::Mat4] {
        match self {
            Placement::InPlace => &[],
            Placement::One(m) => std::slice::from_ref(m),
            Placement::Many(m) => &m[..],
        }
    }

    /// Every copy moved by `m` afterwards.
    pub fn moved(&self, m: glam::Mat4) -> Placement {
        match self {
            Placement::InPlace => Placement::InPlace,
            Placement::One(x) => Placement::One(m * *x),
            Placement::Many(xs) => Placement::Many(xs.iter().map(|x| m * *x).collect()),
        }
    }

    /// The same placement, without comparing every matrix of a large set.
    pub fn same(&self, other: &Placement) -> bool {
        match (self, other) {
            (Placement::InPlace, Placement::InPlace) => true,
            (Placement::One(a), Placement::One(b)) => a == b,
            (Placement::Many(a), Placement::Many(b)) => std::sync::Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// How a surface looks in the viewport: the Viewer's material record. Each
/// channel is a value and, where one feeds it, a texture. Every channel the
/// Viewer may one day draw is kept, drawn or not: today the colour, the
/// emission, the opacity, the transmission and the roughness are drawn; the
/// metallic and the normal map are read only.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub name: String,
    pub color: [f32; 3],
    pub roughness: f32,
    pub metallic: f32,
    pub opacity: f32,
    /// How much light goes through (0 to 1), and the colour it takes: drawn
    /// see-through and tinted.
    pub transmission: f32,
    pub transmission_color: [f32; 3],
    /// Texture files, as full paths.
    pub color_map: Option<std::path::PathBuf>,
    pub emissive_map: Option<std::path::PathBuf>,
    pub roughness_map: Option<std::path::PathBuf>,
    pub metallic_map: Option<std::path::PathBuf>,
    pub normal_map: Option<std::path::PathBuf>,
    /// The colour texture's alpha cuts the surface out.
    pub cutout: bool,
}

impl Default for Look {
    fn default() -> Self {
        Look {
            name: String::new(),
            color: [0.18; 3],
            roughness: 0.5,
            metallic: 0.0,
            opacity: 1.0,
            transmission: 0.0,
            transmission_color: [1.0; 3],
            color_map: None,
            emissive_map: None,
            roughness_map: None,
            metallic_map: None,
            normal_map: None,
            cutout: false,
        }
    }
}

impl Prim {
    pub fn new(path: String, mesh: MeshData) -> Self {
        Self {
            path,
            mesh: std::sync::Arc::new(mesh),
            picked: false,
            material: None,
            bindings: None,
            look: None,
            stage: None,
            geo: None,
            source: None,
            place: Placement::InPlace,
            purpose: Purpose::Default,
            props: Default::default(),
            above: Default::default(),
            instancing: None,
            instanced_by: None,
            shading: None,
            camera: None,
            render: None,
            light: None,
            volume: None,
            collections: None,
        }
    }

    /// Whether it is only there to hold collections: no geometry, nothing
    /// else of its own.
    pub fn is_holder(&self) -> bool {
        self.collections.is_some()
            && self.geo.is_none()
            && self.stage.is_none()
            && self.mesh.vertices.is_empty()
            && self.mesh.points.is_empty()
            && self.instancing.is_none()
            && self.shading.is_none()
            && self.camera.is_none()
            && self.render.is_none()
            && self.light.is_none()
            && self.volume.is_none()
    }

    /// Whether it is geometry, drawn and bound to materials: not a material, a
    /// camera, a render prim, a light or a volume (bound to materials too).
    pub fn is_geometry(&self) -> bool {
        !self.is_holder()
            && self.shading.is_none()
            && self.camera.is_none()
            && self.render.is_none()
            && self.light.is_none()
            && self.volume.is_none()
    }

    /// The mesh where it is drawn: as it is when in place, else every copy
    /// placed and merged. Borrowed when nothing has to be made.
    pub fn world(&self) -> std::borrow::Cow<'_, MeshData> {
        use crate::node_graph::nodes::{merge_all, place_mesh};
        match &self.place {
            Placement::InPlace => std::borrow::Cow::Borrowed(&*self.mesh),
            Placement::One(m) => std::borrow::Cow::Owned(place_mesh(&self.mesh, m)),
            Placement::Many(ms) => {
                let copies: Vec<MeshData> = ms.iter().map(|m| place_mesh(&self.mesh, m)).collect();
                let parts: Vec<&MeshData> = copies.iter().collect();
                std::borrow::Cow::Owned(merge_all(&parts))
            }
        }
    }
}

/// One picked primitive, placed once or in place (or a lone primitive with no
/// pick), through a mesh operation: the operation sees it where it is drawn (as
/// the modelling tools do), and the result goes back into its own space and
/// geometry. Points the operation left alone keep their exact values, so an
/// operation on UVs alone leaves the points shared with the source.
fn edit_in_place(p: &Prim, op: impl FnOnce(MeshData) -> MeshData) -> Prim {
    use crate::node_graph::nodes::place_mesh;
    let at = match p.place {
        Placement::One(at) => Some(at),
        Placement::InPlace => None,
        Placement::Many(_) => return p.clone(),
    };
    let world = p.world().into_owned();
    let edited = op(world.clone());
    let mut local = match at {
        Some(at) => place_mesh(&edited, &at.inverse()),
        None => edited.clone(),
    };
    if local.vertices.len() == p.mesh.vertices.len() {
        for (i, v) in local.vertices.iter_mut().enumerate() {
            if edited.vertices[i] == world.vertices[i] {
                *v = p.mesh.vertices[i];
            }
        }
    }
    match &p.geo {
        Some(geo) => {
            let geo = std::sync::Arc::new(geo.with_mesh_edits(&p.mesh, &local));
            Prim {
                mesh: std::sync::Arc::new(geo.to_mesh()),
                geo: Some(geo),
                ..p.clone()
            }
        }
        None => Prim {
            mesh: std::sync::Arc::new(local),
            ..p.clone()
        },
    }
}

/// The world meshes of some packed primitives, merged into one.
fn merge_world(prims: &[&Prim]) -> MeshData {
    // A point instancer's points are where its prototypes are drawn, not geometry.
    let worlds: Vec<std::borrow::Cow<'_, MeshData>> = prims
        .iter()
        .filter(|p| p.instancing.is_none())
        .map(|p| p.world())
        .collect();
    let parts: Vec<&MeshData> = worlds.iter().map(|w| &**w).collect();
    crate::node_graph::nodes::merge_all(&parts)
}

#[derive(Clone, Debug)]
pub enum EvalResult {
    Single(MeshData),
    Named(Vec<Prim>),
    /// Skeleton + clip. Shared, so passing it along the graph is cheap.
    Anim(std::sync::Arc<crate::core::anim::AnimData>),
    /// A material, for Material Binding to put in the scene. Shared.
    Material(std::sync::Arc<crate::core::material::Material>),
    /// An image (Load Image), for the Image Viewer: its pixels as stored, and
    /// the colour space they are in (empty: the rendering space). Changing the
    /// space changes how they are read, never the pixels: the Image Viewer
    /// turns them into its view in one go, and image operators will bring them
    /// into the rendering space where they compute. Shared.
    Image(std::sync::Arc<xms_image::Image>, String),
}

impl EvalResult {
    pub fn into_mesh(self) -> MeshData {
        match self {
            EvalResult::Single(m) => m,
            EvalResult::Named(prims) => merge_world(&prims.iter().collect::<Vec<_>>()),
            EvalResult::Anim(_) | EvalResult::Material(_) | EvalResult::Image(..) => MeshData::default(),
        }
    }

    /// Each primitive where it is drawn, kept apart. Unlike `into_mesh`, curves
    /// of different kinds keep their control points instead of becoming
    /// polylines, so this is what the Primitive Inspector lists.
    pub fn into_parts(self) -> Vec<MeshData> {
        match self {
            EvalResult::Single(m) => vec![m],
            EvalResult::Named(prims) => prims.iter().map(|p| p.world().into_owned()).collect(),
            EvalResult::Anim(_) | EvalResult::Material(_) | EvalResult::Image(..) => vec![],
        }
    }

    pub fn as_anim(&self) -> Option<&std::sync::Arc<crate::core::anim::AnimData>> {
        if let EvalResult::Anim(a) = self {
            Some(a)
        } else {
            None
        }
    }

    pub fn as_mesh(&self) -> MeshData {
        self.clone().into_mesh()
    }

    /// Everything as one mesh, shared. A single packed primitive is handed over
    /// as it is. Several are merged once and the merge is kept while the same
    /// primitives keep arriving, so a heavy model is not copied each time the
    /// graph is evaluated.
    pub fn shared_mesh(&self) -> std::sync::Arc<MeshData> {
        use std::sync::{Arc, Mutex};
        type Kept = (Vec<(Arc<MeshData>, Placement)>, Arc<MeshData>);
        static MERGED: Mutex<Vec<Kept>> = Mutex::new(Vec::new());
        match self {
            EvalResult::Named(prims) if prims.len() == 1 && !prims[0].place.is_placed() => prims[0].mesh.clone(),
            EvalResult::Named(prims) => {
                let mut kept = MERGED.lock().unwrap();
                let same = |parts: &Vec<(Arc<MeshData>, Placement)>| {
                    parts.len() == prims.len()
                        && parts
                            .iter()
                            .zip(prims)
                            .all(|((m, pl), b)| Arc::ptr_eq(m, &b.mesh) && pl.same(&b.place))
                };
                if let Some((_, m)) = kept.iter().find(|(parts, _)| same(parts)) {
                    return m.clone();
                }
                let merged = Arc::new(merge_world(&prims.iter().collect::<Vec<_>>()));
                if kept.len() >= 2 {
                    kept.remove(0);
                }
                kept.push((
                    prims.iter().map(|p| (p.mesh.clone(), p.place.clone())).collect(),
                    merged.clone(),
                ));
                merged
            }
            other => Arc::new(other.as_mesh()),
        }
    }

    /// True when this is packed primitives with at least one picked.
    #[cfg(test)]
    pub fn has_picked(&self) -> bool {
        matches!(self, EvalResult::Named(prims) if prims.iter().any(|p| p.picked))
    }

    /// The mesh a modifying node works on: the picked primitives as one mesh
    /// when some are picked, everything as one mesh otherwise.
    pub fn work_mesh(&self) -> MeshData {
        match self {
            EvalResult::Named(prims) if prims.iter().any(|p| p.picked) => {
                merge_world(&prims.iter().filter(|p| p.picked).collect::<Vec<_>>())
            }
            other => other.as_mesh(),
        }
    }

    /// Run a mesh operation. On packed primitives with some picked, only those
    /// go through it, and the rest pass through as they are.
    ///
    /// One picked primitive placed once (every prim of a composed stage) is
    /// edited where it is drawn and stays itself: the result goes back into its
    /// own space under the same placement, and into its geometry, where only
    /// the columns the operation changed are replaced. Several picked come out
    /// merged as one primitive, still picked, in the place of the first of
    /// them. With none picked, a lone primitive is edited where it is drawn and
    /// stays itself; several are merged and go through as one mesh.
    pub fn map_mesh(&self, op: impl FnOnce(MeshData) -> MeshData) -> EvalResult {
        match self {
            EvalResult::Named(prims)
                if prims.iter().filter(|p| p.picked).count() == 1
                    && prims.iter().any(|p| p.picked && matches!(p.place, Placement::One(_))) =>
            {
                let mut op = Some(op);
                EvalResult::Named(
                    prims
                        .iter()
                        .map(|p| {
                            if p.picked {
                                if let Some(f) = op.take() {
                                    return edit_in_place(p, f);
                                }
                            }
                            p.clone()
                        })
                        .collect(),
                )
            }
            EvalResult::Named(prims) if prims.iter().any(|p| p.picked) => {
                let result = op(self.work_mesh());
                let mut out: Vec<Prim> = Vec::with_capacity(prims.len());
                let mut result = Some(result);
                for p in prims {
                    if !p.picked {
                        out.push(p.clone());
                        continue;
                    }
                    if let Some(mesh) = result.take() {
                        out.push(Prim {
                            path: p.path.clone(),
                            mesh: std::sync::Arc::new(mesh),
                            picked: true,
                            material: p.material.clone(),
                            bindings: p.bindings.clone(),
                            look: p.look.clone(),
                            stage: p.stage.clone(),
                            geo: None,
                            source: p.source.clone(),
                            place: Placement::InPlace,
                            purpose: p.purpose,
                            props: p.props.clone(),
                            above: p.above.clone(),
                            instancing: p.instancing.clone(),
                            instanced_by: p.instanced_by.clone(),
                            shading: p.shading.clone(),
                            camera: p.camera.clone(),
                            render: p.render.clone(),
                            light: p.light.clone(),
                            volume: p.volume.clone(),
                            collections: p.collections.clone(),
                        });
                    }
                }
                EvalResult::Named(out)
            }
            // One primitive, none picked (a shape, a file with one mesh):
            // it is edited where it is drawn and stays itself, path and all.
            EvalResult::Named(prims)
                if prims.len() == 1 && !prims[0].picked && !matches!(prims[0].place, Placement::Many(_)) =>
            {
                EvalResult::Named(vec![edit_in_place(&prims[0], op)])
            }
            other => EvalResult::Single(op(other.as_mesh())),
        }
    }

    /// Paths of the packed primitives, in order.
    #[cfg(test)]
    pub fn prim_paths(&self) -> Vec<String> {
        match self {
            EvalResult::Named(prims) => prims.iter().map(|p| p.path.clone()).collect(),
            _ => vec![],
        }
    }
}

// PRIMITIVE INSPECTOR STATE

#[derive(Clone, Debug, Default, PartialEq)]
pub enum PrimInspectorTab {
    Vertex,
    Edge,
    /// One row per polygon. Per-polygon primvars sit here too.
    Uniform,
    FaceVarying,
    Constant,
    /// The selected prims themselves: their properties, by name, with where
    /// each comes from. The tab the inspector opens on, every session: it costs
    /// nothing to show, where a geometry tab lists every element.
    #[default]
    Properties,
    /// Joints of a clip, at the playhead.
    Joint,
    /// Bones of a clip: each runs from one joint to another.
    Bone,
}

/// Which columns the Primitive Inspector's geometry tabs show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InspectorShow {
    #[default]
    All,
    /// What the geometry holds.
    Stored,
    /// What it has from its topology and points (`intrinsic:…`).
    Intrinsics,
}

impl InspectorShow {
    /// Whether the column named `name` is shown.
    pub fn shows(self, name: &str) -> bool {
        let intrinsic = xms_geo::intrinsics::is_intrinsic(name);
        match self {
            InspectorShow::All => true,
            InspectorShow::Stored => !intrinsic,
            InspectorShow::Intrinsics => intrinsic,
        }
    }
}

/// One tab of the inspector, ready to draw.
#[derive(Clone, Debug, Default)]
pub struct InspectorTable {
    pub rows: usize,
    /// Text columns before the numbers (joint names; a primitive's path and
    /// type), each with its heading.
    pub texts: Vec<(String, Vec<String>)>,
    /// Column group name and its values per row. A group wider than one is
    /// shown as name.X, name.Y, name.Z, unless it is an array.
    pub cols: Vec<(String, Vec<Vec<f32>>)>,
    /// Columns whose values are arrays of any length (the points of a face or
    /// an edge, a list attribute's), each shown in one cell as `[0, 3, 2, 1]`,
    /// with the length in characters of their widest cell.
    pub arrays: Vec<(String, usize)>,
    /// Columns of whole numbers (an int or bool attribute's): shown as `3`,
    /// not `3.0000`.
    pub ints: Vec<String>,
}

/// An array as one cell shows it: whole numbers as they are (`[0, 3, 2, 1]`),
/// any other as every number is shown (`[0.2500, 1.0000]`).
pub fn array_text(values: &[f32]) -> String {
    let whole = values.iter().all(|v| v.fract() == 0.0);
    let items: Vec<String> = values
        .iter()
        .map(|v| match whole {
            true => format!("{}", *v as i64),
            false => format!("{v:.4}"),
        })
        .collect();
    format!("[{}]", items.join(", "))
}

#[derive(Default)]
pub struct PrimInspectorState {
    pub active_tab: PrimInspectorTab,
    pub row_offset: usize,
    /// Which columns the geometry tabs show: all, the stored attributes, or
    /// the intrinsics.
    pub show: InspectorShow,

    // Primitives or clip of the scene at the view flag (the selected row's
    // part of it), cooked once per graph revision and selection. The
    // primitives only once a geometry tab asks for them (`parts_loaded`);
    // until then `summary` counts them.
    cached_parts: Option<std::sync::Arc<Vec<crate::prim_inspector::Part>>>,
    parts_loaded: bool,
    summary: crate::prim_inspector::Summary,
    cached_clip: Option<std::sync::Arc<crate::core::anim::AnimData>>,
    cached_node_id: Option<NodeId>,
    cached_paths: Vec<String>,
    cached_rev: Option<u64>,
    /// The Properties tab's rows.
    cached_props: std::sync::Arc<Vec<crate::prim_inspector::PropRow>>,
    /// A prim to edit, asked for on the Properties tab with Enter or Edit
    /// Selected (right-click): an Edit Primitive naming it is added after the
    /// viewed operator.
    pub edit_request: Option<Vec<String>>,
    // The open tab, built once per cached data (and per frame for a clip).
    table_key: Option<(PrimInspectorTab, usize)>,
    table: InspectorTable,
}

impl PrimInspectorState {
    /// Whether what is held is for this operator, these selected paths and this
    /// revision of the graph.
    pub fn is_cache_valid(&self, node_id: Option<NodeId>, paths: &[String], revision: u64) -> bool {
        self.cached_node_id == node_id && self.cached_paths == paths && self.cached_rev == Some(revision)
    }

    /// What is shown for this operator, these paths and this revision: the
    /// clip, the properties and the counts of the geometry. The geometry itself
    /// comes with `set_parts`, when a geometry tab is opened.
    pub fn update_cache(
        &mut self,
        node_id: Option<NodeId>,
        paths: &[String],
        summary: crate::prim_inspector::Summary,
        clip: Option<std::sync::Arc<crate::core::anim::AnimData>>,
        props: Vec<crate::prim_inspector::PropRow>,
        revision: u64,
    ) {
        self.cached_props = std::sync::Arc::new(props);
        self.summary = summary;
        self.cached_parts = None;
        self.parts_loaded = false;
        self.cached_clip = clip;
        self.cached_node_id = node_id;
        self.cached_paths = paths.to_vec();
        self.cached_rev = Some(revision);
        self.table_key = None;
        self.table = InspectorTable::default();
    }

    /// The geometry, made when a geometry tab first asks for it.
    pub fn set_parts(&mut self, parts: Vec<crate::prim_inspector::Part>) {
        self.cached_parts = Some(std::sync::Arc::new(parts)).filter(|p| !p.is_empty());
        self.parts_loaded = true;
        self.table_key = None;
        self.table = InspectorTable::default();
    }

    /// Whether the geometry has been made for what is cached.
    pub fn parts_loaded(&self) -> bool {
        self.parts_loaded
    }

    /// The counts of the geometry, made or not.
    pub fn summary(&self) -> crate::prim_inspector::Summary {
        self.summary
    }

    /// The primitives shown, each where it is drawn.
    pub fn cached_parts(&self) -> Option<std::sync::Arc<Vec<crate::prim_inspector::Part>>> {
        self.cached_parts.clone()
    }
    pub fn cached_clip(&self) -> Option<std::sync::Arc<crate::core::anim::AnimData>> {
        self.cached_clip.clone()
    }
    /// The Properties tab's rows.
    pub fn cached_props(&self) -> std::sync::Arc<Vec<crate::prim_inspector::PropRow>> {
        self.cached_props.clone()
    }

    /// True when the stored table is this tab at this frame.
    pub fn table_is_for(&self, tab: &PrimInspectorTab, frame: usize) -> bool {
        self.table_key.as_ref() == Some(&(tab.clone(), frame))
    }

    pub fn set_table(&mut self, tab: PrimInspectorTab, frame: usize, table: InspectorTable) {
        self.table_key = Some((tab, frame));
        self.table = table;
    }

    /// Lend the table out for drawing; hand it back with `put_table`.
    pub fn take_table(&mut self) -> InspectorTable {
        std::mem::take(&mut self.table)
    }
    pub fn put_table(&mut self, table: InspectorTable) {
        self.table = table;
    }

    /// Clear cache when tab changes
    pub fn set_active_tab(&mut self, tab: PrimInspectorTab) {
        if self.active_tab != tab {
            self.active_tab = tab;
            self.row_offset = 0;
        }
    }
}

// SCENE HIERARCHY

/// Pick a display icon based on the prim name and whether it has children.
/// Matches common USD naming conventions (Geom, pCylinder, pSphere, etc.).
fn prim_icon(name: &str, has_children: bool) -> &'static str {
    let lower = name.to_lowercase();
    if has_children {
        if lower.contains("geom") {
            return crate::icons::CUBE_TRANSPARENT;
        }
        if lower.contains("xform") {
            return crate::icons::ARROWS_OUT_CARDINAL;
        }
        if lower.contains("look") || lower.contains("mat") {
            return crate::icons::PALETTE;
        }
        return crate::icons::FOLDER_SIMPLE; // generic xform / group
    }
    // Leaf mesh — guess from name
    if lower.contains("cylinder") || lower.contains("tube") {
        return crate::icons::CYLINDER;
    }
    if lower.contains("sphere") || lower.contains("ball") {
        return crate::icons::SPHERE;
    }
    if lower.contains("cube") || lower.contains("box") {
        return crate::icons::CUBE;
    }
    if lower.contains("plane") || lower.contains("grid") {
        return crate::icons::GRID_FOUR;
    }
    if lower.contains("cone") {
        return crate::icons::TRIANGLE;
    }
    crate::icons::POLYGON // generic mesh leaf
}

/// Icon for a prim of a composed stage, by its type.
fn stage_icon(n: &crate::usd_scene::StageNode, has_children: bool) -> &'static str {
    match n.type_name.as_str() {
        "Mesh" => prim_icon(&n.name, false),
        "BasisCurves" | "NurbsCurves" | "HermiteCurves" => crate::icons::BEZIER_CURVE,
        "Points" => crate::icons::DOTS_NINE,
        "PointInstancer" => crate::icons::SQUARES_FOUR,
        "Volume" => crate::icons::CLOUD,
        "Material" => crate::icons::PALETTE,
        "Camera" => crate::icons::VIDEO_CAMERA,
        "Skeleton" | "SkelRoot" => crate::icons::BONE,
        "RenderSettings" | "RenderProduct" | "RenderVar" => crate::icons::SLIDERS_HORIZONTAL,
        t if t.ends_with("Light") || t.ends_with("Light_1") => crate::icons::LIGHTBULB,
        _ => prim_icon(&n.name, has_children),
    }
}

#[derive(Clone, Debug)]
pub struct SceneObject {
    pub id: SceneObjectId,
    pub name: String,
    pub icon: &'static str,
    pub depth: usize,
    pub has_children: bool,
    pub expanded: bool,
    /// What the row's expansion is remembered by: unique, so two rows of the
    /// same name do not open together. A prim of a composed stage uses its
    /// path, shared with the viewport, which draws by it.
    pub key: String,
    /// The prim path of a row of a composed stage, whatever its type. These
    /// rows decide what the viewport draws as geometry or as a box.
    pub stage_path: Option<String>,
    /// The path of the prim the row stands for, a group or a mesh, of a stage
    /// or made in Imago. Selecting the row shows what is at or below it in the
    /// Primitive Inspector. None for joints and a plain mesh.
    pub path: Option<String>,
    /// Its USD type (`Xform`, `Mesh`, `PointInstancer`…), shown in the Scene
    /// Explorer's type column. Empty for rows that are not prims.
    pub type_name: String,
}

/// What a click in the Viewer selects (the Selection bar's Select), as
/// usdview's pick modes: the prim under the pointer, the model it is part of,
/// the instance it is part of; or, Imago's, its top prim.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PickMode {
    #[default]
    Prim,
    /// The nearest prim at or above it of kind component, else of kind
    /// assembly or group, else the prim itself.
    Model,
    /// The instance it is part of: a point instancer's instance
    /// (`/forest/trees[12]`), else the nearest prim at or above it that is
    /// instanceable, else the prim itself.
    Instance,
    /// The prototype it is a copy of (usdview's Prototypes): for a point
    /// instancer's instance, the top of the prototype its point uses, as
    /// the Scene Explorer lists it under the instancer. Else the prim itself.
    Prototype,
    /// The prim at the top of its hierarchy, under the root.
    Top,
}

impl PickMode {
    /// The path a click on `path` selects.
    pub fn picked(self, path: &str, prims: &[Prim]) -> String {
        match self {
            PickMode::Prim => path.to_string(),
            PickMode::Top => path
                .split('/')
                .find(|s| !s.is_empty())
                .map(|s| format!("/{s}"))
                .unwrap_or_else(|| path.to_string()),
            PickMode::Prototype => {
                let Some((instancer, point)) = crate::core::instancing::instance_path(path) else {
                    return path.to_string();
                };
                // The mesh drawn at that point: a prototype's whose copies
                // include it.
                let Some(mesh) = prims.iter().find(|p| {
                    p.instanced_by.as_deref().is_some_and(|by| {
                        by.instancer == instancer && crate::core::instancing::points_of(by).contains(&point)
                    })
                }) else {
                    return path.to_string();
                };
                // Up to the top of its prototype: the highest prim above it
                // the stage marks a prototype, under the instancer.
                let mut up = crate::core::properties::parents(&mesh.path);
                up.push(mesh.path.clone());
                let top = mesh.stage.as_deref().and_then(|tree| {
                    up.iter()
                        .filter(|p| p.starts_with(&format!("{instancer}/")))
                        .find(|p| tree.node(p).is_some_and(|n| n.prototype))
                        .cloned()
                });
                top.unwrap_or_else(|| mesh.path.clone())
            }
            PickMode::Instance => {
                if crate::core::instancing::instance_path(path).is_some() {
                    return path.to_string();
                }
                let tree = prims
                    .iter()
                    .find(|p| p.path == path || path.starts_with(&format!("{}/", p.path)))
                    .and_then(|p| p.stage.as_deref());
                let Some(tree) = tree else {
                    return path.to_string();
                };
                let mut up = crate::core::properties::parents(path);
                up.push(path.to_string());
                up.into_iter()
                    .rev()
                    .find(|p| {
                        matches!(
                            tree.authored(p, "instanceable"),
                            Some(crate::core::properties::Value::Bool(true))
                        )
                    })
                    .unwrap_or_else(|| path.to_string())
            }
            PickMode::Model => {
                let prim = crate::core::instancing::instance_path(path).map_or(path, |(i, _)| i);
                let tree = prims
                    .iter()
                    .find(|p| p.path == prim || path.starts_with(&format!("{}/", p.path)))
                    .and_then(|p| p.stage.as_deref());
                let Some(tree) = tree else {
                    return path.to_string();
                };
                let mut up = crate::core::properties::parents(prim);
                up.push(prim.to_string());
                up.reverse();
                let kind = |p: &str| match tree.authored(p, "kind") {
                    Some(crate::core::properties::Value::Token(k)) => k.clone(),
                    _ => String::new(),
                };
                up.iter()
                    .find(|p| kind(p) == "component")
                    .or_else(|| up.iter().find(|p| matches!(kind(p).as_str(), "assembly" | "group")))
                    .cloned()
                    .unwrap_or_else(|| path.to_string())
            }
        }
    }
}

#[derive(Default)]
pub struct SceneHierarchy {
    pub objects: Vec<SceneObject>,
    /// What a click in the Viewer selects (the Selection bar's Pick).
    pub pick: PickMode,
    /// The paths of the selected rows, prims or groups, in the order they were
    /// selected. The Primitive Inspector shows what is at or below them;
    /// nothing selected, the whole scene. Dragged out, they all go.
    selected_paths: Vec<String>,
    /// What is worked out from them once, at each change, not on every frame:
    /// a box over a scatter can select a hundred thousand instances.
    chosen: Chosen,
    /// The row a Shift+click selects from.
    anchor: Option<String>,
    next_id: usize,
    /// Rows opened or closed, by key. A row not in here takes its default:
    /// prims of a composed stage start closed, everything else open.
    expanded: std::collections::HashMap<String, bool>,
    /// Prims of a composed stage drawn as geometry, with everything below them,
    /// however far the explorer is opened.
    geometry: std::collections::HashSet<String>,
    /// Every composed stage drawn as geometry: no boxes at all.
    pub show_all_geometry: bool,
    /// Purposes drawn, stored so that the default is guide off, proxy on and
    /// render off, as usdview has them: render meshes, the heavy ones, are
    /// not read until they are shown (`usd_scene::render_meshes`).
    show_guide: bool,
    hide_proxy: bool,
    show_render: bool,
    /// Counts changes to what the viewport should draw (expansion, geometry
    /// toggles). The viewport redraws when it moves.
    pub display_revision: u64,
    /// How the Viewer draws a prim and what is below it, chosen in the Scene
    /// Explorer (right-click): over what the scene says (`model:drawMode`). Not
    /// part of the scene, not written.
    draw_modes: std::collections::HashMap<String, DrawMode>,
    /// Prims to edit, asked for with Enter or Edit Selected (right-click): an
    /// Edit Primitive naming them is added after the viewed operator.
    /// A prim to bring into view in the Scene Explorer (F over it): its
    /// rows above opened, and the frames left to find its row.
    pub focus: Option<(String, u8)>,
    pub edit_request: Option<Vec<String>>,
    /// The variant sets of the prims of a composed stage that have some, by
    /// path: their rows say so, and their right-click chooses.
    variant_prims: std::collections::HashMap<String, Vec<xms_scene::VariantSet>>,
    /// A variant chosen with a right-click: a Variant choosing it is added
    /// after the viewed operator (or the viewed Variant takes it).
    pub variant_request: Option<crate::core::variant::Choice>,
    /// Prims of a composed stage whose payload is not loaded: their rows say
    /// so, and their right-click loads it.
    unloaded: std::collections::HashSet<String>,
    /// Payloads loaded (`true`) or unloaded at these prims, asked for with a
    /// right-click: their Load USD operator's Payloads take it.
    pub payload_request: Option<(Vec<String>, bool)>,
    /// The collections listed, by their rows' keys: the name, and the row it
    /// stands for in a Prims Location list (what selecting it selects).
    collection_rows: std::collections::HashMap<String, (String, String)>,
    /// The collection row selected: its members are the selection.
    selected_collection: Option<String>,
}

/// A Scene Explorer's rows, for a tab listing another operator's scene than
/// the one at the display flag (`SceneHierarchy::rows_of`).
#[derive(Default)]
pub struct Rows {
    objects: Vec<SceneObject>,
    variant_prims: std::collections::HashMap<String, Vec<xms_scene::VariantSet>>,
    collection_rows: std::collections::HashMap<String, (String, String)>,
    unloaded: std::collections::HashSet<String>,
}

/// What the Scene Explorer and the Viewer look up in the selection, made once
/// at each change of it.
#[derive(Default)]
struct Chosen {
    /// The selected paths.
    set: std::collections::HashSet<String>,
    /// As prims, an instance (`/forest/trees[12]`) as its point instancer, in
    /// the selection's order.
    prims: Vec<String>,
    /// The prims above the selected ones.
    above: std::collections::HashSet<String>,
    revision: u64,
}

impl Chosen {
    /// Made from `paths`, a path selected twice kept once.
    fn of(paths: &mut Vec<String>, revision: u64) -> Self {
        let mut set = std::collections::HashSet::with_capacity(paths.len());
        paths.retain(|p| set.insert(p.clone()));
        let mut prims = vec![];
        let mut seen = std::collections::HashSet::new();
        let mut above = std::collections::HashSet::new();
        for p in paths.iter() {
            let prim = crate::core::instancing::instance_path(p).map_or(p.as_str(), |(i, _)| i);
            if seen.insert(prim) {
                prims.push(prim.to_string());
                above.extend(crate::core::properties::parents(p));
            }
        }
        Chosen {
            set,
            prims,
            above,
            revision,
        }
    }
}

/// How the Viewer draws geometry, as USD's `model:drawMode` has it: as it is,
/// as its bounding box, or as axes at its origin. (USD's `cards` are drawn as
/// bounds.)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub enum DrawMode {
    #[default]
    Default,
    Bounds,
    Origin,
}

impl DrawMode {
    pub const ALL: [DrawMode; 3] = [DrawMode::Default, DrawMode::Bounds, DrawMode::Origin];

    /// From `model:drawMode`'s token; `inherited` (or anything else) is none.
    pub fn from_token(t: &str) -> Option<DrawMode> {
        match t {
            "default" => Some(DrawMode::Default),
            "bounds" | "cards" => Some(DrawMode::Bounds),
            "origin" => Some(DrawMode::Origin),
            _ => None,
        }
    }

    pub fn token(self) -> &'static str {
        match self {
            DrawMode::Default => "default",
            DrawMode::Bounds => "bounds",
            DrawMode::Origin => "origin",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            DrawMode::Default => "Geometry",
            DrawMode::Bounds => "Bounding Box",
            DrawMode::Origin => "Origin",
        }
    }
}

impl SceneHierarchy {
    fn next_id(&mut self) -> SceneObjectId {
        let id = SceneObjectId(self.next_id);
        self.next_id += 1;
        id
    }

    /// Whether a prim of a composed stage is opened in the explorer.
    pub fn is_expanded(&self, path: &str) -> bool {
        self.expanded.get(path).copied().unwrap_or(false)
    }

    /// Whether a prim of a composed stage is drawn as geometry.
    pub fn shows_geometry(&self, path: &str) -> bool {
        self.geometry.contains(path)
    }

    /// Open or close a prim of a composed stage by its path.
    #[cfg(test)]
    pub fn set_expanded(&mut self, path: &str, open: bool) {
        self.expanded.insert(path.to_string(), open);
        for o in self.objects.iter_mut().filter(|o| o.key == path) {
            o.expanded = open;
        }
        self.display_revision += 1;
    }

    /// The first selected prim brought into view in the Scene Explorer: the
    /// rows above it opened, and its row scrolled to (`focus`).
    pub fn reveal_selected(&mut self) {
        let Some(path) = self.chosen.prims.first().cloned() else {
            return;
        };
        // An instance: under its instancer.
        let prim = crate::core::instancing::instance_path(&path)
            .map_or(path.as_str(), |(i, _)| i)
            .to_string();
        let mut above: Vec<String> = vec![];
        let mut at = String::new();
        for part in prim.split('/').filter(|p| !p.is_empty()) {
            if !at.is_empty() || prim.starts_with('/') {
                above.push(at.clone());
            }
            at = format!("{at}/{part}");
        }
        above.retain(|p| !p.is_empty());
        if path != prim {
            above.push(prim.clone());
        }
        let mut stage = false;
        for p in &above {
            self.expanded.insert(p.clone(), true);
            for o in self
                .objects
                .iter_mut()
                .filter(|o| o.key == *p || o.path.as_deref() == Some(p))
            {
                if !o.expanded {
                    o.expanded = true;
                    stage |= o.stage_path.is_some();
                }
            }
        }
        if stage {
            self.display_revision += 1;
        }
        self.focus = Some((path, 30));
    }

    /// Open or close a row. Opening a point instancer's Instances row lists
    /// them: the explorer is rebuilt.
    pub fn toggle_expanded(&mut self, id: SceneObjectId) {
        let Some(obj) = self.objects.iter_mut().find(|o| o.id == id) else {
            return;
        };
        obj.expanded = !obj.expanded;
        self.expanded.insert(obj.key.clone(), obj.expanded);
        if obj.stage_path.is_some() || obj.key.starts_with(INSTANCES_KEY) {
            self.display_revision += 1;
        }
    }

    /// The draw mode chosen in the explorer for a prim: on it, or on the
    /// nearest prim above it with one.
    pub fn draw_override(&self, path: &str) -> Option<DrawMode> {
        if self.draw_modes.is_empty() {
            return None;
        }
        let mut at = path;
        loop {
            if let Some(m) = self.draw_modes.get(at) {
                return Some(*m);
            }
            match at.rsplit_once('/') {
                Some((up, _)) if !up.is_empty() => at = up,
                _ => return None,
            }
        }
    }

    /// Choose how a prim and what is below it are drawn; `None`, as the scene
    /// says.
    pub fn set_draw_mode(&mut self, path: &str, mode: Option<DrawMode>) {
        match mode {
            Some(m) => {
                self.draw_modes.insert(path.to_string(), m);
            }
            None => {
                self.draw_modes.remove(path);
            }
        }
        self.display_revision += 1;
    }

    /// A row listing a collection: its name (what `%name` calls it).
    pub fn collection_of(&self, key: &str) -> Option<&str> {
        self.collection_rows.get(key).map(|(n, _)| n.as_str())
    }

    /// Whether a collection row is the one selected.
    pub fn is_collection_selected(&self, key: &str) -> bool {
        self.selected_collection.as_deref() == Some(key)
    }

    /// A click on a collection's row: its members are selected (the rows of
    /// the prims in it), the Viewer and the Primitive Inspector showing them.
    /// Clicked again, nothing.
    pub fn select_collection(&mut self, key: &str) {
        if self.is_collection_selected(key) {
            self.clear_selection();
            return;
        }
        let Some(members) = self.members(key) else {
            return;
        };
        self.selected_paths = members;
        self.anchor = None;
        self.selected_collection = Some(key.to_string());
        self.reselected();
    }

    /// The paths of the rows of a collection's members.
    fn members(&self, key: &str) -> Option<Vec<String>> {
        let (_, row) = self.collection_rows.get(key)?;
        let mut members: Vec<String> = vec![];
        for o in &self.objects {
            if let Some(p) = o.path.as_deref() {
                if crate::core::locations::names(row, p) && !members.iter().any(|m| m == p) {
                    members.push(p.to_string());
                }
            }
        }
        Some(members)
    }

    /// A row per collection of the scene, under the row of the prim holding
    /// it (rows from `from` on), with how many prims listed are in it.
    fn push_collections(&mut self, prims: &[Prim], from: usize) {
        let held = crate::core::collections::gather(prims);
        if held.is_empty() {
            return;
        }
        let mut rows = std::mem::take(&mut self.objects);
        let tail = rows.split_off(from.min(rows.len()));
        let mut extra: std::collections::HashMap<usize, Vec<SceneObject>> = Default::default();
        for h in &held {
            let Some(k) = tail.iter().position(|o| o.path.as_deref() == Some(h.holder.as_str())) else {
                continue;
            };
            let row = h.collection.row();
            let members = tail
                .iter()
                .filter(|o| {
                    o.path
                        .as_deref()
                        .is_some_and(|p| crate::core::locations::names(&row, p))
                })
                .count();
            let key = format!("collection:{}:{}", h.holder, h.collection.name);
            self.collection_rows
                .insert(key.clone(), (h.collection.name.clone(), row));
            let id = self.next_id();
            extra.entry(k).or_default().push(SceneObject {
                id,
                name: h.collection.name.clone(),
                icon: crate::icons::SELECTION_ALL,
                depth: tail[k].depth + 1,
                has_children: false,
                expanded: true,
                key,
                stage_path: None,
                path: None,
                type_name: format!("Collection · {}", thousands(members)),
            });
        }
        for (k, mut o) in tail.into_iter().enumerate() {
            let under = extra.remove(&k);
            if under.is_some() {
                o.has_children = true;
            }
            rows.push(o);
            rows.extend(under.into_iter().flatten());
        }
        self.objects = rows;
    }

    /// The variant sets of the prim at `path`; none for most prims.
    pub fn variant_sets(&self, path: &str) -> &[xms_scene::VariantSet] {
        self.variant_prims.get(path).map(|v| v.as_slice()).unwrap_or_default()
    }

    /// Whether the prim of this row is a payload not loaded.
    pub fn is_unloaded(&self, path: &str) -> bool {
        self.unloaded.contains(path)
    }

    /// The draw mode chosen on this very row, if any.
    pub fn draw_mode_set(&self, path: &str) -> Option<DrawMode> {
        self.draw_modes.get(path).copied()
    }

    /// The selected paths as prims: an instance (`/forest/trees[12]`) is its
    /// point instancer. For the Primitive Inspector and Prims Location tabs.
    pub fn selected_prim_paths(&self) -> Vec<String> {
        self.chosen.prims.clone()
    }

    /// `selected_prim_paths`, without a copy.
    pub fn selected_prims(&self) -> &[String] {
        &self.chosen.prims
    }

    /// Draw a prim of a composed stage as geometry, or as a box again.
    pub fn toggle_geometry(&mut self, path: &str) {
        if !self.geometry.remove(path) {
            self.geometry.insert(path.to_string());
        }
        self.display_revision += 1;
    }

    pub fn purpose_shown(&self, kind: PurposeKind) -> bool {
        match kind {
            PurposeKind::Guide => self.show_guide,
            PurposeKind::Proxy => !self.hide_proxy,
            PurposeKind::Render => self.show_render,
        }
    }

    pub fn set_purpose_shown(&mut self, kind: PurposeKind, on: bool) {
        if self.purpose_shown(kind) == on {
            return;
        }
        match kind {
            PurposeKind::Guide => self.show_guide = on,
            PurposeKind::Proxy => self.hide_proxy = !on,
            PurposeKind::Render => self.show_render = on,
        }
        self.display_revision += 1;
    }

    /// Whether the viewport draws a primitive of this purpose. Without a
    /// purpose it always is. Render geometry whose asset has a proxy gives way
    /// to the proxy while proxies are shown.
    pub fn draws_purpose(&self, purpose: Purpose) -> bool {
        match purpose {
            Purpose::Default => true,
            Purpose::Guide => self.show_guide,
            Purpose::Proxy => !self.hide_proxy,
            Purpose::Render { has_proxy } => self.show_render && !(has_proxy && !self.hide_proxy),
        }
    }

    /// Whether a primitive of this purpose is drawn as its box: render
    /// geometry without a proxy to stand in for it, while render is hidden.
    /// Nothing goes missing from the view, and its mesh need not be read.
    pub fn boxes_purpose(&self, purpose: Purpose) -> bool {
        purpose == Purpose::Render { has_proxy: false } && !self.show_render
    }

    pub fn set_show_all_geometry(&mut self, on: bool) {
        if self.show_all_geometry != on {
            self.show_all_geometry = on;
            self.display_revision += 1;
        }
    }

    /// One composed stage, as its hierarchy. A mesh is listed while its
    /// primitive is still coming in (Prune Primitives removes it); a group is
    /// listed while something below it is, or when it never held a mesh (a
    /// scope of materials, a camera rig). `listed` collects the mesh paths
    /// shown here.
    fn push_stage(
        &mut self,
        tree: &crate::usd_scene::StageTree,
        present: &std::collections::HashSet<&str>,
        listed: &mut std::collections::HashSet<String>,
    ) {
        let nodes = &tree.nodes;
        // Prims that become packed geometry: meshes, curves, points.
        let is_mesh = |i: usize| {
            matches!(
                nodes[i].type_name.as_str(),
                "Mesh" | "BasisCurves" | "NurbsCurves" | "HermiteCurves" | "Points"
            )
        };
        // A prim of the scene coming in: geometry, a point instancer, a camera.
        let here = |i: usize| present.contains(nodes[i].path.as_str());
        // Which prims hold meshes below them, and which hold prims still
        // present (geometry, or an instancer whose prototypes are not drawn).
        let (mut holds, mut holds_present) = (vec![false; nodes.len()], vec![false; nodes.len()]);
        let mut parents: Vec<usize> = vec![];
        for i in 0..nodes.len() {
            while parents.last().is_some_and(|&p| nodes[p].depth >= nodes[i].depth) {
                parents.pop();
            }
            let (mesh, now) = (is_mesh(i), here(i));
            for &p in &parents {
                holds[p] |= mesh;
                holds_present[p] |= now;
            }
            parents.push(i);
        }
        // A prim present is always listed here, and the groups above it: never
        // a second time below by its path.
        let shown: Vec<bool> = (0..nodes.len())
            .map(|i| here(i) || (!is_mesh(i) && (holds_present[i] || !holds[i])))
            .collect();
        let rows: Vec<usize> = (0..nodes.len()).filter(|&i| shown[i]).collect();
        for (k, &i) in rows.iter().enumerate() {
            let n = &nodes[i];
            let has_children = rows.get(k + 1).is_some_and(|&j| nodes[j].depth > n.depth);
            // Listed here, so not listed again by its path below: geometry,
            // and a point instancer (a primitive of its own).
            listed.insert(n.path.clone());
            let id = self.next_id();
            let expanded = self.is_expanded(&n.path);
            if !n.variants.is_empty() {
                self.variant_prims.insert(n.path.clone(), n.variants.clone());
            }
            if n.unloaded {
                self.unloaded.insert(n.path.clone());
            }
            self.objects.push(SceneObject {
                id,
                name: n.name.clone(),
                icon: stage_icon(n, has_children),
                depth: n.depth,
                has_children,
                expanded,
                key: n.path.clone(),
                stage_path: Some(n.path.clone()),
                path: Some(n.path.clone()),
                type_name: n.type_name.clone(),
            });
        }
    }

    /// Prims made in Imago (and those of no stage), as the tree of their paths:
    /// in the order their paths are first met, parents first.
    fn push_paths(&mut self, prims: &[&Prim], holds_geometry: &std::collections::HashSet<String>) {
        use std::collections::HashMap;
        let mut order: Vec<String> = vec![];
        let mut known: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut prim_at: HashMap<&str, &Prim> = HashMap::new();
        for &p in prims {
            let segs: Vec<&str> = p.path.trim_start_matches('/').split('/').collect();
            for n in 1..segs.len() {
                let up = format!("/{}", segs[..n].join("/"));
                if known.insert(up.clone()) {
                    order.push(up);
                }
            }
            if known.insert(p.path.clone()) {
                order.push(p.path.clone());
            }
            prim_at.insert(p.path.as_str(), p);
        }
        let parent = |path: &str| -> Option<String> {
            path.rsplit_once('/')
                .map(|(up, _)| up.to_string())
                .filter(|up| !up.is_empty() && known.contains(up))
        };
        let mut children: HashMap<Option<String>, Vec<&str>> = HashMap::new();
        for path in &order {
            children.entry(parent(path)).or_default().push(path.as_str());
        }
        let mut todo: Vec<&str> = children
            .get(&None)
            .map(|v| v.iter().rev().copied().collect())
            .unwrap_or_default();
        while let Some(path) = todo.pop() {
            let kids = children.get(&Some(path.to_string()));
            let has_children = kids.is_some_and(|k| !k.is_empty());
            let depth = path.trim_start_matches('/').split('/').count().max(1);
            let name = path
                .rsplit('/')
                .next()
                .filter(|n| !n.is_empty())
                .unwrap_or("mesh")
                .to_string();
            let id = self.next_id();
            match prim_at.get(path) {
                Some(prim) => {
                    let key = format!("seg:{path}");
                    let expanded = *self.expanded.get(&key).unwrap_or(&true);
                    self.objects.push(SceneObject {
                        id,
                        icon: if prim.shading.is_some() {
                            crate::icons::PALETTE
                        } else if prim.camera.is_some() {
                            crate::icons::VIDEO_CAMERA
                        } else if prim.light.is_some() {
                            crate::icons::LIGHTBULB
                        } else if prim.volume.is_some() {
                            crate::icons::CLOUD
                        } else if prim.instancing.is_some() {
                            crate::icons::SQUARES_FOUR
                        } else if let Some(r) = &prim.render {
                            render_icon(r.kind)
                        } else if prim.is_holder() {
                            prim_icon(&name, true)
                        } else {
                            prim_icon(&name, has_children)
                        },
                        name,
                        depth,
                        has_children,
                        expanded,
                        key,
                        stage_path: None,
                        path: Some(path.to_string()),
                        type_name: match prim.geo.as_ref().map(|g| &g.topology) {
                            _ if prim.instancing.is_some() => "PointInstancer".into(),
                            _ if prim.shading.is_some() => "Material".into(),
                            _ if prim.camera.is_some() => "Camera".into(),
                            _ if prim.light.is_some() => {
                                prim.light.as_ref().map(|l| l.kind.usd()).unwrap_or_default().into()
                            }
                            _ if prim.render.is_some() => {
                                prim.render.as_ref().map(|r| r.kind.usd()).unwrap_or_default().into()
                            }
                            _ if prim.volume.is_some() => "Volume".into(),
                            _ if prim.is_holder() => "Scope".into(),
                            Some(crate::core::geo::Topology::Curves { .. }) => "BasisCurves".into(),
                            Some(crate::core::geo::Topology::Points) => "Points".into(),
                            _ => "Mesh".into(),
                        },
                    });
                }
                None => {
                    let bare = path.trim_start_matches('/');
                    let key = format!("seg:{bare}");
                    let expanded = *self.expanded.get(&key).unwrap_or(&true);
                    self.objects.push(SceneObject {
                        id,
                        icon: prim_icon(&name, true),
                        name,
                        depth,
                        has_children,
                        expanded,
                        key,
                        stage_path: None,
                        path: Some(path.to_string()),
                        type_name: if holds_geometry.contains(bare) {
                            "Xform".into()
                        } else {
                            "Scope".into()
                        },
                    });
                }
            }
            if let Some(k) = kids {
                todo.extend(k.iter().rev().copied());
            }
        }
    }

    /// Under each point instancer's row, an Instances row (closed to start
    /// with) and, when it is open, a row per instance: `[12] pine`, its path
    /// `/forest/trees[12]`. Its count shows on the instancer's row. Rows are
    /// only made for an Instances row opened, so a hundred thousand instances
    /// cost nothing until asked for.
    fn push_instances(&mut self, prims: &[Prim]) {
        let instancers: std::collections::HashMap<&str, &Prim> = prims
            .iter()
            .filter(|p| p.instancing.is_some())
            .map(|p| (p.path.as_str(), p))
            .collect();
        if instancers.is_empty() {
            return;
        }
        let rows = std::mem::take(&mut self.objects);
        for mut row in rows {
            // A made instancer's Prototypes start closed: its prototypes'
            // hierarchy (a whole asset) is long, and they are seen at the
            // instances, not here.
            if row.stage_path.is_none()
                && !self.expanded.contains_key(&row.key)
                && row
                    .path
                    .as_deref()
                    .and_then(|p| p.strip_suffix("/Prototypes"))
                    .is_some_and(|i| instancers.contains_key(i))
            {
                row.expanded = false;
            }
            let inst = row.path.as_deref().and_then(|p| instancers.get(p)).copied();
            let Some(inst) = inst else {
                self.objects.push(row);
                continue;
            };
            let points = inst.geo.as_ref().map_or(0, |g| g.points().len());
            row.type_name = format!("PointInstancer · {}", thousands(points));
            if points == 0 {
                self.objects.push(row);
                continue;
            }
            row.has_children = true;
            let depth = row.depth;
            self.objects.push(row);
            let key = format!("{INSTANCES_KEY}{}", inst.path);
            let open = *self.expanded.get(&key).unwrap_or(&false);
            let id = self.next_id();
            self.objects.push(SceneObject {
                id,
                name: format!("Instances ({})", thousands(points)),
                icon: crate::icons::DOTS_NINE,
                depth: depth + 1,
                has_children: points > 0,
                expanded: open,
                key,
                stage_path: None,
                path: None,
                type_name: String::new(),
            });
            if !open {
                continue;
            }
            let geo = inst.geo.as_ref().expect("an instancer has points");
            let index = geo
                .attr(crate::core::geo::Context::Point, "protoIndex")
                .and_then(|a| a.column.ints());
            let protos = inst.instancing.as_ref().expect("an instancer");
            for i in 0..points {
                let k = index.and_then(|ix| ix.get(i)).copied().unwrap_or(0).max(0) as usize;
                let proto = protos.get(k).and_then(|p| p.rsplit('/').next()).unwrap_or("?");
                let id = self.next_id();
                self.objects.push(SceneObject {
                    id,
                    name: format!("[{i}] {proto}"),
                    icon: "·",
                    depth: depth + 2,
                    has_children: false,
                    expanded: true,
                    key: format!("instance:{}[{i}]", inst.path),
                    stage_path: None,
                    path: Some(crate::core::instancing::instance_name(&inst.path, i)),
                    type_name: "instance".into(),
                });
            }
        }
    }

    /// Rebuild from the scene at the view flag (or what reaches Output): the
    /// operator it is read from, its name and what it puts out. The rows are
    /// the scene's own tree, as USD has it: no row for the operator. Only a
    /// plain mesh, which has no path, is listed as one row by the operator's
    /// name. A selected row stays selected while its path is in the scene; once
    /// it is gone nothing is selected, and the Primitive Inspector shows the
    /// whole scene again.
    pub fn rebuild_scene(&mut self, scene: Option<(NodeId, String, EvalResult)>) {
        self.list(scene);
        // A selected path stays selected while it is in the scene.
        let present: std::collections::HashSet<&str> = self.objects.iter().filter_map(|o| o.path.as_deref()).collect();
        // An instance, while its instancer is (its row may be closed).
        let here = |p: &str| {
            present.contains(p) || crate::core::instancing::instance_path(p).is_some_and(|(i, _)| present.contains(i))
        };
        let kept: Vec<String> = self.selected_paths.iter().filter(|p| here(p)).cloned().collect();
        if self.anchor.as_deref().is_some_and(|a| !here(a)) {
            self.anchor = None;
        }
        // Only taken from: the same length, the same selection.
        let mut changed = kept.len() != self.selected_paths.len();
        self.selected_paths = kept;
        // A collection selected stays while it is listed, its members as
        // they are now.
        if let Some(k) = self.selected_collection.clone() {
            match self.members(&k) {
                Some(m) => {
                    changed |= m != self.selected_paths;
                    self.selected_paths = m;
                }
                None => self.selected_collection = None,
            }
        }
        if changed {
            self.reselected();
        }
    }

    /// The rows of `scene`, as its own tree: an operator's row on top only
    /// for a plain mesh or a material.
    fn list(&mut self, scene: Option<(NodeId, String, EvalResult)>) {
        let plain = matches!(scene, Some((_, _, EvalResult::Single(_) | EvalResult::Material(_))));
        self.rebuild(scene.into_iter().collect());
        if !plain && self.objects.first().is_some_and(|o| o.key.starts_with("node:")) {
            self.objects.remove(0);
            for o in self.objects.iter_mut() {
                o.depth = o.depth.saturating_sub(1);
            }
        }
    }

    /// The rows of another operator's scene than the one at the display flag,
    /// for a Scene Explorer tab following it (`swap_rows`), opened and closed
    /// as these are. The selection is not touched.
    pub fn rows_of(&self, scene: Option<(NodeId, String, EvalResult)>) -> Rows {
        let mut h = SceneHierarchy {
            expanded: self.expanded.clone(),
            ..Default::default()
        };
        h.list(scene);
        Rows {
            objects: h.objects,
            variant_prims: h.variant_prims,
            collection_rows: h.collection_rows,
            unloaded: h.unloaded,
        }
    }

    /// `rows` listed in place of these (and these kept in `rows`): a Scene
    /// Explorer tab following another operator, drawn. What is chosen in it
    /// (the selection, rows opened, draw modes) is the program's, by path.
    pub fn swap_rows(&mut self, rows: &mut Rows) {
        std::mem::swap(&mut self.objects, &mut rows.objects);
        std::mem::swap(&mut self.variant_prims, &mut rows.variant_prims);
        std::mem::swap(&mut self.collection_rows, &mut rows.collection_rows);
        std::mem::swap(&mut self.unloaded, &mut rows.unloaded);
        // Opened or closed in another tab listing the same prims.
        for o in self.objects.iter_mut() {
            if let Some(open) = self.expanded.get(&o.key) {
                o.expanded = *open;
            }
        }
    }

    /// The selected rows' paths: the parts of the scene the Primitive Inspector
    /// shows (all of it when none), and what "+ Add Location" adds.
    pub fn selected_paths(&self) -> &[String] {
        &self.selected_paths
    }

    /// The selected paths, to look up.
    pub fn selected_set(&self) -> &std::collections::HashSet<String> {
        &self.chosen.set
    }

    /// The prims above the selected ones: their rows are marked, closed.
    pub fn above_selected(&self) -> &std::collections::HashSet<String> {
        &self.chosen.above
    }

    /// Counts changes to the selection: what is drawn of it is made again
    /// when it moves.
    pub fn selection_revision(&self) -> u64 {
        self.chosen.revision
    }

    /// Whether a row is selected.
    pub fn is_selected(&self, path: Option<&str>) -> bool {
        path.is_some_and(|p| self.chosen.set.contains(p))
    }

    /// `path` added to the selection, unless it is in it.
    fn add_selected(&mut self, path: String) {
        if self.chosen.set.insert(path.clone()) {
            self.selected_paths.push(path);
        }
    }

    /// After any change to `selected_paths`: what is worked out from them.
    fn reselected(&mut self) {
        let revision = self.chosen.revision + 1;
        self.chosen = Chosen::of(&mut self.selected_paths, revision);
    }

    /// A click on a row with a path. Alone: that row only (clicked again,
    /// nothing). With Ctrl (Cmd on macOS): the row added or taken out. With
    /// Shift: every row with a path from the last one clicked to this one, as
    /// listed. `listed`: the paths of the rows in view, in order.
    pub fn click(&mut self, path: &str, toggle: bool, range: bool, listed: &[&str]) {
        self.selected_collection = None;
        if range {
            if let Some(a) = self.anchor.clone() {
                let (i, j) = (
                    listed.iter().position(|p| *p == a),
                    listed.iter().position(|p| *p == path),
                );
                if let (Some(i), Some(j)) = (i, j) {
                    let (lo, hi) = (i.min(j), i.max(j));
                    for p in &listed[lo..=hi] {
                        self.add_selected(p.to_string());
                    }
                    self.reselected();
                    return;
                }
            }
        }
        if toggle {
            if self.is_selected(Some(path)) {
                self.selected_paths.retain(|p| p != path);
            } else {
                self.selected_paths.push(path.to_string());
            }
        } else if self.selected_paths.len() == 1 && self.selected_paths[0] == path {
            self.selected_paths.clear();
        } else {
            self.selected_paths = vec![path.to_string()];
        }
        self.anchor = Some(path.to_string());
        self.reselected();
    }

    /// A box dragged in the Viewer over `paths`: they are the selection; with
    /// `add`, added to it; with `remove`, taken out of it.
    pub fn select_boxed(&mut self, paths: Vec<String>, add: bool, remove: bool) {
        self.selected_collection = None;
        if remove {
            let gone: std::collections::HashSet<&String> = paths.iter().collect();
            self.selected_paths.retain(|p| !gone.contains(p));
        } else if add {
            for p in paths {
                self.add_selected(p);
            }
        } else {
            self.selected_paths = paths;
        }
        self.anchor = self.selected_paths.last().cloned();
        self.reselected();
    }

    /// Select nothing: the Primitive Inspector shows the whole scene.
    pub fn clear_selection(&mut self) {
        self.selected_collection = None;
        self.selected_paths.clear();
        self.anchor = None;
        self.reselected();
    }

    /// Rebuild from the evaluated node graph results. Expansion is kept by each
    /// row's key, so it survives graph changes. Children are ALWAYS emitted —
    /// the UI handles hiding them.
    pub fn rebuild(&mut self, entries: Vec<(NodeId, String, EvalResult)>) {
        self.objects.clear();
        self.variant_prims.clear();
        self.unloaded.clear();
        self.collection_rows.clear();

        for (node_id, node_name, result) in entries {
            let node_key = format!("node:{}", node_id.0);
            let node_open = *self.expanded.get(&node_key).unwrap_or(&true);
            match result {
                EvalResult::Single(_) => {
                    let id = self.next_id();
                    self.objects.push(SceneObject {
                        id,
                        name: node_name.clone(),
                        icon: crate::icons::POLYGON,
                        depth: 0,
                        has_children: false,
                        expanded: true,
                        key: node_key,
                        stage_path: None,
                        path: None,
                        type_name: String::new(),
                    });
                }

                // A material on its own: one row, by its name.
                EvalResult::Material(m) => {
                    let id = self.next_id();
                    self.objects.push(SceneObject {
                        id,
                        name: m.name.clone(),
                        icon: crate::icons::PALETTE,
                        depth: 0,
                        has_children: false,
                        expanded: true,
                        key: node_key,
                        stage_path: None,
                        path: None,
                        type_name: "Material".into(),
                    });
                }

                // An image on its own: one row, its size.
                EvalResult::Image(img, _) => {
                    let id = self.next_id();
                    self.objects.push(SceneObject {
                        id,
                        name: format!("{node_name}: {} × {}", img.width, img.height),
                        icon: crate::icons::IMAGE,
                        depth: 0,
                        has_children: false,
                        expanded: true,
                        key: node_key,
                        stage_path: None,
                        path: None,
                        type_name: "Image".into(),
                    });
                }

                EvalResult::Anim(anim) => {
                    // Skeleton: one row per joint, indented by hierarchy depth.
                    let id = self.next_id();
                    self.objects.push(SceneObject {
                        id,
                        name: node_name.clone(),
                        icon: crate::icons::FILM_STRIP,
                        depth: 0,
                        has_children: !anim.joints.is_empty(),
                        expanded: node_open,
                        key: node_key,
                        stage_path: None,
                        path: None,
                        type_name: String::new(),
                    });
                    let depths = anim.joint_depths();
                    let mut is_parent = vec![false; anim.joints.len()];
                    for j in &anim.joints {
                        if let Some(p) = j.parent {
                            is_parent[p] = true;
                        }
                    }
                    // Depth-first order so children sit under their parent.
                    let mut kids: Vec<Vec<usize>> = vec![vec![]; anim.joints.len()];
                    let mut todo: Vec<usize> = vec![];
                    for (i, j) in anim.joints.iter().enumerate().rev() {
                        match j.parent {
                            Some(p) => kids[p].push(i),
                            None => todo.push(i),
                        }
                    }
                    while let Some(i) = todo.pop() {
                        let name = anim.joints[i].name.clone();
                        let key = format!("joint:{}:{name}", node_id.0);
                        let exp = *self.expanded.get(&key).unwrap_or(&true);
                        let id = self.next_id();
                        self.objects.push(SceneObject {
                            id,
                            name,
                            // Not icons: the Scene Explorer draws a dot for each.
                            icon: if is_parent[i] { "●" } else { "○" },
                            depth: depths[i] + 1,
                            has_children: is_parent[i],
                            expanded: exp,
                            key,
                            stage_path: None,
                            path: None,
                            type_name: String::new(),
                        });
                        todo.extend(kids[i].iter().copied());
                    }
                }

                EvalResult::Named(prims) => {
                    // Variant sets made in Imago (Variant, Create).
                    for m in crate::core::variant::made_sets(&prims) {
                        self.variant_prims
                            .entry(m.0.location.clone())
                            .or_default()
                            .push(m.0.listed());
                    }
                    let group_id = self.next_id();
                    self.objects.push(SceneObject {
                        id: group_id,
                        name: node_name.clone(),
                        icon: crate::icons::FOLDER_SIMPLE,
                        depth: 0,
                        has_children: !prims.is_empty(),
                        expanded: node_open,
                        key: node_key,
                        stage_path: None,
                        path: None,
                        type_name: String::new(),
                    });

                    // Primitives from a composed stage are listed in the stage's
                    // own hierarchy, with its groups, materials, cameras and
                    // lights. Each stage once, however many primitives share it.
                    let present: std::collections::HashSet<&str> = prims.iter().map(|p| p.path.as_str()).collect();
                    let mut stages: Vec<&std::sync::Arc<crate::usd_scene::StageTree>> = vec![];
                    for p in &prims {
                        if let Some(tree) = &p.stage {
                            if !tree.nodes.is_empty() && !stages.iter().any(|s| std::sync::Arc::ptr_eq(s, tree)) {
                                stages.push(tree);
                            }
                        }
                    }
                    let mut listed: std::collections::HashSet<String> = std::collections::HashSet::new();
                    for tree in stages {
                        self.push_stage(tree, &present, &mut listed);
                    }

                    // Everything else as the tree of its paths: each prim at its
                    // path, the groups above it once, a prim with prims below
                    // it (a point instancer and its prototypes) their parent.
                    // Groups with geometry below them are Xforms; those with
                    // materials or render prims alone (the Material Library
                    // Location, /Render) Scopes.
                    let holds_geometry: std::collections::HashSet<String> = prims
                        .iter()
                        .filter(|p| p.shading.is_none() && p.render.is_none() && !p.is_holder())
                        .flat_map(|p| {
                            let segs: Vec<&str> = p.path.trim_start_matches('/').split('/').collect();
                            (1..segs.len()).map(move |n| segs[..n].join("/")).collect::<Vec<_>>()
                        })
                        .collect();
                    let rest: Vec<&Prim> = prims.iter().filter(|p| !listed.contains(&p.path)).collect();
                    self.push_paths(&rest, &holds_geometry);
                    // Point instancers: their instances under them, listed
                    // when asked.
                    self.push_instances(&prims);
                    // One tree: a path several stages (or a stage and Imago)
                    // have is one row, what each has below it under it.
                    let at = self.objects.iter().position(|o| o.id == group_id).map_or(0, |k| k + 1);
                    let rows = self.objects.split_off(at);
                    self.objects.extend(merged(rows));
                    // Collections, under the prims holding them.
                    self.push_collections(&prims, at);
                    // The RenderSettings prim a render of this scene uses.
                    if let Some(used) = crate::core::render::layer_settings(&prims) {
                        if let Some(row) = self
                            .objects
                            .iter_mut()
                            .find(|o| o.path.as_deref() == Some(used.as_str()))
                        {
                            row.type_name.push_str(" · rendered");
                        }
                    }
                }
            }
        }
    }
}
/// Rows listed source by source (each stage's hierarchy, then the prims of
/// none), depth first, as one tree: rows of the same path become one, in the
/// order first met, with what each had below it under it; rows with no path
/// (a point instancer's Instances row and its instances) stay under the row
/// they were listed under. Where two rows of one path differ, the first one
/// from a stage gives the type, icon and stage path (what the Viewer draws it
/// by); a group's Scope gives way to an Xform.
fn merged(rows: Vec<SceneObject>) -> Vec<SceneObject> {
    struct Node {
        row: SceneObject,
        kids: Vec<usize>,
    }
    let mut nodes: Vec<Node> = Vec::with_capacity(rows.len());
    let mut roots: Vec<usize> = vec![];
    let mut by_path: std::collections::HashMap<String, usize> = Default::default();
    // The rows above the one being placed: their listed depth, their node.
    let mut stack: Vec<(usize, usize)> = vec![];
    for row in rows {
        while stack.last().is_some_and(|&(d, _)| d >= row.depth) {
            stack.pop();
        }
        let depth = row.depth;
        let parent = stack.last().map(|&(_, n)| n);
        let found = row.path.as_ref().and_then(|p| by_path.get(p)).copied();
        let k = match found {
            Some(k) => {
                let have = &mut nodes[k].row;
                let take_stage = have.stage_path.is_none() && row.stage_path.is_some();
                if take_stage || (have.type_name.is_empty() && !row.type_name.is_empty()) {
                    have.type_name = row.type_name.clone();
                    have.icon = row.icon;
                }
                if take_stage {
                    have.stage_path = row.stage_path.clone();
                }
                if have.type_name == "Scope" && row.type_name == "Xform" {
                    have.type_name = row.type_name.clone();
                }
                have.has_children |= row.has_children;
                k
            }
            None => {
                let k = nodes.len();
                if let Some(p) = &row.path {
                    by_path.insert(p.clone(), k);
                }
                nodes.push(Node { row, kids: vec![] });
                match parent {
                    Some(up) => nodes[up].kids.push(k),
                    None => roots.push(k),
                }
                k
            }
        };
        stack.push((depth, k));
    }
    // Depth first, each row's depth that of its place in the one tree (a
    // root prim's is 1).
    let (rows, kids): (Vec<SceneObject>, Vec<Vec<usize>>) = nodes.into_iter().map(|n| (n.row, n.kids)).unzip();
    let mut rows: Vec<Option<SceneObject>> = rows.into_iter().map(Some).collect();
    let mut out = Vec::with_capacity(rows.len());
    let mut todo: Vec<(usize, usize)> = roots.iter().rev().map(|&k| (k, 1)).collect();
    while let Some((k, depth)) = todo.pop() {
        let Some(mut row) = rows[k].take() else { continue };
        row.depth = depth;
        row.has_children |= !kids[k].is_empty();
        out.push(row);
        todo.extend(kids[k].iter().rev().map(|&c| (c, depth + 1)));
    }
    out
}

/// The key of a point instancer's Instances row, before its path.
const INSTANCES_KEY: &str = "instances:";

/// A count with thousands marked: 12,000.
fn thousands(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A render prim's icon in the Scene Explorer.
fn render_icon(kind: crate::core::render::RenderKind) -> &'static str {
    use crate::core::render::RenderKind;
    match kind {
        RenderKind::Settings => crate::icons::SLIDERS_HORIZONTAL,
        RenderKind::Product => crate::icons::IMAGE,
        RenderKind::Var => crate::icons::ROWS,
    }
}

fn yes() -> bool {
    true
}

fn one_tile() -> u32 {
    1
}

#[cfg(test)]
mod explorer_tests {
    use super::*;
    use crate::core::geo::{Attr, Column, Context, Geo, Role};

    /// A tab listing another operator's scene: its rows swapped in while it
    /// is drawn, and back; the selection and rows opened shared, by path.
    #[test]
    fn a_tab_lists_another_operators_rows_and_shares_the_rest() {
        let scene = |names: &[&str]| {
            let prims = names
                .iter()
                .map(|n| Prim::new(n.to_string(), MeshData::default()))
                .collect();
            Some((NodeId(0), "Op".to_string(), EvalResult::Named(prims)))
        };
        let paths = |h: &SceneHierarchy| h.objects.iter().filter_map(|o| o.path.clone()).collect::<Vec<_>>();
        let mut h = SceneHierarchy::default();
        h.rebuild_scene(scene(&["/a", "/set/b"]));
        let shown = paths(&h);
        let mut other = h.rows_of(scene(&["/set/c"]));
        h.click("/a", false, false, &[]);
        h.swap_rows(&mut other);
        assert_eq!(paths(&h), vec!["/set".to_string(), "/set/c".to_string()]);
        // Closed here: closed wherever /set is listed.
        let set = h.objects.iter().find(|o| o.path.as_deref() == Some("/set")).unwrap().id;
        let open = h.objects.iter().find(|o| o.id == set).unwrap().expanded;
        h.toggle_expanded(set);
        assert_eq!(
            h.selected_paths(),
            &["/a".to_string()],
            "the selection is the program's"
        );
        h.swap_rows(&mut other);
        assert_eq!(paths(&h), shown, "the program's rows back");
        let set_row = h.objects.iter().find(|o| o.path.as_deref() == Some("/set")).unwrap();
        assert_eq!(set_row.expanded, !open);
    }

    /// A point instancer and its prototype under it: one row each, the
    /// prototype under the instancer (not a second row of its name), and its
    /// instances under an Instances row, listed once that is opened.
    #[test]
    fn an_instancer_is_one_row_with_its_prototypes_and_instances_under_it() {
        let mut geo = Geo::from_points(vec![[0.0; 3], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]]);
        geo.set(
            Context::Point,
            "protoIndex",
            Attr::new(Column::Int(std::sync::Arc::new(vec![0, 0, 0])), Role::None),
        );
        let geo = std::sync::Arc::new(geo);
        let inst = Prim {
            geo: Some(geo.clone()),
            instancing: Some(std::sync::Arc::new(vec!["/root/trees/Prototypes/cube".into()])),
            ..Prim::new("/root/trees".into(), geo.to_mesh())
        };
        let proto = Prim::new("/root/trees/Prototypes/cube".into(), MeshData::default());
        let sphere = Prim::new("/sphere".into(), MeshData::default());
        let mut h = SceneHierarchy::default();
        let scene = || {
            Some((
                NodeId(0),
                "ICE".to_string(),
                EvalResult::Named(vec![sphere.clone(), inst.clone(), proto.clone()]),
            ))
        };
        h.rebuild_scene(scene());
        let rows = |h: &SceneHierarchy| {
            h.objects
                .iter()
                .map(|o| (o.depth, o.name.clone(), o.type_name.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            rows(&h),
            vec![
                (0, "sphere".into(), "Mesh".into()),
                (0, "root".into(), "Xform".into()),
                (1, "trees".into(), "PointInstancer · 3".into()),
                (2, "Instances (3)".into(), String::new()),
                (2, "Prototypes".into(), "Xform".into()),
                (3, "cube".into(), "Mesh".into()),
            ]
        );
        assert!(
            !h.objects.iter().find(|o| o.name == "Prototypes").unwrap().expanded,
            "the prototypes start closed"
        );
        let open = h.objects.iter().find(|o| o.name.starts_with("Instances")).unwrap().id;
        h.toggle_expanded(open);
        h.rebuild_scene(scene());
        let instance = h
            .objects
            .iter()
            .find(|o| o.name == "[2] cube")
            .expect("its instances, listed");
        assert_eq!(instance.path.as_deref(), Some("/root/trees[2]"));
        // Selected, an instance is its instancer for the Inspector.
        h.click("/root/trees[2]", false, false, &[]);
        assert_eq!(h.selected_prim_paths(), vec!["/root/trees".to_string()]);
    }

    /// Two stages with a group of the same path, and a prim made in Imago
    /// under a group a stage has: one row for each path, what each has below
    /// it under it. The RenderSettings rendered is marked.
    #[test]
    fn prims_of_several_stages_under_one_path_are_one_tree() {
        use crate::usd_scene::{StageNode, StageTree};
        let node = |path: &str, ty: &str| StageNode {
            path: path.into(),
            name: path.rsplit('/').next().unwrap().into(),
            type_name: ty.into(),
            depth: path.matches('/').count(),
            ..Default::default()
        };
        let tree = |nodes: Vec<StageNode>| {
            std::sync::Arc::new(StageTree {
                nodes,
                ..Default::default()
            })
        };
        let fur = tree(vec![
            node("/ASSET", "Xform"),
            node("/ASSET/geo", "Xform"),
            node("/ASSET/geo/fur", "Mesh"),
        ]);
        let sonic = tree(vec![
            node("/ASSET", "Xform"),
            node("/ASSET/geo", "Scope"),
            node("/ASSET/geo/sonic", "Mesh"),
            node("/Render", "Scope"),
            node("/Render/rendersettings", "RenderSettings"),
        ]);
        let staged = |path: &str, t: &std::sync::Arc<StageTree>| Prim {
            stage: Some(t.clone()),
            ..Prim::new(path.into(), MeshData::default())
        };
        let settings = Prim {
            render: Some(std::sync::Arc::new(crate::core::render::RenderPrim::new(
                crate::core::render::RenderKind::Settings,
            ))),
            ..Prim::new("/Render/Settings".into(), MeshData::default())
        };
        let mut h = SceneHierarchy::default();
        h.rebuild_scene(Some((
            NodeId(0),
            "Merge".into(),
            EvalResult::Named(vec![
                staged("/ASSET/geo/fur", &fur),
                staged("/ASSET/geo/sonic", &sonic),
                settings,
            ]),
        )));
        let rows: Vec<(usize, &str, &str)> = h
            .objects
            .iter()
            .map(|o| (o.depth, o.name.as_str(), o.type_name.as_str()))
            .collect();
        assert_eq!(
            rows,
            vec![
                (0, "ASSET", "Xform"),
                (1, "geo", "Xform"),
                (2, "fur", "Mesh"),
                (2, "sonic", "Mesh"),
                (0, "Render", "Scope"),
                (1, "rendersettings", "RenderSettings"),
                (1, "Settings", "RenderSettings · rendered"),
            ]
        );
    }

    #[test]
    fn a_draw_mode_chosen_on_a_group_reaches_below_it() {
        let mut h = SceneHierarchy::default();
        h.set_draw_mode("/root/trees", Some(DrawMode::Bounds));
        assert_eq!(h.draw_override("/root/trees/Prototypes/cube"), Some(DrawMode::Bounds));
        assert_eq!(h.draw_override("/root/other"), None);
        h.set_draw_mode("/root/trees", None);
        assert_eq!(h.draw_override("/root/trees/Prototypes/cube"), None);
    }
}

#[cfg(test)]
mod purpose_tests {
    use super::*;

    #[test]
    fn the_purpose_toggles_decide_what_is_drawn() {
        let mut h = SceneHierarchy::default();
        let (render, paired, proxy, guide) = (
            Purpose::Render { has_proxy: false },
            Purpose::Render { has_proxy: true },
            Purpose::Proxy,
            Purpose::Guide,
        );
        // Defaults: guide off, proxy on, render off; unpurposed drawn. A
        // render mesh without a proxy is its box, one with a proxy gives way.
        assert!(h.draws_purpose(Purpose::Default) && h.draws_purpose(proxy));
        assert!(!h.draws_purpose(render) && h.boxes_purpose(render));
        assert!(!h.draws_purpose(paired) && !h.boxes_purpose(paired) && !h.draws_purpose(guide));
        assert!(!h.boxes_purpose(Purpose::Default) && !h.boxes_purpose(proxy));
        // Render on: drawn, a proxied one still giving way to its proxy.
        h.set_purpose_shown(PurposeKind::Render, true);
        assert!(h.draws_purpose(render) && !h.boxes_purpose(render) && !h.draws_purpose(paired));
        // Proxy off: the render mesh comes back.
        h.set_purpose_shown(PurposeKind::Proxy, false);
        assert!(h.draws_purpose(paired) && !h.draws_purpose(proxy));
        // Both off: nothing of the asset; unpurposed still drawn.
        h.set_purpose_shown(PurposeKind::Render, false);
        assert!(!h.draws_purpose(paired) && !h.boxes_purpose(paired) && h.draws_purpose(Purpose::Default));
        h.set_purpose_shown(PurposeKind::Guide, true);
        assert!(h.draws_purpose(guide));
    }
}

#[cfg(test)]
mod location_tests {
    use super::*;

    #[test]
    fn a_primitive_location_becomes_a_usd_path() {
        assert_eq!(prim_location("/cube", "/x"), "/cube");
        assert_eq!(prim_location("root/asset/cube1/", "/x"), "/root/asset/cube1");
        assert_eq!(prim_location(" /set//props/ my box ", "/x"), "/set/props/my_box");
        assert_eq!(prim_location("/2nd/box-a", "/x"), "/_2nd/box_a");
        assert_eq!(prim_location("", "/cube"), "/cube");
        assert_eq!(prim_location("///", "/cube"), "/cube");
    }

    #[test]
    fn the_scene_explorer_lists_every_parent_on_the_path() {
        let mut h = SceneHierarchy::default();
        let cube = Prim::new("/root/asset/cube1".into(), MeshData::default());
        h.rebuild(vec![(NodeId(1), "Cube".into(), EvalResult::Named(vec![cube]))]);
        let rows: Vec<(&str, usize)> = h.objects.iter().map(|o| (o.name.as_str(), o.depth)).collect();
        assert_eq!(rows, vec![("Cube", 0), ("root", 1), ("asset", 2), ("cube1", 3)]);
        assert_eq!(h.objects[3].path.as_deref(), Some("/root/asset/cube1"));
    }

    #[test]
    fn the_scene_explorer_lists_the_scene_not_the_operator() {
        let mut h = SceneHierarchy::default();
        let prims = |paths: &[&str]| {
            EvalResult::Named(
                paths
                    .iter()
                    .map(|p| Prim::new(p.to_string(), MeshData::default()))
                    .collect(),
            )
        };
        h.rebuild_scene(Some((
            NodeId(4),
            "Merge".into(),
            prims(&["/root/asset/cube1", "/sphere"]),
        )));
        let rows: Vec<(&str, usize)> = h.objects.iter().map(|o| (o.name.as_str(), o.depth)).collect();
        assert_eq!(rows, vec![("root", 0), ("asset", 1), ("cube1", 2), ("sphere", 0)]);
        assert_eq!(
            h.objects[1].path.as_deref(),
            Some("/root/asset"),
            "a group row has its path too"
        );

        // A selection stays while its path is in the scene, and goes with it.
        h.click("/sphere", false, false, &[]);
        h.click("/root/asset/cube1", true, false, &[]);
        h.rebuild_scene(Some((
            NodeId(4),
            "Merge".into(),
            prims(&["/root/asset/cube1", "/sphere"]),
        )));
        assert_eq!(
            h.selected_paths(),
            &["/sphere".to_string(), "/root/asset/cube1".to_string()]
        );
        h.rebuild_scene(Some((NodeId(4), "Merge".into(), prims(&["/root/asset/cube1"]))));
        assert_eq!(h.selected_paths(), &["/root/asset/cube1".to_string()]);

        // A plain mesh has no tree: one row, by the operator's name.
        h.rebuild_scene(Some((
            NodeId(5),
            "Unpack".into(),
            EvalResult::Single(MeshData::default()),
        )));
        assert_eq!(
            h.objects.iter().map(|o| o.name.as_str()).collect::<Vec<_>>(),
            vec!["Unpack"]
        );
        // No scene at all: no rows.
        h.rebuild_scene(None);
        assert!(h.objects.is_empty());
    }

    /// A point instancer whose prototype meshes are not drawn (the file
    /// deactivates them) is still in the scene: listed in the stage's tree,
    /// with the groups above it, and not a second time by its path.
    #[test]
    fn a_present_prim_is_listed_once_in_its_stage() {
        use crate::usd_scene::{StageNode, StageTree};
        let node = |path: &str, ty: &str, depth: usize| StageNode {
            path: path.into(),
            name: path.rsplit('/').next().unwrap().into(),
            type_name: ty.into(),
            depth,
            ..Default::default()
        };
        let tree = std::sync::Arc::new(StageTree {
            nodes: vec![
                node("/island", "Xform", 1),
                node("/island/geo", "Xform", 2),
                node("/island/geo/inst", "PointInstancer", 3),
                node("/island/geo/inst/protos", "Scope", 4),
                node("/island/geo/inst/protos/leaf", "Mesh", 5),
            ],
            ..Default::default()
        });
        let inst = Prim {
            stage: Some(tree),
            instancing: Some(std::sync::Arc::new(vec!["/island/geo/inst/protos/leaf".into()])),
            ..Prim::new("/island/geo/inst".into(), MeshData::default())
        };
        let mut h = SceneHierarchy::default();
        h.rebuild_scene(Some((NodeId(1), "Load".into(), EvalResult::Named(vec![inst]))));
        let rows: Vec<(&str, usize)> = h.objects.iter().map(|o| (o.name.as_str(), o.depth)).collect();
        assert_eq!(
            rows,
            vec![("island", 0), ("geo", 1), ("inst", 2)],
            "once, in the stage's tree"
        );
    }

    #[test]
    fn rows_are_selected_one_toggled_or_a_range() {
        let mut h = SceneHierarchy::default();
        let listed = ["/a", "/b", "/c", "/d"];
        h.click("/b", false, false, &listed);
        assert_eq!(h.selected_paths(), &["/b".to_string()]);
        h.click("/d", false, true, &listed);
        assert_eq!(h.selected_paths().len(), 3, "Shift: /b to /d");
        h.click("/c", true, false, &listed);
        assert_eq!(
            h.selected_paths(),
            &["/b".to_string(), "/d".to_string()],
            "Ctrl takes one out"
        );
        h.click("/a", false, false, &listed);
        assert_eq!(h.selected_paths(), &["/a".to_string()], "a plain click: that one only");
        h.click("/a", false, false, &listed);
        assert!(h.selected_paths().is_empty(), "clicked again: nothing");
    }

    #[test]
    fn a_box_selects_adds_or_takes_away() {
        let mut h = SceneHierarchy::default();
        let paths = |ps: &[&str]| ps.iter().map(|p| p.to_string()).collect::<Vec<_>>();
        h.select_boxed(paths(&["/a", "/b"]), false, false);
        assert_eq!(h.selected_paths(), paths(&["/a", "/b"]));
        h.select_boxed(paths(&["/b", "/c"]), true, false);
        assert_eq!(h.selected_paths(), paths(&["/a", "/b", "/c"]), "Ctrl: added, once");
        h.select_boxed(paths(&["/a", "/c"]), false, true);
        assert_eq!(h.selected_paths(), paths(&["/b"]), "Shift: taken away");
        h.select_boxed(vec![], false, false);
        assert!(h.selected_paths().is_empty(), "a box over nothing: nothing");
    }

    /// What is looked up in the selection follows it: its paths once each,
    /// its prims, the prims above them, and a count of its changes.
    #[test]
    fn the_selection_is_looked_up_as_it_changes() {
        let mut h = SceneHierarchy::default();
        let paths = |ps: &[&str]| ps.iter().map(|p| p.to_string()).collect::<Vec<_>>();
        let before = h.selection_revision();
        h.select_boxed(
            paths(&["/set/trees[1]", "/set/trees[2]", "/set/trees[1]", "/set/rock"]),
            false,
            false,
        );
        assert_eq!(
            h.selected_paths(),
            paths(&["/set/trees[1]", "/set/trees[2]", "/set/rock"])
        );
        assert!(h.is_selected(Some("/set/trees[2]")) && !h.is_selected(Some("/set/trees")));
        assert_eq!(h.selected_prim_paths(), paths(&["/set/trees", "/set/rock"]));
        assert!(h.above_selected().contains("/set") && !h.above_selected().contains("/set/trees"));
        assert!(h.selection_revision() > before);
        h.click("/set/rock", true, false, &[]);
        assert!(!h.is_selected(Some("/set/rock")), "Ctrl+click: taken out");
        assert_eq!(h.selected_prim_paths(), paths(&["/set/trees"]));
        h.clear_selection();
        assert!(h.selected_set().is_empty() && h.above_selected().is_empty());
    }
}

fn collection_location() -> String {
    crate::core::collections::DEFAULT_LOCATION.into()
}

fn point_context() -> crate::core::geo::Context {
    crate::core::geo::Context::Point
}

/// Normals' cusp angle to start with: Houdini's.
fn default_cusp() -> f32 {
    60.0
}

#[cfg(test)]
mod xform_tests {
    use super::*;

    /// A Camera and a Light saved before the Transform group read as they
    /// were: their translate and rotate kept, turned as they turned then;
    /// saved again, the same names, so their keys still find them. A Cube
    /// saved before has no transform: it is where it was.
    #[test]
    fn saves_from_before_read_as_they_were() {
        let old = r#"{"Camera":{"location":"/cam","translate":[1.0,2.0,3.0],"rotate":[10.0,20.0,30.0]}}"#;
        let n: NodeType = serde_json::from_str(old).unwrap();
        let (x, scales) = n.xform().unwrap();
        assert!(!scales);
        assert_eq!(
            (x.translate, x.rotate, x.scale),
            ([1.0, 2.0, 3.0], [10.0, 20.0, 30.0], [1.0; 3])
        );
        let before = crate::node_graph::nodes::transform_matrix(
            Vec3::new(1.0, 2.0, 3.0),
            Vec3::new(10f32.to_radians(), 20f32.to_radians(), 30f32.to_radians()),
            Vec3::ONE,
        );
        assert!(x.matrix().abs_diff_eq(before, 1e-5), "turned as before");
        let saved = serde_json::to_value(&n).unwrap();
        assert_eq!(saved["Camera"]["translate"][0], 1.0, "flattened: translate/0 as before");
        assert_eq!(saved["Camera"]["rotate"][2], 30.0);

        let n: NodeType = serde_json::from_str(r#"{"CreateCube":{"size":1.0,"location":"/cube"}}"#).unwrap();
        assert!(n.xform().unwrap().0.matrix().abs_diff_eq(glam::Mat4::IDENTITY, 1e-6));
        // A new one turns in USD's rotateXYZ order.
        assert_eq!(NodeType::cube(1.0).xform().unwrap().0.order, RotationOrder::XYZ);
    }

    /// Moving the pivot leaves the prim where it was.
    #[test]
    fn a_pivot_moved_keeps_the_prim_in_place() {
        let mut x = Xform::at([1.0, 2.0, 3.0], [10.0, 40.0, -20.0]);
        x.scale = [2.0, 1.0, 0.5];
        let before = x.matrix();
        x.set_pivot([0.0, -0.5, 0.0]);
        assert_eq!(x.pivot, [0.0, -0.5, 0.0]);
        assert!(x.matrix().abs_diff_eq(before, 1e-4));
    }

    /// Typing a place sets the values that give it, the pivot kept.
    #[test]
    fn a_matrix_set_gives_itself_back() {
        let mut x = Xform {
            pivot: [0.5, 1.0, 0.0],
            order: RotationOrder::YZX,
            ..Xform::at([1.0, 2.0, 3.0], [10.0, 40.0, -20.0])
        };
        x.scale = [2.0, 1.0, 0.5];
        let want = x.matrix();
        let mut y = Xform {
            pivot: x.pivot,
            order: x.order,
            ..Default::default()
        };
        y.set_matrix(want);
        assert!(y.matrix().abs_diff_eq(want, 1e-4), "{y:?}");
        for k in 0..3 {
            assert!((y.rotate[k] - x.rotate[k]).abs() < 1e-3 && (y.translate[k] - x.translate[k]).abs() < 1e-4);
        }
    }
}
