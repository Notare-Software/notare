//! The notation surface: a widget that paints a [`Frame`] with the GPU or the
//! CPU backend and reports mouse input.
//!
//! The app owns everything the surface shows. A [`Painter`] builds the frame
//! for the surface's size, and mouse input comes back as [`SurfaceEvent`]s
//! for the app's `update`. The GPU path is an Iced shader widget that renders
//! with Vello into a texture; the CPU path is an Iced canvas that shows a
//! pixel buffer painted by vello_cpu. Both paint the same frame.

use std::cell::RefCell;
use std::fmt;
use std::sync::Arc;

use iced::advanced::graphics::geometry::Image as CanvasImage;
use iced::keyboard;
use iced::mouse;
use iced::wgpu;
use iced::widget::canvas;
use iced::widget::shader::{self, Viewport};
use iced::widget::{Canvas, Shader};
use iced::{Element, Event, Length, Point, Rectangle, Size};
use notare_vello::Frame;
use vello::peniko::Color;
use vello::{AaConfig, AaSupport, RenderParams, Renderer, RendererOptions};

pub use notare_vello::Backend;

/// Builds what the surface shows.
pub trait Painter: Send + Sync {
    /// The frame for a surface of `width` by `height` physical pixels, at
    /// `scale` physical pixels per logical pixel.
    fn frame(&self, width: u32, height: u32, scale: f32) -> Frame;

    /// Changes whenever the frame would change; the CPU path repaints only
    /// then.
    fn key(&self) -> u64;
}

/// Mouse input on the surface, in logical pixels from its top left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SurfaceEvent {
    /// A button went down.
    Pressed {
        /// Where.
        at: Point,
        /// Which button.
        button: mouse::Button,
        /// Modifiers held.
        modifiers: keyboard::Modifiers,
    },
    /// A button went up.
    Released {
        /// Where.
        at: Point,
        /// Which button.
        button: mouse::Button,
    },
    /// The pointer moved over the surface.
    Moved {
        /// Where.
        at: Point,
    },
    /// The pointer left the surface.
    Left,
    /// The wheel or trackpad scrolled, in logical pixels.
    Scrolled {
        /// Where.
        at: Point,
        /// Horizontal amount.
        dx: f32,
        /// Vertical amount.
        dy: f32,
        /// Modifiers held.
        modifiers: keyboard::Modifiers,
    },
    /// The surface changed size (logical pixels).
    Resized(Size),
}

/// Pixels per scroll-wheel line.
const LINE_PIXELS: f32 = 40.0;

type OnEvent<M> = Arc<dyn Fn(SurfaceEvent) -> Option<M> + Send + Sync>;

/// The surface widget's program, for either backend.
pub struct Surface<M> {
    painter: Arc<dyn Painter>,
    on_event: OnEvent<M>,
    /// Physical pixels per logical pixel, for the CPU path's image.
    scale: f32,
}

impl<M> Clone for Surface<M> {
    fn clone(&self) -> Self {
        Surface {
            painter: Arc::clone(&self.painter),
            on_event: Arc::clone(&self.on_event),
            scale: self.scale,
        }
    }
}

impl<M> fmt::Debug for Surface<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Surface")
            .field("scale", &self.scale)
            .finish()
    }
}

/// Builds the surface widget for a backend.
pub fn surface<'a, M: 'a + Clone>(
    backend: Backend,
    painter: Arc<dyn Painter>,
    scale: f32,
    on_event: impl Fn(SurfaceEvent) -> Option<M> + Send + Sync + 'static,
) -> Element<'a, M> {
    let program = Surface {
        painter,
        on_event: Arc::new(on_event),
        scale,
    };
    match backend {
        Backend::Gpu => Shader::new(program)
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
        Backend::Cpu => Canvas::new(program)
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
    }
}

/// Kept by the widget between frames.
#[derive(Default)]
pub struct State {
    modifiers: keyboard::Modifiers,
    size: Option<Size>,
    /// The CPU path's last image and the key and size it was painted for.
    image: RefCell<Option<(u64, u32, u32, iced::widget::image::Handle)>>,
}

impl<M> Surface<M> {
    /// Turns an Iced event into a surface event.
    fn translate(
        &self,
        state: &mut State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<M> {
        let mut out = Vec::new();
        if state.size != Some(bounds.size()) {
            state.size = Some(bounds.size());
            out.push(SurfaceEvent::Resized(bounds.size()));
        }
        match event {
            Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => state.modifiers = *m,
            Event::Mouse(mouse::Event::ButtonPressed(button)) => {
                if let Some(at) = cursor.position_in(bounds) {
                    out.push(SurfaceEvent::Pressed {
                        at,
                        button: *button,
                        modifiers: state.modifiers,
                    });
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(button)) => {
                let at = cursor
                    .position()
                    .map(|p| Point::new(p.x - bounds.x, p.y - bounds.y))
                    .unwrap_or_default();
                out.push(SurfaceEvent::Released {
                    at,
                    button: *button,
                });
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => match cursor.position_in(bounds) {
                Some(at) => out.push(SurfaceEvent::Moved { at }),
                None => {
                    // Drags keep reporting outside the surface.
                    if let Some(p) = cursor.position() {
                        out.push(SurfaceEvent::Moved {
                            at: Point::new(p.x - bounds.x, p.y - bounds.y),
                        });
                    }
                }
            },
            Event::Mouse(mouse::Event::CursorLeft) => out.push(SurfaceEvent::Left),
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                if let Some(at) = cursor.position_in(bounds) {
                    let (dx, dy) = match *delta {
                        mouse::ScrollDelta::Lines { x, y } => (x * LINE_PIXELS, y * LINE_PIXELS),
                        mouse::ScrollDelta::Pixels { x, y } => (x, y),
                    };
                    out.push(SurfaceEvent::Scrolled {
                        at,
                        dx,
                        dy,
                        modifiers: state.modifiers,
                    });
                }
            }
            _ => {}
        }
        // One message per event is all Iced takes; a resize goes first and the
        // app sees the rest on the next event.
        let mut messages = out.into_iter().filter_map(|e| (self.on_event)(e));
        messages.next()
    }
}

impl<M> canvas::Program<M> for Surface<M> {
    type State = State;

    fn update(
        &self,
        state: &mut State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<M>> {
        let message = self.translate(state, event, bounds, cursor)?;
        let capture = matches!(
            event,
            Event::Mouse(mouse::Event::WheelScrolled { .. } | mouse::Event::ButtonPressed(_))
        );
        let action = canvas::Action::publish(message);
        Some(if capture {
            action.and_capture()
        } else {
            action
        })
    }

    fn draw(
        &self,
        state: &State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let width = (bounds.width * self.scale).round().max(1.0) as u32;
        let height = (bounds.height * self.scale).round().max(1.0) as u32;
        let key = self.painter.key();
        let mut cached = state.image.borrow_mut();
        let fresh =
            matches!(&*cached, Some((k, w, h, _)) if *k == key && *w == width && *h == height);
        if !fresh {
            let frame = self.painter.frame(width, height, self.scale);
            let image = notare_vello::cpu::render_frame(&frame);
            let handle =
                iced::widget::image::Handle::from_rgba(image.width, image.height, image.rgba);
            *cached = Some((key, width, height, handle));
        }
        let handle = cached.as_ref().expect("painted above").3.clone();
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        frame.draw_image(
            Rectangle::new(Point::ORIGIN, bounds.size()),
            CanvasImage::new(handle).filter_method(iced::widget::image::FilterMethod::Nearest),
        );
        vec![frame.into_geometry()]
    }
}

impl<M> shader::Program<M> for Surface<M> {
    type State = State;
    type Primitive = SurfacePrimitive;

    fn update(
        &self,
        state: &mut State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<shader::Action<M>> {
        let message = self.translate(state, event, bounds, cursor)?;
        let capture = matches!(
            event,
            Event::Mouse(mouse::Event::WheelScrolled { .. } | mouse::Event::ButtonPressed(_))
        );
        let action = shader::Action::publish(message);
        Some(if capture {
            action.and_capture()
        } else {
            action
        })
    }

    fn draw(&self, _state: &State, _cursor: mouse::Cursor, _bounds: Rectangle) -> SurfacePrimitive {
        SurfacePrimitive {
            painter: Arc::clone(&self.painter),
        }
    }
}

/// What one GPU frame draws.
pub struct SurfacePrimitive {
    painter: Arc<dyn Painter>,
}

impl fmt::Debug for SurfacePrimitive {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SurfacePrimitive")
    }
}

impl shader::Primitive for SurfacePrimitive {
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

        let frame = self.painter.frame(width, height, scale);
        let scene = frame.to_scene();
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
                base_color: frame.background,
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

/// White, for the canvas background.
pub const PAPER: Color = Color::WHITE;
