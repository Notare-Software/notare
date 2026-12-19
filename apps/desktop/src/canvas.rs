//! The notation canvas: a display list painted by Vello inside an Iced shader widget.
//!
//! Vello renders only the visible part of the score into a texture the size of
//! the widget, and a small pipeline copies that texture into Iced's frame.
//! Scroll to pan (Shift-scroll pans sideways), Ctrl or Cmd-scroll to zoom.

use std::sync::Arc;

use iced::keyboard;
use iced::mouse;
use iced::wgpu;
use iced::widget::shader::{self, Action, Viewport};
use iced::{Event, Rectangle, Vector};
use notare_layout::DisplayList;
use vello::kurbo::Affine;
use vello::peniko::Color;
use vello::{AaConfig, AaSupport, RenderParams, Renderer, RendererOptions, Scene};

/// Pixels per staff space at zoom 1.
const BASE_STAFF_SPACE: f32 = 10.0;
/// Pixels moved per scroll-wheel line.
const LINE_PIXELS: f32 = 40.0;

/// The canvas program. Cloning is cheap: the display list is shared.
#[derive(Debug, Clone)]
pub struct NotationCanvas {
    list: Arc<DisplayList>,
}

impl NotationCanvas {
    /// A canvas that shows `list`.
    pub fn new(list: Arc<DisplayList>) -> Self {
        NotationCanvas { list }
    }
}

/// Pan and zoom, kept by the widget between frames.
#[derive(Debug, Clone, Copy)]
pub struct View {
    /// Top-left corner of the visible area, in logical pixels at the current zoom.
    offset: Vector,
    zoom: f32,
    modifiers: keyboard::Modifiers,
}

impl Default for View {
    fn default() -> Self {
        View {
            offset: Vector::ZERO,
            zoom: 1.0,
            modifiers: keyboard::Modifiers::empty(),
        }
    }
}

impl View {
    fn staff_space(&self) -> f32 {
        BASE_STAFF_SPACE * self.zoom
    }

    /// Keeps the offset inside the score.
    fn clamp(&mut self, list: &DisplayList, bounds: Rectangle) {
        let s = self.staff_space();
        let max_x = (list.width * s - bounds.width).max(0.0);
        let max_y = (list.height * s - bounds.height).max(0.0);
        self.offset.x = self.offset.x.clamp(0.0, max_x);
        self.offset.y = self.offset.y.clamp(0.0, max_y);
    }
}

impl<Message> shader::Program<Message> for NotationCanvas {
    type State = View;
    type Primitive = NotationPrimitive;

    fn update(
        &self,
        view: &mut View,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Message>> {
        match event {
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                view.modifiers = *modifiers;
                None
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let position = cursor.position_in(bounds)?;
                let (dx, dy) = match *delta {
                    mouse::ScrollDelta::Lines { x, y } => (x * LINE_PIXELS, y * LINE_PIXELS),
                    mouse::ScrollDelta::Pixels { x, y } => (x, y),
                };
                if view.modifiers.command() {
                    // Zoom around the cursor.
                    let old = view.zoom;
                    view.zoom = (old * (1.0 + dy / 400.0)).clamp(0.25, 8.0);
                    let factor = view.zoom / old;
                    let anchor = Vector::new(position.x, position.y);
                    view.offset = (view.offset + anchor) * factor - anchor;
                } else if view.modifiers.shift() {
                    view.offset.x -= dy + dx;
                } else {
                    view.offset.x -= dx;
                    view.offset.y -= dy;
                }
                view.clamp(&self.list, bounds);
                Some(Action::request_redraw().and_capture())
            }
            _ => None,
        }
    }

    fn draw(&self, view: &View, _cursor: mouse::Cursor, _bounds: Rectangle) -> NotationPrimitive {
        NotationPrimitive {
            list: Arc::clone(&self.list),
            offset: view.offset,
            staff_space: view.staff_space(),
        }
    }
}

/// What one frame of the canvas draws.
#[derive(Debug)]
pub struct NotationPrimitive {
    list: Arc<DisplayList>,
    offset: Vector,
    staff_space: f32,
}

impl shader::Primitive for NotationPrimitive {
    type Pipeline = VelloPipeline;

    fn prepare(
        &self,
        pipeline: &mut VelloPipeline,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        let scale = viewport.scale_factor();
        let width = (bounds.width * scale).round().max(1.0) as u32;
        let height = (bounds.height * scale).round().max(1.0) as u32;
        pipeline.resize(device, width, height);

        // Only the visible part is encoded into the scene: Vello clips the rest.
        let mut scene = Scene::new();
        let transform = Affine::scale(f64::from(scale)).then_translate(
            (
                -f64::from(self.offset.x * scale),
                -f64::from(self.offset.y * scale),
            )
                .into(),
        );
        notare_vello::append_to_scene(
            &mut scene,
            &self.list,
            transform,
            f64::from(self.staff_space),
            Color::BLACK,
        );

        let renderer = pipeline
            .renderer
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Err(error) = renderer.render_to_texture(
            device,
            queue,
            &scene,
            &pipeline
                .target
                .as_ref()
                .expect("resized above")
                .storage_view,
            &RenderParams {
                base_color: Color::WHITE,
                width,
                height,
                antialiasing_method: AaConfig::Area,
            },
        ) {
            eprintln!("vello: {error}");
        }
    }

    fn draw(&self, pipeline: &VelloPipeline, render_pass: &mut wgpu::RenderPass<'_>) -> bool {
        let Some(target) = &pipeline.target else {
            return false;
        };
        render_pass.set_pipeline(&pipeline.blit);
        render_pass.set_bind_group(0, &target.bind_group, &[]);
        render_pass.draw(0..3, 0..1);
        true
    }
}

/// GPU state shared by every frame: the Vello renderer and the copy pipeline.
pub struct VelloPipeline {
    /// Vello's renderer is `Send` but not `Sync`; Iced needs pipelines to be both.
    renderer: std::sync::Mutex<Renderer>,
    blit: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    sample_format: wgpu::TextureFormat,
    target: Option<Target>,
}

struct Target {
    width: u32,
    height: u32,
    storage_view: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
}

impl shader::Pipeline for VelloPipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let renderer = Renderer::new(
            device,
            RendererOptions {
                antialiasing_support: AaSupport::area_only(),
                ..Default::default()
            },
        )
        .expect("create the Vello renderer");

        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("notare blit"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("notare blit"),
            source: wgpu::ShaderSource::Wgsl(include_str!("blit.wgsl").into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("notare blit"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let blit = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("notare blit"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("notare blit"),
            ..Default::default()
        });

        // Vello writes sRGB-encoded values. When the frame is sRGB too, sample
        // through an sRGB view so the colours are not encoded twice.
        let sample_format = if format.is_srgb() {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };

        VelloPipeline {
            renderer: std::sync::Mutex::new(renderer),
            blit,
            layout,
            sampler,
            sample_format,
            target: None,
        }
    }
}

impl VelloPipeline {
    fn resize(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        if self
            .target
            .as_ref()
            .is_some_and(|t| t.width == width && t.height == height)
        {
            return;
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("notare canvas"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[wgpu::TextureFormat::Rgba8UnormSrgb],
        });
        let storage_view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sample_view = texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.sample_format),
            ..Default::default()
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("notare canvas"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&sample_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        self.target = Some(Target {
            width,
            height,
            storage_view,
            bind_group,
        });
    }
}
