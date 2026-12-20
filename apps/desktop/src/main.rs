//! The Notare desktop editor.
//!
//! Opens one score and draws it with the shared core: `notare-layout`
//! produces the display list, and the notation surface paints it with Vello
//! on the GPU, or with vello_cpu when there is no usable GPU or Force CPU
//! rendering is on.

mod prefs;
mod renderer;
mod smoke;
mod surface;

use std::sync::Arc;

use iced::widget::{checkbox, column, container, row, text};
use iced::{Element, Length, Point, Size, Task, Theme, Vector};
use notare_layout::DisplayList;
use notare_vello::backend::Decision;
use notare_vello::{Frame, Layer};

use prefs::Preferences;
use surface::{Painter, SurfaceEvent};

const SAMPLE: &str = include_str!("../../../fixtures/morning-song.notare.json");

/// Pixels per staff space at zoom 1.
const BASE_STAFF_SPACE: f32 = 10.0;

fn main() -> iced::Result {
    let args: Vec<String> = std::env::args().collect();
    let prefs = Preferences::load();
    let decision = match renderer::start(&args, &prefs) {
        renderer::Startup::Run(decision) => decision,
        renderer::Startup::Exited(code) => std::process::exit(code),
    };
    let path = args.iter().skip(1).find(|a| !a.starts_with("--")).cloned();
    let smoke_test = args.iter().any(|a| a == "--smoke-test");
    iced::application(
        move || Editor::boot(path.clone(), decision.clone(), prefs.clone(), smoke_test),
        Editor::update,
        Editor::view,
    )
    .title(Editor::title)
    .theme(Editor::theme)
    .window_size((960.0, 640.0))
    .run()
}

struct Editor {
    path: Option<String>,
    result: Result<Summary, String>,
    renderer: Decision,
    prefs: Preferences,
    camera: Camera,
    size: Size,
    scale: f32,
}

struct Summary {
    title: String,
    instruments: Vec<String>,
    arrangement: Vec<String>,
    list: Arc<DisplayList>,
}

/// Pan and zoom.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Camera {
    /// Top-left corner of the visible area, in logical pixels at the current zoom.
    offset: Vector,
    zoom: f32,
}

impl Camera {
    fn staff_space(&self) -> f32 {
        BASE_STAFF_SPACE * self.zoom
    }

    /// Keeps the offset inside the score.
    fn clamp(&mut self, list: &DisplayList, size: Size) {
        let s = self.staff_space();
        let max_x = (list.width * s - size.width).max(0.0);
        let max_y = (list.height * s - size.height).max(0.0);
        self.offset.x = self.offset.x.clamp(0.0, max_x);
        self.offset.y = self.offset.y.clamp(0.0, max_y);
    }
}

#[derive(Debug, Clone)]
enum Message {
    Surface(SurfaceEvent),
    ForceCpu(bool),
    Smoke(iced::window::Screenshot),
}

impl Editor {
    fn boot(
        path: Option<String>,
        renderer: Decision,
        prefs: Preferences,
        smoke_test: bool,
    ) -> (Self, Task<Message>) {
        let json = match &path {
            Some(path) => std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}")),
            None => Ok(SAMPLE.to_owned()),
        };
        let result = json.and_then(|json| summarize(&json));
        let editor = Editor {
            path,
            result,
            renderer,
            prefs,
            camera: Camera {
                offset: Vector::ZERO,
                zoom: 1.0,
            },
            size: Size::ZERO,
            scale: 1.0,
        };
        let task = iced::window::latest()
            .and_then(iced::window::scale_factor)
            .map(|s| Message::Surface(SurfaceEvent::Resized(Size::new(-1.0, s))));
        let task = if smoke_test {
            task.chain(smoke::screenshot().map(Message::Smoke))
        } else {
            task
        };
        (editor, task)
    }

    fn title(&self) -> String {
        match &self.result {
            Ok(summary) => format!("{} - Notare", summary.title),
            Err(_) => "Notare".to_owned(),
        }
    }

    fn theme(&self) -> Theme {
        Theme::Light
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Surface(SurfaceEvent::Resized(size)) if size.width < 0.0 => {
                // The window's scale factor, sent once at startup.
                self.scale = size.height;
            }
            Message::Surface(event) => {
                let Ok(summary) = &self.result else {
                    return Task::none();
                };
                match event {
                    SurfaceEvent::Resized(size) => self.size = size,
                    SurfaceEvent::Scrolled {
                        at,
                        dx,
                        dy,
                        modifiers,
                    } => scroll(&mut self.camera, at, dx, dy, modifiers),
                    _ => {}
                }
                self.camera.clamp(&summary.list, self.size);
            }
            Message::Smoke(shot) => return smoke::finish(&shot, &self.renderer),
            Message::ForceCpu(on) => {
                self.prefs.force_cpu_rendering = on;
                if let Err(e) = self.prefs.save() {
                    eprintln!("notare: could not save preferences: {e}");
                }
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let source = self
            .path
            .as_deref()
            .unwrap_or("built-in sample (morning-song)");
        let settings = row![
            text(format!(
                "Renderer: {} ({})",
                self.renderer.backend.name(),
                self.renderer.reason
            ))
            .size(12),
            checkbox(self.prefs.force_cpu_rendering)
                .label("Force CPU rendering (next start)")
                .on_toggle(Message::ForceCpu)
                .text_size(12),
        ]
        .spacing(16);
        match &self.result {
            Ok(summary) => column![
                container(
                    column![
                        text(&summary.title).size(22),
                        text(format!(
                            "{} · {} · {}",
                            summary.instruments.join(", "),
                            summary.arrangement.join(" → "),
                            source
                        ))
                        .size(13),
                        settings,
                    ]
                    .spacing(4)
                )
                .padding([12, 16]),
                surface::surface(
                    self.renderer.backend,
                    Arc::new(ListPainter {
                        list: Arc::clone(&summary.list),
                        camera: self.camera,
                    }),
                    self.scale,
                    |e| Some(Message::Surface(e)),
                ),
            ]
            .into(),
            Err(error) => container(
                column![
                    text("Could not open the score").size(28),
                    text(format!("{source}: {error}")),
                    settings,
                ]
                .spacing(12),
            )
            .padding(24)
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
        }
    }
}

/// Scroll to pan (Shift-scroll pans sideways), Ctrl or Cmd-scroll to zoom
/// around the pointer.
fn scroll(camera: &mut Camera, at: Point, dx: f32, dy: f32, modifiers: iced::keyboard::Modifiers) {
    if modifiers.command() {
        let old = camera.zoom;
        camera.zoom = (old * (1.0 + dy / 400.0)).clamp(0.25, 8.0);
        let factor = camera.zoom / old;
        let anchor = Vector::new(at.x, at.y);
        camera.offset = (camera.offset + anchor) * factor - anchor;
    } else if modifiers.shift() {
        camera.offset.x -= dy + dx;
    } else {
        camera.offset.x -= dx;
        camera.offset.y -= dy;
    }
}

/// Paints one display list under a camera.
struct ListPainter {
    list: Arc<DisplayList>,
    camera: Camera,
}

impl Painter for ListPainter {
    fn frame(&self, width: u32, height: u32, scale: f32) -> Frame {
        let mut frame = Frame::new(width, height, surface::PAPER);
        frame.push(Layer::List {
            list: Arc::clone(&self.list),
            origin: (
                -f64::from(self.camera.offset.x * scale),
                -f64::from(self.camera.offset.y * scale),
            ),
            staff_space: f64::from(self.camera.staff_space() * scale),
            ink: vello::peniko::Color::BLACK,
        });
        frame
    }

    fn key(&self) -> u64 {
        let c = self.camera;
        (u64::from(c.offset.x.to_bits()) << 32 | u64::from(c.offset.y.to_bits()))
            ^ u64::from(c.zoom.to_bits()).rotate_left(17)
            ^ Arc::as_ptr(&self.list) as u64
    }
}

fn summarize(json: &str) -> Result<Summary, String> {
    let score = notare_model::load_str(json)
        .map_err(|e| e.to_string())?
        .score;
    let list = notare_layout::layout_panorama(&score, &notare_layout::Options::default());
    Ok(Summary {
        title: score
            .info
            .title
            .clone()
            .unwrap_or_else(|| "Untitled".to_owned()),
        instruments: score.instruments.iter().map(|i| i.name.clone()).collect(),
        arrangement: score
            .arrangement
            .iter()
            .filter_map(|e| score.sections.get(&e.section_id))
            .map(|s| s.name.clone())
            .collect(),
        list: Arc::new(list),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summarizes_the_sample() {
        let summary = super::summarize(super::SAMPLE).unwrap();
        assert_eq!(summary.title, "Morning Song");
        assert_eq!(summary.arrangement.len(), 4);
    }

    #[test]
    fn cpu_painter_draws_the_score() {
        let summary = super::summarize(super::SAMPLE).unwrap();
        let painter = ListPainter {
            list: summary.list,
            camera: Camera {
                offset: Vector::ZERO,
                zoom: 1.0,
            },
        };
        let image = notare_vello::cpu::render_frame(&painter.frame(400, 200, 1.0));
        let ink = image.rgba.chunks_exact(4).filter(|p| p[0] < 128).count();
        assert!(ink > 1000, "{ink}");
    }
}
