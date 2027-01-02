//! wgpu backend. Each layer is drawn into its own texture, masked, then
//! composited with the frame below it.

use std::collections::HashMap;
use std::fmt;

use wgpu::util::DeviceExt;

use crate::blend::shader_mode;
use crate::effects::DrawEffect;
use crate::plan::{DrawContent, DrawLayer, DrawPlan};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SAMPLES: u32 = 4;
const CHECKER_CELL: u32 = 24;

#[derive(Debug)]
pub enum RenderError {
    NoAdapter(String),
    Device(String),
    Surface(String),
    Readback(String),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoAdapter(e) => write!(f, "no usable GPU: {e}"),
            Self::Device(e) => write!(f, "GPU device error: {e}"),
            Self::Surface(e) => write!(f, "surface error: {e}"),
            Self::Readback(e) => write!(f, "could not read the frame back: {e}"),
        }
    }
}

impl std::error::Error for RenderError {}

/// Waits for one of wgpu's setup futures.
pub fn block_on<F: std::future::Future>(future: F) -> F::Output {
    pollster::block_on(future)
}

struct Target {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    shape: wgpu::RenderPipeline,
    mask: wgpu::RenderPipeline,
    composite: wgpu::RenderPipeline,
    effect: wgpu::RenderPipeline,
    present: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    size: [u32; 2],
    msaa: Option<wgpu::TextureView>,
    /// Free textures of the current size.
    pool: Vec<Target>,
}

impl Renderer {
    /// A renderer without a window, for tests and export.
    pub fn headless() -> Result<Self, RenderError> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
            .map_err(|e| RenderError::NoAdapter(e.to_string()))?;
        Self::new(&adapter)
    }

    pub fn new(adapter: &wgpu::Adapter) -> Result<Self, RenderError> {
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_limits: adapter.limits(),
            ..Default::default()
        }))
        .map_err(|e| RenderError::Device(e.to_string()))?;

        let shape = pipeline(
            &device,
            include_str!("shaders/shape.wgsl"),
            FORMAT,
            SAMPLES,
            None,
            &[Some(wgpu::VertexBufferLayout {
                array_stride: 8,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x2],
            })],
        );
        let keep_by_alpha = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::SrcAlpha,
            operation: wgpu::BlendOperation::Add,
        };
        let mask = pipeline(
            &device,
            include_str!("shaders/mask.wgsl"),
            FORMAT,
            1,
            Some(wgpu::BlendState {
                color: keep_by_alpha,
                alpha: keep_by_alpha,
            }),
            &[],
        );
        let composite = pipeline(
            &device,
            include_str!("shaders/composite.wgsl"),
            FORMAT,
            1,
            None,
            &[],
        );

        let effect = pipeline(
            &device,
            include_str!("shaders/effect.wgsl"),
            FORMAT,
            1,
            None,
            &[],
        );

        Ok(Self {
            effect,
            device,
            queue,
            shape,
            mask,
            composite,
            present: HashMap::new(),
            size: [0, 0],
            msaa: None,
            pool: Vec::new(),
        })
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn present(&self, frame: wgpu::SurfaceTexture) {
        self.queue.present(frame);
    }

    /// Draws into a surface view of the given size and format, with a
    /// checkerboard behind transparent areas.
    pub fn render(
        &mut self,
        plan: &DrawPlan,
        output: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        size: [u32; 2],
    ) {
        self.draw(plan, output, format, size, CHECKER_CELL);
    }

    /// Like `render`, but over black, as exported video has no alpha.
    pub fn render_opaque(
        &mut self,
        plan: &DrawPlan,
        output: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        size: [u32; 2],
    ) {
        self.draw(plan, output, format, size, 0);
    }

    fn draw(
        &mut self,
        plan: &DrawPlan,
        output: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        size: [u32; 2],
        checker_cell: u32,
    ) {
        self.resize(size);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let frame = self.compose(&mut encoder, &plan.layers, plan.clear);
        let device = &self.device;
        let present = self.present.entry(format).or_insert_with(|| {
            let source = include_str!("shaders/present.wgsl");
            pipeline(device, source, format, 1, None, &[])
        });
        let present = present.clone();
        let params = self.uniform(&[checker_cell, 0, 0, 0]);
        let bindings = self.bind(
            &present,
            &[
                wgpu::BindingResource::TextureView(&frame.view),
                params.as_entire_binding(),
            ],
        );
        {
            let mut pass = begin(&mut encoder, output, None, Some([0.0; 4]));
            pass.set_pipeline(&present);
            pass.set_bind_group(0, &bindings, &[]);
            pass.draw(0..3, 0..1);
        }
        self.pool.push(frame);
        self.queue.submit([encoder.finish()]);
    }

    /// Renders off screen and returns tightly packed premultiplied RGBA rows.
    pub fn render_rgba(&mut self, plan: &DrawPlan, size: [u32; 2]) -> Result<Vec<u8>, RenderError> {
        self.resize(size);
        let [width, height] = self.size;
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let frame = self.compose(&mut encoder, &plan.layers, plan.clear);
        let row = width * 4;
        let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: u64::from(padded) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            frame.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: None,
                },
            },
            extent(self.size),
        );
        self.pool.push(frame);
        self.queue.submit([encoder.finish()]);

        let slice = buffer.slice(..);
        let (sender, receiver) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            // The receiver lives until the poll below returns.
            let _ = sender.send(result);
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| RenderError::Readback(e.to_string()))?;
        receiver
            .recv()
            .map_err(|e| RenderError::Readback(e.to_string()))?
            .map_err(|e| RenderError::Readback(e.to_string()))?;
        let mapped = slice
            .get_mapped_range()
            .map_err(|e| RenderError::Readback(e.to_string()))?;
        // Whole rows at a time: a byte iterator is far slower here.
        let mut pixels = Vec::with_capacity(row as usize * height as usize);
        for line in mapped.chunks_exact(padded as usize) {
            pixels.extend_from_slice(&line[..row as usize]);
        }
        Ok(pixels)
    }

    fn resize(&mut self, size: [u32; 2]) {
        let limit = self.device.limits().max_texture_dimension_2d;
        let size = size.map(|v| v.clamp(1, limit));
        if size != self.size {
            self.size = size;
            self.pool.clear();
            self.msaa = None;
        }
    }

    fn texture(&self, samples: u32, usage: wgpu::TextureUsages) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: extent(self.size),
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    fn take(&mut self) -> Target {
        if let Some(target) = self.pool.pop() {
            return target;
        }
        let texture = self.texture(
            1,
            wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
        );
        let view = texture.create_view(&Default::default());
        Target { texture, view }
    }

    fn uniform(&self, words: &[u32]) -> wgpu::Buffer {
        self.device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: None,
                contents: bytemuck::cast_slice(words),
                usage: wgpu::BufferUsages::UNIFORM,
            })
    }

    fn bind(
        &self,
        pipeline: &wgpu::RenderPipeline,
        resources: &[wgpu::BindingResource<'_>],
    ) -> wgpu::BindGroup {
        let entries: Vec<_> = (0..)
            .zip(resources)
            .map(|(binding, resource)| wgpu::BindGroupEntry {
                binding,
                resource: resource.clone(),
            })
            .collect();
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &entries,
        })
    }

    /// Clears `target` and fills the triangles with anti-aliasing.
    fn fill(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        triangles: &[[f32; 2]],
        color: [f32; 4],
    ) {
        if self.msaa.is_none() {
            let texture = self.texture(SAMPLES, wgpu::TextureUsages::RENDER_ATTACHMENT);
            self.msaa = Some(texture.create_view(&Default::default()));
        }
        let Some(msaa) = &self.msaa else {
            return;
        };
        let uniform = self.uniform(&color.map(f32::to_bits));
        let bindings = self.bind(&self.shape, &[uniform.as_entire_binding()]);
        // An empty buffer is invalid; the pass still has to clear the target.
        let vertices = (!triangles.is_empty()).then(|| {
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: None,
                    contents: bytemuck::cast_slice(triangles),
                    usage: wgpu::BufferUsages::VERTEX,
                })
        });
        let mut pass = begin(encoder, msaa, Some(target), Some([0.0; 4]));
        if let Some(vertices) = &vertices {
            pass.set_pipeline(&self.shape);
            pass.set_bind_group(0, &bindings, &[]);
            pass.set_vertex_buffer(0, vertices.slice(..));
            pass.draw(0..triangles.len() as u32, 0..1);
        }
    }

    /// Runs one pass of `effect.wgsl` into a new texture.
    fn effect_pass(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        input: &wgpu::TextureView,
        second: &wgpu::TextureView,
        mode: u32,
        a: [f32; 4],
        b: [f32; 4],
    ) -> Target {
        let output = self.take();
        let mut words = [0; 12];
        words[0] = mode;
        words[4..8].copy_from_slice(&a.map(f32::to_bits));
        words[8..].copy_from_slice(&b.map(f32::to_bits));
        let params = self.uniform(&words);
        let bindings = self.bind(
            &self.effect,
            &[
                wgpu::BindingResource::TextureView(input),
                wgpu::BindingResource::TextureView(second),
                params.as_entire_binding(),
            ],
        );
        {
            let mut pass = begin(encoder, &output.view, None, Some([0.0; 4]));
            pass.set_pipeline(&self.effect);
            pass.set_bind_group(0, &bindings, &[]);
            pass.draw(0..3, 0..1);
        }
        output
    }

    /// Separable Gaussian blur: one horizontal and one vertical pass.
    fn blur(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        input: &wgpu::TextureView,
        radius: f32,
    ) -> Target {
        let across = self.effect_pass(encoder, input, input, 0, [1.0, 0.0, radius, 0.0], [0.0; 4]);
        let down = self.effect_pass(
            encoder,
            &across.view,
            &across.view,
            0,
            [0.0, 1.0, radius, 0.0],
            [0.0; 4],
        );
        self.pool.push(across);
        down
    }

    fn effects(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        mut source: Target,
        effects: &[DrawEffect],
    ) -> Target {
        for effect in effects {
            let next = match *effect {
                DrawEffect::Blur { radius } => self.blur(encoder, &source.view, radius),
                DrawEffect::ExposureGamma { exposure, gamma } => self.effect_pass(
                    encoder,
                    &source.view,
                    &source.view,
                    1,
                    [exposure, gamma, 0.0, 0.0],
                    [0.0; 4],
                ),
                DrawEffect::Tiles {
                    cell,
                    offset,
                    mirror,
                } => self.effect_pass(
                    encoder,
                    &source.view,
                    &source.view,
                    2,
                    cell,
                    [offset[0], offset[1], f32::from(u8::from(mirror)), 0.0],
                ),
                DrawEffect::Glow { radius, intensity } => {
                    let blurred = self.blur(encoder, &source.view, radius);
                    let glow = self.effect_pass(
                        encoder,
                        &source.view,
                        &blurred.view,
                        3,
                        [intensity, 0.0, 0.0, 0.0],
                        [0.0; 4],
                    );
                    self.pool.push(blurred);
                    glow
                }
            };
            self.pool.push(std::mem::replace(&mut source, next));
        }
        source
    }

    fn compose(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        layers: &[DrawLayer],
        clear: [f32; 4],
    ) -> Target {
        let mut frame = self.take();
        drop(begin(encoder, &frame.view, None, Some(clear)));

        for layer in layers {
            let source = match &layer.content {
                DrawContent::Fill { triangles, color } => {
                    let source = self.take();
                    self.fill(encoder, &source.view, triangles, *color);
                    source
                }
                DrawContent::Group(children) => self.compose(encoder, children, [0.0; 4]),
            };
            for mask in &layer.masks {
                let coverage = self.take();
                self.fill(encoder, &coverage.view, &mask.triangles, [1.0; 4]);
                let params = self.uniform(&[u32::from(mask.inverted), 0, 0, 0]);
                let bindings = self.bind(
                    &self.mask,
                    &[
                        wgpu::BindingResource::TextureView(&coverage.view),
                        params.as_entire_binding(),
                    ],
                );
                {
                    let mut pass = begin(encoder, &source.view, None, None);
                    pass.set_pipeline(&self.mask);
                    pass.set_bind_group(0, &bindings, &[]);
                    pass.draw(0..3, 0..1);
                }
                self.pool.push(coverage);
            }

            let source = self.effects(encoder, source, &layer.effects);

            let next = self.take();
            let params = self.uniform(&[layer.opacity.to_bits(), shader_mode(layer.blend), 0, 0]);
            let bindings = self.bind(
                &self.composite,
                &[
                    wgpu::BindingResource::TextureView(&frame.view),
                    wgpu::BindingResource::TextureView(&source.view),
                    params.as_entire_binding(),
                ],
            );
            {
                let mut pass = begin(encoder, &next.view, None, Some([0.0; 4]));
                pass.set_pipeline(&self.composite);
                pass.set_bind_group(0, &bindings, &[]);
                pass.draw(0..3, 0..1);
            }
            self.pool.push(source);
            self.pool.push(std::mem::replace(&mut frame, next));
        }
        frame
    }
}

fn extent([width, height]: [u32; 2]) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

/// `clear: None` keeps the existing content.
fn begin<'encoder>(
    encoder: &'encoder mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    resolve_target: Option<&wgpu::TextureView>,
    clear: Option<[f32; 4]>,
) -> wgpu::RenderPass<'encoder> {
    let load = match clear {
        Some([r, g, b, a]) => wgpu::LoadOp::Clear(wgpu::Color {
            r: f64::from(r),
            g: f64::from(g),
            b: f64::from(b),
            a: f64::from(a),
        }),
        None => wgpu::LoadOp::Load,
    };
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target,
            ops: wgpu::Operations {
                load,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

fn pipeline(
    device: &wgpu::Device,
    source: &str,
    format: wgpu::TextureFormat,
    samples: u32,
    blend: Option<wgpu::BlendState>,
    buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: None,
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers,
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState {
            count: samples,
            ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}
