//! Draws a [`Scene`] with wgpu: one instanced quad per shape.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use moo3_client::image::Image;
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
    /// Window pixels to one of the original's.
    scale: f32,
    half: [f32; 2],
    _pad2: [f32; 2],
}

fn instance(s: &Shape, camera: &Camera) -> Instance {
    let flat = |p| camera.flat(p);
    let (a, b, color, size, kind) = match *s {
        Shape::Disc { at, radius, color } => (flat(at), flat(at), color, radius, 0),
        Shape::Ring { at, radius, color } => (flat(at), flat(at), color, radius, 1),
        Shape::Line {
            from,
            to,
            width,
            color,
        } => (flat(from), flat(to), color, width, 2),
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
    device: wgpu::Device,
    instances: wgpu::Buffer,
    capacity: u64,
    shapes: Vec<Shape>,
    routes: Vec<moo3_client::scene::Route>,
    format: wgpu::TextureFormat,
    /// The nebulae, once the install's pictures are known.
    clouds: Option<Clouds>,
    puffs: Vec<moo3_client::nebula::Puff>,
    lanes: Vec<moo3_client::scene::Lane>,
    /// The dust, once the install's pictures are known.
    dust: Option<Dust>,
    motes: Vec<moo3_client::dust::Mote>,
    /// The graphic detail (`GraphicLevelDetail`): above 0 the dust
    /// twinkles, above 1 the lanes shimmer and the nebulae turn.
    pub detail: u8,
    /// How long the map has been moving, in seconds.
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

/// Pictures of one size side by side in one texture.
struct Atlas {
    rgba: Vec<u8>,
    size: [u32; 2],
}

impl Atlas {
    /// `pictures` of `side` pixels, `grid` across and down.
    fn new(pictures: &[moo3_client::image::Image], side: u32, grid: [u32; 2]) -> Atlas {
        let [w, h] = grid.map(|n| n * side);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for (i, img) in pictures.iter().enumerate() {
            let i = i as u32;
            let (tx, ty) = ((i % grid[0]) * side, (i / grid[0]) * side);
            for y in 0..img.height.min(side) {
                for x in 0..img.width.min(side) {
                    let from = ((y * img.width + x) * 4) as usize;
                    let to = (((ty + y) * w + tx + x) * 4) as usize;
                    if let (Some(src), Some(dst)) =
                        (img.rgba.get(from..from + 4), rgba.get_mut(to..to + 4))
                    {
                        dst.copy_from_slice(src);
                    }
                }
            }
        }
        Atlas { rgba, size: [w, h] }
    }
}

/// How a layer of pictures on the map is drawn.
struct Layer<'a> {
    label: &'a str,
    shader: &'a str,
    buffer: wgpu::VertexBufferLayout<'a>,
    blend: wgpu::BlendState,
    topology: wgpu::PrimitiveTopology,
}

/// A layer's pipeline, and its binding to the view and the pictures.
fn picture_layer(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
    view_buffer: &wgpu::Buffer,
    atlas: &Atlas,
    layer: &Layer<'_>,
) -> (wgpu::RenderPipeline, wgpu::BindGroup) {
    let size = wgpu::Extent3d {
        width: atlas.size[0],
        height: atlas.size[1],
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(layer.label),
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
        &atlas.rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(atlas.size[0] * 4),
            rows_per_image: Some(atlas.size[1]),
        },
        size,
    );
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some(layer.label),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(layer.label),
        source: wgpu::ShaderSource::Wgsl(layer.shader.into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(layer.label),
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
        label: Some(layer.label),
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
        label: Some(layer.label),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(layer.label),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[Some(layer.buffer.clone())],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(layer.blend),
                write_mask: wgpu::ColorWrites::COLOR,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: layer.topology,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });
    (pipeline, bind_group)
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
        let atlas = Atlas::new(pictures, 256, [4, 3]);
        // Each face adds its light to what is under it.
        let add = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let (pipeline, bind_group) = picture_layer(
            device,
            queue,
            format,
            view_buffer,
            &atlas,
            &Layer {
                label: "nebulae",
                shader: include_str!("nebula.wgsl"),
                buffer: wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<CloudCorner>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x2, 1 => Float32x2, 2 => Float32, 3 => Uint32
                    ],
                },
                blend: wgpu::BlendState {
                    color: add,
                    alpha: add,
                },
                topology: wgpu::PrimitiveTopology::TriangleList,
            },
        );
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

/// One speck of dust as the shader reads it.
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Speck {
    at: [f32; 2],
    alpha: f32,
    picture: u32,
}

/// The dust's pipeline, pictures and specks.
struct Dust {
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    specks: wgpu::Buffer,
    capacity: u64,
}

impl Dust {
    fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        view_buffer: &wgpu::Buffer,
        pictures: &[moo3_client::image::Image],
    ) -> Dust {
        let (pipeline, bind_group) = picture_layer(
            device,
            queue,
            format,
            view_buffer,
            &Atlas::new(pictures, 8, [3, 1]),
            &Layer {
                label: "dust",
                shader: include_str!("dust.wgsl"),
                buffer: wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Speck>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x2, 1 => Float32, 2 => Uint32
                    ],
                },
                blend: wgpu::BlendState::ALPHA_BLENDING,
                topology: wgpu::PrimitiveTopology::TriangleStrip,
            },
        );
        Dust {
            pipeline,
            bind_group,
            specks: Self::buffer(device, 1),
            capacity: 1,
        }
    }

    fn buffer(device: &wgpu::Device, capacity: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dust"),
            size: capacity * std::mem::size_of::<Speck>() as u64,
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
            device: device.clone(),
            instances: Self::instance_buffer(device, capacity),
            capacity,
            shapes: Vec::new(),
            routes: Vec::new(),
            format,
            clouds: None,
            puffs: Vec::new(),
            lanes: Vec::new(),
            dust: None,
            motes: Vec::new(),
            detail: 0,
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
        self.lanes.clone_from(&scene.lanes);
        self.shapes.clone_from(&scene.shapes);
        self.routes.clone_from(&scene.routes);
        self.motes.clone_from(&scene.dust);
        if self.dust.is_none() && !self.motes.is_empty() {
            self.dust = moo3_client::dust::pictures()
                .map(|p| Dust::new(device, queue, self.format, &self.view_buffer, p));
        }
        if let Some(d) = &mut self.dust {
            let needed = self.motes.len() as u64;
            if needed > d.capacity {
                d.capacity = needed.next_power_of_two();
                d.specks = Dust::buffer(device, d.capacity);
            }
        }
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

    /// The lanes as they are at this moment: the two sides as one line
    /// three of the original's pixels wide, and the line itself over it.
    fn lane_lines(&self, camera: &Camera, scale: f32) -> Vec<Instance> {
        let seconds = (self.detail > 1).then_some(self.time);
        let mut out = Vec::with_capacity(self.lanes.len() * 2);
        for l in &self.lanes {
            let depth = (camera.project(l.from).1 + camera.project(l.to).1) / 2.0;
            let [line, sides] = l.colors(seconds, depth / scale);
            for (width, color) in [(3.0, sides), (1.0, line)] {
                let line = Shape::Line {
                    from: l.from,
                    to: l.to,
                    width: width * scale,
                    color,
                };
                out.push(instance(&line, camera));
            }
        }
        out
    }

    /// The picked task forces' routes at this moment: dashes a pixel wide,
    /// white with grey on either side.
    fn route_lines(&self, camera: &Camera, scale: f32) -> Vec<Instance> {
        use moo3_client::scene::{dashes, ROUTE};
        let zoom = camera.zoom.max(0.001);
        let mut out = Vec::new();
        for r in &self.routes {
            let mut points: Vec<[f32; 2]> = r.points.iter().map(|&p| camera.flat(p)).collect();
            if let Some(first) = points.first_mut() {
                *first = [0, 1].map(|i| first[i] + r.off[i] / zoom);
            }
            for pair in points.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let by = [b[0] - a[0], b[1] - a[1]];
                let long = by[0].hypot(by[1]);
                if long <= 0.0 {
                    continue;
                }
                let way = by.map(|v| v / long);
                // Pixels of the original's screen to parsecs.
                let k = scale / zoom;
                let at = |along: f32, aside: f32| {
                    let (x, y) = (along * k, aside * k);
                    [
                        a[0] + way[0] * x - way[1] * y,
                        a[1] + way[1] * x + way[0] * y,
                    ]
                };
                for [from, to] in dashes(long / k, self.time) {
                    for (aside, color) in [(-1.0, ROUTE[1]), (1.0, ROUTE[1]), (0.0, ROUTE[0])] {
                        out.push(Instance {
                            a: at(from, aside),
                            b: at(to, aside),
                            color,
                            size: scale,
                            kind: 2,
                            _pad: [0.0; 2],
                        });
                    }
                }
            }
        }
        out
    }

    /// Clears `target` and draws the scene on it: the lanes, the stars,
    /// banners and ships (`stars`) over them, the nebulae's light and the
    /// dust over those, and the routes, as the original does (`0x5688c0`).
    pub fn paint(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        camera: &Camera,
        stars: &mut Overlay,
    ) {
        let (scale, _) = moo3_client::main_screen::fit(camera.viewport);
        let view = ViewUniform {
            center: camera.center,
            zoom: camera.zoom,
            scale,
            half: [camera.viewport[0] / 2.0, camera.viewport[1] / 2.0],
            _pad2: [0.0; 2],
        };
        queue.write_buffer(&self.view_buffer, 0, bytemuck::bytes_of(&view));
        // The lanes, the shapes over them, and last the routes.
        let mut lines = self.lane_lines(camera, scale);
        lines.extend(self.shapes.iter().map(|s| instance(s, camera)));
        let under = lines.len() as u32;
        lines.extend(self.route_lines(camera, scale));
        let all = lines.len() as u32;
        if lines.len() as u64 > self.capacity {
            self.capacity = (lines.len() as u64).next_power_of_two();
            self.instances = Self::instance_buffer(&self.device, self.capacity);
        }
        queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&lines));
        // Only between the menu bar and the tabs of the original's screen;
        // the window's bars either side of it stay black.
        let (lo, hi) = moo3_client::main_screen::map_box(camera.viewport);
        let edge = |v: f32, most: f32| v.round().clamp(0.0, most) as u32;
        let [wide, high] = camera.viewport;
        let (x, y) = (edge(lo[0], wide), edge(lo[1], high));
        let w = edge(hi[0], wide).saturating_sub(x);
        let h = edge(hi[1], high).saturating_sub(y);
        let inside = |label, load, encoder: &mut wgpu::CommandEncoder| {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some(label),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: target,
                        depth_slice: None,
                        resolve_target: None,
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
                .forget_lifetime();
            if w > 0 && h > 0 {
                pass.set_scissor_rect(x, y, w, h);
            }
            pass
        };
        {
            let mut pass = inside("map", wgpu::LoadOp::Clear(BACKGROUND), encoder);
            if under > 0 {
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &self.bind_group, &[]);
                pass.set_vertex_buffer(0, self.instances.slice(..));
                pass.draw(0..4, 0..under);
            }
        }
        stars.paint(queue, encoder, target, camera.viewport);
        let mut pass = inside("nebulae and dust", wgpu::LoadOp::Load, encoder);
        let turned = if self.detail > 1 { self.time } else { 0.0 };
        if let Some(c) = &mut self.clouds {
            let corners: Vec<CloudCorner> =
                moo3_client::nebula::triangles(&self.puffs, turned, camera)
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
        if let (Some(d), false) = (&self.dust, self.motes.is_empty()) {
            let seconds = (self.detail > 0).then_some(self.time);
            let specks: Vec<Speck> = self
                .motes
                .iter()
                .enumerate()
                .map(|(i, m)| Speck {
                    at: camera.flat(m.at),
                    alpha: moo3_client::dust::brightness(i, m.at[2], seconds),
                    picture: u32::from(m.picture.max(1) - 1),
                })
                .collect();
            queue.write_buffer(&d.specks, 0, bytemuck::cast_slice(&specks));
            pass.set_pipeline(&d.pipeline);
            pass.set_bind_group(0, &d.bind_group, &[]);
            pass.set_vertex_buffer(0, d.specks.slice(..));
            pass.draw(0..4, 0..specks.len() as u32);
        }
        if all > under {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_vertex_buffer(0, self.instances.slice(..));
            pass.draw(0..4, under..all);
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
struct PlaceUniform {
    rect: [f32; 4],
    screen: [f32; 2],
    _pad: [f32; 2],
}

/// A picture on the GPU, drawn over the map at a pixel position.
struct Sprite {
    /// What the texture holds.
    image: Image,
    texture: wgpu::Texture,
    place: wgpu::Buffer,
    /// What `place` holds.
    placed: std::cell::Cell<Option<PlaceUniform>>,
    bind_group: wgpu::BindGroup,
    at: [f32; 2],
    size: [f32; 2],
}

/// Pictures and text over the map: one textured quad each.
pub struct Overlay {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// One for each picture; an empty picture has none.
    sprites: Vec<Option<Sprite>>,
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

    /// Replaces the pictures shown. One that was there before, as most were,
    /// keeps its texture: a screen has hundreds, and making them all anew
    /// is slow. A new one goes to the texture of one that is gone, if they
    /// are as large: a battle's field is another picture 25 times a second.
    pub fn set(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, pictures: &[Placed]) {
        let mut before: HashMap<[u32; 2], VecDeque<Sprite>> = HashMap::new();
        for s in self.sprites.drain(..).flatten() {
            let size = [s.image.width, s.image.height];
            before.entry(size).or_default().push_back(s);
        }
        let mut new = Vec::new();
        for (i, p) in pictures.iter().enumerate() {
            let img = moo3_client::image::as_drawn(pictures, i);
            if img.width == 0 || img.height == 0 {
                self.sprites.push(None);
                continue;
            }
            let kept = before.get_mut(&[img.width, img.height]).and_then(|same| {
                let at = same.iter().position(|s| s.image == *img)?;
                same.remove(at)
            });
            let Some(mut sprite) = kept else {
                self.sprites.push(None);
                new.push((i, img));
                continue;
            };
            (sprite.at, sprite.size) = p.on_pixels();
            self.sprites.push(Some(sprite));
        }
        // Only once every picture that stayed has its own again.
        for (i, img) in new {
            let same = before.get_mut(&[img.width, img.height]);
            let mut sprite = match same.and_then(VecDeque::pop_front) {
                Some(mut gone) => {
                    gone.image = img.into_owned();
                    send(queue, &gone.texture, &gone.image);
                    gone
                }
                None => self.sprite(device, queue, img.into_owned()),
            };
            (sprite.at, sprite.size) = pictures[i].on_pixels();
            self.sprites[i] = Some(sprite);
        }
    }

    /// Sends the pictures at `changed` anew, each as large as it was, and
    /// the words over them, which are as heavy as what is under them asks.
    pub fn change(&mut self, queue: &wgpu::Queue, pictures: &[Placed], changed: &[usize]) {
        for i in moo3_client::image::with_words_over(pictures, changed) {
            let Some(Some(sprite)) = self.sprites.get_mut(i) else {
                continue;
            };
            let img = moo3_client::image::as_drawn(pictures, i);
            let size = |i: &Image| [i.width, i.height];
            if *img != sprite.image && size(&img) == size(&sprite.image) {
                sprite.image = img.into_owned();
                send(queue, &sprite.texture, &sprite.image);
            }
        }
    }

    /// A picture on the graphics card, not placed yet.
    fn sprite(&self, device: &wgpu::Device, queue: &wgpu::Queue, image: Image) -> Sprite {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("picture"),
            size: wgpu::Extent3d {
                width: image.width,
                height: image.height,
                depth_or_array_layers: 1,
            },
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
        send(queue, &texture, &image);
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
        Sprite {
            image,
            texture,
            place,
            placed: Default::default(),
            bind_group,
            at: [0.0; 2],
            size: [0.0; 2],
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
        if self.sprites.iter().flatten().next().is_none() {
            return;
        }
        for s in self.sprites.iter().flatten() {
            let u = PlaceUniform {
                rect: [s.at[0], s.at[1], s.size[0], s.size[1]],
                screen,
                _pad: [0.0; 2],
            };
            if s.placed.replace(Some(u)) != Some(u) {
                queue.write_buffer(&s.place, 0, bytemuck::bytes_of(&u));
            }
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
        for s in self.sprites.iter().flatten() {
            pass.set_bind_group(0, &s.bind_group, &[]);
            pass.draw(0..4, 0..1);
        }
    }
}

/// Puts `image` on its texture.
fn send(queue: &wgpu::Queue, texture: &wgpu::Texture, image: &Image) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &image.rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(image.width * 4),
            rows_per_image: Some(image.height),
        },
        texture.size(),
    );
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

/// Drawings that may be unfinished at a time.
const WAITING: usize = 2;

/// Draws the map into a window.
pub struct Renderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    painter: Painter,
    /// The star pictures, under the nebulae.
    stars: Overlay,
    overlay: Overlay,
    /// The drawings handed over last, oldest first.
    sent: VecDeque<wgpu::SubmissionIndex>,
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
        let stars = Overlay::new(&device, format);
        let overlay = Overlay::new(&device, format);
        Ok(Renderer {
            surface,
            device,
            queue,
            config,
            painter,
            stars,
            overlay,
            sent: VecDeque::new(),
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

    /// The graphic detail, and how long the map has been moving.
    pub fn set_motion(&mut self, detail: u8, seconds: f32) {
        self.painter.detail = detail;
        self.painter.time = seconds;
    }

    /// The map's stars, banners and ships, under its nebulae.
    pub fn set_stars(&mut self, pictures: &[Placed]) {
        self.stars.set(&self.device, &self.queue, pictures);
    }

    /// These of the map's stars, banners and ships look different.
    pub fn change_stars(&mut self, pictures: &[Placed], changed: &[usize]) {
        self.stars.change(&self.queue, pictures, changed);
    }

    /// These of the pictures over the map look different.
    pub fn change_overlay(&mut self, pictures: &[Placed], changed: &[usize]) {
        self.overlay.change(&self.queue, pictures, changed);
    }

    /// The pictures and text over the map.
    pub fn set_overlay(&mut self, pictures: &[Placed]) {
        self.overlay.set(&self.device, &self.queue, pictures);
    }

    pub fn draw(&mut self, camera: &Camera) {
        self.catch_up();
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f)
            | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                self.flush();
                return;
            }
            _ => {
                self.flush();
                return;
            }
        };
        let target = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("map") });
        self.painter
            .paint(&self.queue, &mut encoder, &target, camera, &mut self.stars);
        self.overlay
            .paint(&self.queue, &mut encoder, &target, camera.viewport);
        self.sent.extend(self.queue.submit([encoder.finish()]));
        self.queue.present(frame);
    }

    /// Waits until fewer than [`WAITING`] drawings are unfinished. The window
    /// takes the next one before software drawing is done with those before
    /// it, so they would pile up, each with its pictures' memory.
    fn catch_up(&mut self) {
        while self.sent.len() >= WAITING {
            let done = wgpu::PollType::Wait {
                submission_index: self.sent.pop_front(),
                timeout: None,
            };
            if let Err(e) = self.device.poll(done) {
                eprintln!("error: waiting for a drawing: {e}");
            }
        }
    }

    /// Sends on the pictures of a drawing that the window did not take: they
    /// are kept until something is submitted.
    fn flush(&self) {
        self.queue.submit([]);
    }

    /// What [`Renderer::draw`] draws, as a picture.
    pub fn picture(&mut self, camera: &Camera) -> Result<Image, String> {
        let size = [self.config.width, self.config.height];
        let (painter, stars, overlay) = (&mut self.painter, &mut self.stars, &mut self.overlay);
        let queue = &self.queue;
        read_back(
            &self.device,
            queue,
            self.config.format,
            size,
            |encoder, view| {
                painter.paint(queue, encoder, view, camera, stars);
                overlay.paint(queue, encoder, view, camera.viewport);
            },
        )
    }
}

/// Draws the map without a window and returns it as a 24-bit BMP file.
pub fn screenshot(
    scene: &Scene,
    camera: &Camera,
    detail: u8,
    stars: &[Placed],
    pictures: &[Placed],
) -> Result<Vec<u8>, String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let (_, device, queue) = adapter(&instance, None)?;
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut painter = Painter::new(&device, format);
    painter.detail = detail;
    painter.set_scene(&device, &queue, scene);
    let mut under = Overlay::new(&device, format);
    under.set(&device, &queue, stars);
    let mut overlay = Overlay::new(&device, format);
    overlay.set(&device, &queue, pictures);
    let size = camera.viewport.map(|v| v.max(1.0) as u32);
    let picture = read_back(&device, &queue, format, size, |encoder, view| {
        painter.paint(&queue, encoder, view, camera, &mut under);
        overlay.paint(&queue, encoder, view, camera.viewport);
    })?;
    Ok(bmp(&picture))
}

/// Has `paint` draw on a texture of `format` and reads it back, opaque.
fn read_back(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
    [width, height]: [u32; 2],
    paint: impl FnOnce(&mut wgpu::CommandEncoder, &wgpu::TextureView),
) -> Result<Image, String> {
    use wgpu::TextureFormat as F;
    let blue_first = match format {
        F::Rgba8Unorm | F::Rgba8UnormSrgb => false,
        F::Bgra8Unorm | F::Bgra8UnormSrgb => true,
        _ => return Err(format!("no picture of a {format:?} screen")),
    };
    let size = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("screenshot"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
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
    paint(&mut encoder, &view);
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
        size,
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
    let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
    for line in data.chunks_exact(row as usize) {
        for px in line[..width as usize * 4].chunks_exact(4) {
            let [r, g, b] = if blue_first {
                [px[2], px[1], px[0]]
            } else {
                [px[0], px[1], px[2]]
            };
            rgba.extend_from_slice(&[r, g, b, 255]);
        }
    }
    Ok(Image {
        width,
        height,
        rgba,
        words: 0,
        lift: 0,
    })
}

/// A 24-bit bottom-up BMP.
fn bmp(picture: &Image) -> Vec<u8> {
    let (width, height) = (picture.width, picture.height);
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
    for row in picture.rgba.chunks_exact(width as usize * 4).rev() {
        for px in row.chunks_exact(4) {
            out.extend_from_slice(&[px[2], px[1], px[0]]);
        }
        out.resize(out.len() + (line - width * 3) as usize, 0);
    }
    out
}
