//! The Image Viewer's image on the GPU (and a Viewer's, showing an image
//! operator: each pane a slot of its own), as Gaffer and Houdini's COPs show
//! theirs: the shown layer uploaded once, as floats as stored; the colour
//! transform (the image's colour space to the view chosen) OpenColorIO's
//! shader; exposure, gamma and which channel values given to it. Changing the
//! space or the view makes a shader again, not the pixels: at once, at any
//! size of image. A render in Imago (`live`) keeps its texture, written only
//! where buckets came in since the last frame.

use std::sync::Arc;

use eframe::egui_wgpu::{self, CallbackResources, CallbackTrait, ScreenDescriptor};
use eframe::wgpu;
use eframe::wgpu::util::DeviceExt;
use xms_image::{Image, Layer, Look, Show};

/// What to draw: the image, its layer and look, from which colour space,
/// through which view.
pub struct ImagePaint {
    pub image: Arc<Image>,
    pub layer: Layer,
    pub show: Show,
    pub look: Look,
    /// The colour space the pixels are in; empty, the scene's.
    pub from: String,
    pub view: crate::colour::View,
    /// Where the image is in the canvas (the callback's rectangle), from 0 to
    /// 1: its corner and its size. Zoomed in, past the canvas's edges.
    pub place: [f32; 4],
    /// A render in Imago, shown as its buckets come in, in place of `image`'s
    /// pixels.
    pub live: Option<Arc<xms_render::Pixels>>,
    /// Which pane's texture and pipeline: the Image Viewer's 0, a Viewer
    /// tab's its own (`viewer_slot`), so each keeps what it shows.
    pub slot: u64,
}

/// A Viewer tab's slot, apart from the Image Viewer's 0.
pub fn viewer_slot(tab: usize) -> u64 {
    tab as u64 + 1
}

/// The pipeline for one colour space and view.
struct Display {
    key: (String, crate::colour::View),
    pipeline: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
}

/// The image on the GPU: uploaded again only for another image or layer.
struct Uploaded {
    key: (usize, String),
    group: wgpu::BindGroup,
    look: wgpu::Buffer,
    texture: wgpu::Texture,
}

/// One pane's image on the GPU: its pipeline and texture.
#[derive(Default)]
struct Slot {
    display: Option<Display>,
    uploaded: Option<Uploaded>,
}

/// What the paint callback keeps between frames: each pane's slot.
pub struct ImageGpu {
    layout: wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
    samples: u32,
    slots: std::collections::HashMap<u64, Slot>,
}

/// The largest side of an image the GPU takes, once installed: 0, no GPU.
static MAX_SIDE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Whether the GPU draws this image (else the view's own CPU path): a GPU
/// there, and the image within its largest texture.
pub fn fits(image: &Image) -> bool {
    let max = MAX_SIDE.load(std::sync::atomic::Ordering::Relaxed);
    image.width <= max && image.height <= max && image.width * image.height > 0
}

/// Whether a GPU draws images (a sequence playing needs it: its frames are
/// packed for it).
pub fn available() -> bool {
    MAX_SIDE.load(std::sync::atomic::Ordering::Relaxed) > 0
}

/// Put the Image Viewer's GPU state where its paint callback finds it.
pub fn install(render_state: &egui_wgpu::RenderState, samples: u32) {
    MAX_SIDE.store(
        render_state.device.limits().max_texture_dimension_2d as usize,
        std::sync::atomic::Ordering::Relaxed,
    );
    let layout = render_state
        .device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("image"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(32),
                    },
                    count: None,
                },
            ],
        });
    render_state.renderer.write().callback_resources.insert(ImageGpu {
        layout,
        format: render_state.target_format,
        samples,
        slots: Default::default(),
    });
}

/// The look's values for the shader: gain, gamma, which channel, and where the
/// image is placed.
fn look_bytes(show: Show, look: &Look, place: [f32; 4]) -> [u8; 32] {
    let show = match show {
        Show::Colour => 0u32,
        Show::Red => 1,
        Show::Green => 2,
        Show::Blue => 3,
        Show::Alpha => 4,
        Show::Luminance => 5,
    };
    let mut b = [0u8; 32];
    b[0..4].copy_from_slice(&look.exposure.exp2().to_le_bytes());
    b[4..8].copy_from_slice(&look.gamma.to_le_bytes());
    b[8..12].copy_from_slice(&show.to_le_bytes());
    for (k, v) in place.iter().enumerate() {
        b[16 + k * 4..20 + k * 4].copy_from_slice(&v.to_le_bytes());
    }
    b
}

/// The layer as RGBA floats, as stored: a channel it lacks 0, alpha 1.
pub(crate) fn layer_pixels(image: &Image, layer: &Layer) -> Vec<f32> {
    let n = image.width * image.height;
    let channel = |k: usize| layer.rgba[k].and_then(|c| image.channels.get(c)).map(|c| &c.values);
    let (r, g, b, a) = (channel(0), channel(1), channel(2), channel(3));
    // One channel on its own is grey.
    let (g, b) = if g.is_none() && b.is_none() { (r, r) } else { (g, b) };
    let mut out = Vec::with_capacity(n * 4);
    for p in 0..n {
        let at = |c: Option<&Vec<f32>>, or: f32| c.and_then(|v| v.get(p)).copied().unwrap_or(or);
        out.extend([at(r, 0.0), at(g, 0.0), at(b, 0.0), at(a, 1.0)]);
    }
    out
}

impl ImageGpu {
    fn ensure_display(
        &mut self,
        slot: u64,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        from: &str,
        view: &crate::colour::View,
    ) {
        let key = (from.to_string(), view.clone());
        if self
            .slots
            .get(&slot)
            .and_then(|s| s.display.as_ref())
            .is_some_and(|d| d.key == key)
        {
            return;
        }
        let shader = crate::viewer::gpu::colour_shader(from, view, "Image Viewer");
        let (colour_layout, group) = crate::viewer::gpu::colour_group(device, queue, &shader);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("image viewer"),
            source: wgpu::ShaderSource::Wgsl(format!("{}\n{}", shader.text, include_str!("image_gpu.wgsl")).into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("image viewer"),
            bind_group_layouts: &[Some(&self.layout), Some(&colour_layout)],
            immediate_size: 0,
        });
        let fs = if self.format.is_srgb() {
            "fs_image_srgb"
        } else {
            "fs_image"
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("image viewer"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_image"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(fs),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: self.format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: self.samples.max(1),
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview_mask: None,
            cache: None,
        });
        self.slots.entry(slot).or_default().display = Some(Display { key, pipeline, group });
    }

    fn ensure_image(
        &mut self,
        slot: u64,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        image: &Arc<Image>,
        layer: &Layer,
    ) {
        let key = (Arc::as_ptr(image) as usize, layer.name.clone());
        if self
            .slots
            .get(&slot)
            .and_then(|s| s.uploaded.as_ref())
            .is_some_and(|u| u.key == key)
        {
            return;
        }
        // A frame of a sequence playing: its packed pixels, into the same
        // texture when it is the same size and kind.
        if let Some(p) = crate::playback_cache::packed_for(image) {
            let (format, bytes): (wgpu::TextureFormat, &[u8]) = match &p.pixels {
                xms_image::Pixels::Half(v) => (wgpu::TextureFormat::Rgba16Float, bytemuck::cast_slice(v)),
                xms_image::Pixels::Byte(v) => (wgpu::TextureFormat::Rgba8Unorm, v),
            };
            let reused = self.slots.get_mut(&slot).and_then(|s| s.uploaded.as_mut()).filter(|u| {
                let t = &u.texture;
                (t.width(), t.height(), t.format()) == (p.width as u32, p.height as u32, format)
            });
            if let Some(u) = reused {
                let size = wgpu::Extent3d {
                    width: p.width as u32,
                    height: p.height as u32,
                    depth_or_array_layers: 1,
                };
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &u.texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    bytes,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(p.width as u32 * format.block_copy_size(None).unwrap_or(8)),
                        rows_per_image: Some(p.height as u32),
                    },
                    size,
                );
                u.key = key;
            } else {
                self.upload(slot, device, queue, key, (p.width, p.height), format, bytes);
            }
            return;
        }
        let pixels = layer_pixels(image, layer);
        self.upload(
            slot,
            device,
            queue,
            key,
            (image.width, image.height),
            wgpu::TextureFormat::Rgba32Float,
            bytemuck::cast_slice(&pixels),
        );
    }

    /// A live render's texture, of the layer shown: made again for another
    /// render, layer or size, else written only where buckets came in.
    fn ensure_live(
        &mut self,
        slot: u64,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        live: &Arc<xms_render::Pixels>,
        layer: &str,
    ) {
        let key = (Arc::as_ptr(live) as usize, format!("live {layer}"));
        let size = self
            .slots
            .get(&slot)
            .and_then(|s| s.uploaded.as_ref())
            .filter(|u| u.key == key)
            .map(|u| u.texture.size());
        let Some(region) = live.take(layer, 0, size.is_none()) else {
            return;
        };
        let (w, h) = region.frame;
        if size.is_none_or(|s| (s.width, s.height) != (w as u32, h as u32)) {
            let all = if (region.width, region.height) == (w, h) {
                region
            } else {
                live.take(layer, 0, true).unwrap_or(region)
            };
            self.upload(
                slot,
                device,
                queue,
                key,
                (w, h),
                wgpu::TextureFormat::Rgba32Float,
                bytemuck::cast_slice(&all.rgba),
            );
            return;
        }
        let Some(u) = self.slots.get(&slot).and_then(|s| s.uploaded.as_ref()) else {
            return;
        };
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &u.texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: region.x as u32,
                    y: region.y as u32,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            bytemuck::cast_slice(&region.rgba),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(region.width as u32 * 16),
                rows_per_image: Some(region.height as u32),
            },
            wgpu::Extent3d {
                width: region.width as u32,
                height: region.height as u32,
                depth_or_array_layers: 1,
            },
        );
    }

    /// A texture of RGBA floats, `size` big, with its bind group.
    fn upload(
        &mut self,
        slot: u64,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        key: (usize, String),
        size: (usize, usize),
        format: wgpu::TextureFormat,
        bytes: &[u8],
    ) {
        let size = wgpu::Extent3d {
            width: size.0 as u32,
            height: size.1 as u32,
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("image viewer image"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            bytes,
        );
        let look = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("image viewer look"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("image viewer image"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: look.as_entire_binding(),
                },
            ],
        });
        self.slots.entry(slot).or_default().uploaded = Some(Uploaded {
            key,
            group,
            look,
            texture,
        });
    }
}

impl CallbackTrait for ImagePaint {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen: &ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let Some(gpu) = resources.get_mut::<ImageGpu>() else {
            return vec![];
        };
        gpu.ensure_display(self.slot, device, queue, &self.from, &self.view);
        match &self.live {
            Some(live) => gpu.ensure_live(self.slot, device, queue, live, &self.layer.name),
            None => gpu.ensure_image(self.slot, device, queue, &self.image, &self.layer),
        }
        if let Some(u) = gpu.slots.get(&self.slot).and_then(|s| s.uploaded.as_ref()) {
            queue.write_buffer(&u.look, 0, &look_bytes(self.show, &self.look, self.place));
        }
        vec![]
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        let Some(gpu) = resources.get::<ImageGpu>() else { return };
        let Some(Slot {
            display: Some(d),
            uploaded: Some(u),
        }) = gpu.slots.get(&self.slot)
        else {
            return;
        };
        pass.set_pipeline(&d.pipeline);
        pass.set_bind_group(0, &u.group, &[]);
        pass.set_bind_group(1, &d.group, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layer_goes_up_as_rgba_with_what_it_lacks_filled_in() {
        let ch = |name: &str, v: Vec<f32>| xms_image::Channel {
            name: name.into(),
            values: v,
        };
        let image = Image {
            width: 2,
            height: 1,
            origin: (0, 0),
            frame: (0, 0, 2, 1),
            channels: vec![
                ch("R", vec![0.5, 2.0]),
                ch("G", vec![0.25, 0.0]),
                ch("B", vec![0.0, 1.0]),
                ch("Z", vec![7.0, 8.0]),
            ],
        };
        let layers = image.layers();
        let rgb = layers.iter().find(|l| l.rgba[0].is_some()).unwrap();
        assert_eq!(
            layer_pixels(&image, rgb),
            vec![0.5, 0.25, 0.0, 1.0, 2.0, 0.0, 1.0, 1.0],
            "as stored, alpha 1"
        );
        let look = Look {
            exposure: 1.0,
            gamma: 2.2,
        };
        let b = look_bytes(Show::Alpha, &look, [0.25, 0.0, 0.5, 1.0]);
        assert_eq!(f32::from_le_bytes(b[0..4].try_into().unwrap()), 2.0);
        assert_eq!(u32::from_le_bytes(b[8..12].try_into().unwrap()), 4);
        assert_eq!(f32::from_le_bytes(b[24..28].try_into().unwrap()), 0.5);
    }
}
