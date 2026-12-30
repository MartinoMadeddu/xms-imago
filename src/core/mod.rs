//! Core data structures for geometry representation.
//!
//! This module provides the foundation for attribute-based geometry processing.
//! All types here are pure data containers with no procedural logic.

pub mod anim;
pub mod anim_tools;
/// Delete Attribute and Rename Attribute: primvars taken away or renamed.
pub mod attribute_edit;
/// Cameras: a UsdGeomCamera's values, looked through by the Viewer.
pub mod camera;
/// Collections: named sets of prims (USD's CollectionAPI), taken by `%name`.
pub mod collections;
/// Command lines run on the system (Render Command): tokens, running in the
/// background, output and progress.
pub mod command;
pub mod draw_curves;
pub mod edit_primitive;
pub mod groom;
pub mod groom_clump;
pub mod groom_collide;
pub mod groom_fx;
pub mod groom_ice;
pub mod groom_mask;
pub mod groom_session;
pub mod groom_stack;
pub mod human;
pub mod human_ik;
/// Image files for Load Image: sequences, reading, colour spaces.
pub mod image_file;
/// Image operators' work: merge, colour correct, shuffle, crop, resize, blur.
pub mod image_ops;
/// Point instancers: their prototypes' copies made from their points.
pub mod instancing;
pub mod interactive_edit_session;
/// Keys on parameters: animation curves.
pub mod keys;
/// Lights: UsdLux's types and values, from `assets/usdlux.json`.
pub mod light;
/// Light linking: what each light lights and shadows (lightLink, shadowLink).
pub mod light_link;
/// Primitive Locations: the paths an operator works on.
pub mod locations;
pub mod manip;
/// Materials: a UsdPreviewSurface, as the Material operator makes it.
pub mod material;
pub mod paint;
pub mod pattern;
pub mod poly;
pub mod poly_ops;
/// Properties: the values a prim holds beyond its geometry, and how they are
/// inherited below it.
pub mod properties;
/// Hands and feet sent where another clip has them; the human pass on its own.
pub mod reach;
pub mod rename;
/// Rendering: the UsdRender prims (RenderSettings, RenderProduct, RenderVar)
/// the render operators make, and renderer definitions.
pub mod render;
/// Renderer definitions: built in, then yours; and whether each renderer is
/// on this machine.
pub mod renderers;
pub mod reparent;
pub mod sequences;
/// Set Attribute: one value per primitive, set by the scene graph.
pub mod set_attribute;
/// Skin weights kept on the geometry by joint name; Capture and Skin.
pub mod skin;
pub mod uv;
/// Variant: choosing variants of a stage's variant sets, by composing it again.
pub mod variant;
/// Variables in paths and command lines: `$GDIR`, `$F4`…
pub mod vars;
/// Volumes: OpenVDB files as USD `Volume`s, their grids as fields.
pub mod volume;
pub mod wrap;
pub mod xform;
/// The geometry model of packed primitives, the nodes and ICE: typed attribute
/// columns per context.
pub use xms_geo as geo;
/// Normals and Tangents made from the geometry.
pub mod frames;
pub mod gather;
/// `Geo` to and from `MeshData`.
pub mod geo_mesh;
/// Rigging: guides, a deform skeleton built from them, skin weights in steps.
pub mod rig;
