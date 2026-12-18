//! XMS | Imago's images: what a render makes, and a view of it.
//!
//! - `image`: an image as channels of floats, grouped into layers (AOVs) by
//!   their names, and how a layer is shown (exposure, gamma, and a display
//!   transform the program gives, else sRGB's curve). Pure std.
//! - `read`: images read from files: every layer and channel of an OpenEXR
//!   file, and PNG, JPEG, TIFF, TGA, HDR as RGBA, their values as stored (the
//!   colour space they are in is the caller's to apply).
//! - `packed`: an image file read for playback: the beauty only, packed RGBA
//!   (half floats, or bytes for 8-bit files), smaller by a whole factor for
//!   proxy playback, decoded on the calling thread alone.
//! - `view`: an egui view of one: layer and channel menus, exposure and gamma,
//!   zoom and pan, the values under the pointer.
//!
//! Nothing here knows Imago's scene: a renderer, a file or anything else gives
//! it an `Image`. The Image Viewer pane is built on it.

pub mod image;
pub mod packed;
pub mod read;
pub mod snaps;
pub mod view;
mod write;

pub use crate::image::{Channel, Image, Layer, Look, Show, Transform};
pub use packed::{read_packed, Packed, Pixels};
pub use read::read;
pub use snaps::{Snap, Snaps};
pub use view::{GpuDraw, ImageView};
pub use write::{write, write_with, Options as WriteOptions};
