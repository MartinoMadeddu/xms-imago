//! The ICE engine: a graph of nodes compiled into a plan, and the plan run over
//! a geometry's attributes (`xms_geo::Geo`) in parallel batches.
//!
//! Its own crate, depending on the geometry model and nothing of the app: no
//! interface, no node editor. The app turns its ICE graphs into `graph::Graph`
//! and runs the plan.
//!
//! Loosely modelled after Softimage ICE and Houdini VOPs: ICE's contexts and
//! per-element attribute arrays, VOPs' compile step.
//!
//! - `types`: the types values have (bool, int, float, vectors, rotations). A
//!   value is one per element, or (in a graph's one-value part, an Object
//!   graph's for one) an array: arrays come from Random with a count, and maths
//!   works on them element by element.
//! - `graph`: the graph as the engine sees it: nodes, wires, values on
//!   unconnected inputs, a root whose Execute inputs run in order.
//! - `compile`: graph to plan. Types and contexts are resolved and checked;
//!   only what reaches the root is compiled; what does not vary per element
//!   (constants, parameters, Object attributes) is computed once.
//! - `exec`: the plan run over a `Geo`. Only the attributes the graph reads are
//!   read, a batch at a time; only the attributes it sets get new columns;
//!   every other column stays shared with the input.
//! - Intrinsics (what a primitive has from its topology, `intrinsic:…`) are
//!   `xms_geo::intrinsics`'s: the one list ICE and the Primitive Inspector
//!   share.
//! - `surface`: the reference inputs' meshes a graph queries (Closest Point on
//!   Surface, Near Points), taken into the graph's space, and read at
//!   samples.
//! - `spatial`: a BVH (rray's builder), the closest point on a triangle, and a
//!   k-d tree over points (`KdPointTree`, kiddo's).
//! - `lang`: ISL, the ICE Scripting Language: a snippet's code parsed and
//!   lowered into this graph's own nodes (`docs/isl.md`).

pub mod compile;
pub mod exec;
pub mod graph;
pub mod lang;
pub mod noise;
pub mod ramp;
pub mod spatial;
pub mod surface;
pub mod types;

pub use compile::{attribute_type, compile, compile_with, output_arrays, output_types, CompileError, Plan};
pub use exec::{run, run_in, AddedPoints, Instances, Ran, BATCH};
pub use graph::{
    ArrayOp, Compose, Decompose, Graph, Input, Math, Node, Op, Resample, BOUNDS_MAX, BOUNDS_MIN, CLOSEST_DISTANCE,
    CLOSEST_PARAM_UVS, CLOSEST_POLYGONS, NEAR_DISTANCES, NEAR_POINTS, SCATTER_NORMALS, SCATTER_PARAM_UVS,
    SCATTER_POLYGONS, SCATTER_POSITIONS,
};
pub use surface::{closest_places, RefGeo, RefMesh, Reference};
pub use types::{Loc, Ty, Value};

#[cfg(test)]
mod tests;
