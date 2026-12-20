//! Draws a [`Scene`] with wgpu: one instanced quad per shape.

use std::sync::Arc;

use moo3_client::{Camera, Placed, Scene, Shape};
use winit::window::Window;

/// One shape as the shader reads it.
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Instance {
    a: [f32; 2],
    b: [f32; 2],
    color: [f32; 4],
    size: f32,
    kind: u32,
    _pad: [f32; 2],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ViewUniform {
    center: [f32; 2],
    zoom: f32,
    _pad: f32,
    half: [f32; 2],
    _pad2: [f32; 2],
}

fn instance(s: &Shape) -> Instance {
    let (a, b, color, size, kind) = match *s {
        Shape::Disc { at, radius, color } => (at, at, color, radius, 0),
        Shape::Ring { at, radius, color } => (at, at, color, radius, 1),
        Shape::Line {
            from,
            to,
            width,
            color,
        } => (from, to, color, width, 2),
    };
    Instance {
        a,
        b,
        color,
        size,
        kind,
        _pad: [0.0; 2],
    }
}

/// The map's pipeline and its shapes, for any target of one format.
pub struct Painter {
    pipeline: wgpu::RenderPipeline,
    view_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    instances: wgpu::Buffer,
    capacity: u64,
    count: u32,
    format: wgpu::TextureFormat,
    /// The nebulae, once the install's pictures are known.
    clouds: Option<Clouds>,
    puffs: Vec<moo3_client::nebula::Puff>,
    /// How long the nebulae have been turning, in seconds.
    pub time: f32,
}

/// One corner of a nebula face as the shader reads it.
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct CloudCorner {
    at: [f32; 2],
    uv: [f32; 2],
    alpha: f32,
    picture: u32,
}

/// The nebulae's pipeline, picture atlas and corners.
struct Clouds {
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    corners: wgpu::Buffer,
    capacity: u64,
    count: u32,
}

impl Clouds {
    fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        view_buffer: &wgpu::Buffer,
        pictures: &[moo3_client::image::Image],
    ) -> Clouds {
        // A 4 x 3 atlas of the 256-pixel pictures.
        const SIDE: u32 = 256;
        let (w, h) = (SIDE * 4, SIDE * 3);
        let mut atlas = vec![0u8; (w * h * 4) as usize];
        for (i, img) in pictures.iter().enumerate() {
            let (tx, ty) = ((i as u32 % 4) * SIDE, (i as u32 / 4) * SIDE);
            for y in 0..img.height.min(SIDE) {
                for x in 0..img.width.min(SIDE) {
                    let from = ((y * img.width + x) * 4) as usize;
                    let to = (((ty + y) * w + tx + x) * 4) as usize;
                    if let (Some(src), Some(dst)) =
                        (img.rgba.get(from..from + 4), atlas.get_mut(to..to + 4))
                    {
                        dst.copy_from_slice(src);
                    }
                }
            }
        }
        let size = wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("nebulae"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &atlas,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(h),
            },
            size,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("nebulae"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("nebulae"),
            source: wgpu::ShaderSource::Wgsl(include_str!("nebula.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("nebulae"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("nebulae"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: view_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("nebulae"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x2, 1 => Float32x2, 2 => Float32, 3 => Uint32
        ];
        // Each face adds its light to what is under it.
        let add = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("nebulae"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<CloudCorner>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &attributes,
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: add,
                        alpha: add,
                    }),
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        Clouds {
            pipeline,
            bind_group,
            corners: Self::buffer(device, 1),
            capacity: 1,
            count: 0,
        }
    }

    fn buffer(device: &wgpu::Device, capacity: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("nebula corners"),
            size: capacity * std::mem::size_of::<CloudCorner>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }
}

/// The map's black, as the original's.
const BACKGROUND: wgpu::Color = wgpu::Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 1.0,
};

impl Painter {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shapes"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shapes.wgsl").into()),
        });
        let view_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("view"),
            size: std::mem::size_of::<ViewUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("view"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("view"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: view_buffer.as_entire_binding(),
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shapes"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Float32, 4 => Uint32
        ];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shapes"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let capacity = 1024;
        Painter {
            pipeline,
            view_buffer,
            bind_group,
            instances: Self::instance_buffer(device, capacity),
            capacity,
            count: 0,
            format,
            clouds: None,
            puffs: Vec::new(),
            time: 0.0,
        }
    }

    fn instance_buffer(device: &wgpu::Device, capacity: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shapes"),
            size: capacity * std::mem::size_of::<Instance>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// Uploads a new scene; called when the game changes, not every frame.
    pub fn set_scene(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, scene: &Scene) {
        let data: Vec<Instance> = scene.shapes.iter().map(instance).collect();
        let needed = data.len() as u64;
        if needed > self.capacity {
            self.capacity = needed.next_power_of_two();
            self.instances = Self::instance_buffer(device, self.capacity);
        }
        queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&data));
        self.count = u32::try_from(data.len()).unwrap_or(u32::MAX);
        self.puffs.clone_from(&scene.nebulae);
        if self.clouds.is_none() && !self.puffs.is_empty() {
            if let Some(pictures) = moo3_client::nebula::pictures() {
                self.clouds = Some(Clouds::new(
                    device,
                    queue,
                    self.format,
                    &self.view_buffer,
                    pictures,
                ));
            }
        }
        if let Some(c) = &mut self.clouds {
            // Six faces of two triangles a puff.
            let needed = (self.puffs.len() as u64 * 36).max(1);
            if needed > c.capacity {
                c.capacity = needed.next_power_of_two();
                c.corners = Clouds::buffer(device, c.capacity);
            }
        }
    }

    /// Clears `target` and draws the scene on it.
    pub fn paint(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        camera: &Camera,
    ) {
        let view = ViewUniform {
            center: camera.center,
            zoom: camera.zoom,
            _pad: 0.0,
            half: [camera.viewport[0] / 2.0, camera.viewport[1] / 2.0],
            _pad2: [0.0; 2],
        };
        queue.write_buffer(&self.view_buffer, 0, bytemuck::bytes_of(&view));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("map"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(BACKGROUND),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        // Only inside the original's 800 by 600 screen: the window's bars
        // either side of it stay black.
        let (s, at) = moo3_client::main_screen::fit(camera.viewport);
        let x = at[0].max(0.0).floor() as u32;
        let y = at[1].max(0.0).floor() as u32;
        let w = ((moo3_client::main_screen::WIDTH * s).ceil() as u32)
            .min((camera.viewport[0] as u32).saturating_sub(x));
        let h = ((moo3_client::main_screen::HEIGHT * s).ceil() as u32)
            .min((camera.viewport[1] as u32).saturating_sub(y));
        if w > 0 && h > 0 {
            pass.set_scissor_rect(x, y, w, h);
        }
        // The nebulae first, under the lanes and stars.
        if let Some(c) = &mut self.clouds {
            let corners: Vec<CloudCorner> = moo3_client::nebula::triangles(&self.puffs, self.time)
                .iter()
                .map(|k| CloudCorner {
                    at: k.at,
                    uv: k.uv,
                    alpha: k.alpha,
                    picture: k.picture,
                })
                .collect();
            c.count = u32::try_from(corners.len()).unwrap_or(0);
            if c.count > 0 && u64::from(c.count) <= c.capacity {
                queue.write_buffer(&c.corners, 0, bytemuck::cast_slice(&corners));
                pass.set_pipeline(&c.pipeline);
                pass.set_bind_group(0, &c.bind_group, &[]);
                pass.set_vertex_buffer(0, c.corners.slice(..));
                pass.draw(0..c.count, 0..1);
            }
        }
        if self.count > 0 {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_vertex_buffer(0, self.instances.slice(..));
            pass.draw(0..4, 0..self.count);
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct PlaceUniform {
    rect: [f32; 4],
    screen: [f32; 2],
    _pad: [f32; 2],
}

/// A picture on the GPU, drawn over the map at a pixel position.
struct Sprite {
    place: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    at: [f32; 2],
    size: [f32; 2],
}

/// Pictures and text over the map: one textured quad each.
pub struct Overlay {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    sprites: Vec<Sprite>,
}

impl Overlay {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("overlay"),
            source: wgpu::ShaderSource::Wgsl(include_str!("overlay.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("overlay"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("overlay"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("overlay"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("overlay"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Overlay {
            pipeline,
            layout,
            sampler,
            sprites: Vec::new(),
        }
    }

    /// Replaces the pictures shown.
    pub fn set(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, pictures: &[Placed]) {
        self.sprites.clear();
        for p in pictures {
            let img = &p.image;
            if img.width == 0 || img.height == 0 {
                continue;
            }
            let size = wgpu::Extent3d {
                width: img.width,
                height: img.height,
                depth_or_array_layers: 1,
            };
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("picture"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                // The pictures' own values, blended as they are: the
                // original (Direct3D 7) blends stored values, not light.
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &img.rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(img.width * 4),
                    rows_per_image: Some(img.height),
                },
                size,
            );
            let place = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("place"),
                size: std::mem::size_of::<PlaceUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("picture"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: place.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            });
            // A picture drawn at its own size goes on whole pixels: at a
            // fraction the linear sampler blurs it, which made small text
            // grey and thin.
            let own = [p.image.width as f32, p.image.height as f32];
            let (at, size) =
                if (p.size[0] - own[0]).abs() < 0.75 && (p.size[1] - own[1]).abs() < 0.75 {
                    (p.at.map(f32::round), own)
                } else {
                    (p.at, p.size)
                };
            self.sprites.push(Sprite {
                place,
                bind_group,
                at,
                size,
            });
        }
    }

    /// Draws the pictures over what `target` holds.
    pub fn paint(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        screen: [f32; 2],
    ) {
        if self.sprites.is_empty() {
            return;
        }
        for s in &self.sprites {
            let u = PlaceUniform {
                rect: [s.at[0], s.at[1], s.size[0], s.size[1]],
                screen,
                _pad: [0.0; 2],
            };
            queue.write_buffer(&s.place, 0, bytemuck::bytes_of(&u));
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("overlay"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        for s in &self.sprites {
            pass.set_bind_group(0, &s.bind_group, &[]);
            pass.draw(0..4, 0..1);
        }
    }
}

fn adapter(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'_>>,
) -> Result<(wgpu::Adapter, wgpu::Device, wgpu::Queue), String> {
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::default(),
        compatible_surface: surface,
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .map_err(|e| format!("no graphics adapter: {e}"))?;
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .map_err(|e| format!("no graphics device: {e}"))?;
    Ok((adapter, device, queue))
}

/// Draws the map into a window.
pub struct Renderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    painter: Painter,
    overlay: Overlay,
}

impl Renderer {
    pub fn new(
        window: Arc<Window>,
        display: winit::event_loop::OwnedDisplayHandle,
    ) -> Result<Self, String> {
        let size = window.inner_size();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle(
            Box::new(display),
        ));
        let surface = instance
            .create_surface(window)
            .map_err(|e| format!("no surface: {e}"))?;
        let (adapter, device, queue) = adapter(&instance, Some(&surface))?;
        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            // Not an sRGB format: the window blends the stored values, as
            // the original's Direct3D 7 screen did. In linear light a
            // quarter-dark panel comes out far more solid, and thin
            // nebula parts vanish (plan 7.14, A1).
            .find(|f| !f.has_srgb_suffix())
            .or_else(|| caps.formats.first().copied())
            .ok_or("the surface offers no format")?;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::default(),
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps
                .alpha_modes
                .first()
                .copied()
                .unwrap_or(wgpu::CompositeAlphaMode::Auto),
            view_formats: Vec::new(),
        };
        surface.configure(&device, &config);
        let painter = Painter::new(&device, format);
        let overlay = Overlay::new(&device, format);
        Ok(Renderer {
            surface,
            device,
            queue,
            config,
            painter,
            overlay,
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
        }
    }

    pub fn set_scene(&mut self, scene: &Scene) {
        self.painter.set_scene(&self.device, &self.queue, scene);
    }

    /// How long the nebulae have been turning, in seconds.
    pub fn set_nebula_time(&mut self, seconds: f32) {
        self.painter.time = seconds;
    }

    /// The pictures and text over the map.
    pub fn set_overlay(&mut self, pictures: &[Placed]) {
        self.overlay.set(&self.device, &self.queue, pictures);
    }

    pub fn draw(&mut self, camera: &Camera) {
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f)
            | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
            _ => return,
        };
        let target = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("map") });
        self.painter
            .paint(&self.queue, &mut encoder, &target, camera);
        self.overlay
            .paint(&self.queue, &mut encoder, &target, camera.viewport);
        self.queue.submit([encoder.finish()]);
        self.queue.present(frame);
    }
}

/// Draws the map without a window and returns it as a 24-bit BMP file.
pub fn screenshot(scene: &Scene, camera: &Camera, pictures: &[Placed]) -> Result<Vec<u8>, String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let (_, device, queue) = adapter(&instance, None)?;
    let width = camera.viewport[0].max(1.0) as u32;
    let height = camera.viewport[1].max(1.0) as u32;
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("screenshot"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let mut painter = Painter::new(&device, format);
    painter.set_scene(&device, &queue, scene);
    let row = (width * 4).div_ceil(256) * 256;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("screenshot"),
        size: u64::from(row) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("screenshot"),
    });
    painter.paint(&queue, &mut encoder, &view, camera);
    let mut overlay = Overlay::new(&device, format);
    overlay.set(&device, &queue, pictures);
    overlay.paint(&queue, &mut encoder, &view, camera.viewport);
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|e| format!("waiting for the picture: {e}"))?;
    let data = slice
        .get_mapped_range()
        .map_err(|e| format!("reading the picture: {e}"))?;
    Ok(bmp(&data, width, height, row))
}

/// A 24-bit bottom-up BMP from RGBA rows of `row` bytes.
fn bmp(rgba: &[u8], width: u32, height: u32, row: u32) -> Vec<u8> {
    let line = (width * 3).div_ceil(4) * 4;
    let size = 54 + line * height;
    let mut out = Vec::with_capacity(size as usize);
    out.extend_from_slice(b"BM");
    for v in [size, 0, 54, 40] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    for v in [0u32, line * height, 2835, 2835, 0, 0] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for y in (0..height).rev() {
        let start = (y * row) as usize;
        for x in 0..width as usize {
            let p = start + x * 4;
            if let Some(px) = rgba.get(p..p + 3) {
                out.extend_from_slice(&[px[2], px[1], px[0]]);
            }
        }
        out.resize(out.len() + (line - width * 3) as usize, 0);
    }
    out
}
