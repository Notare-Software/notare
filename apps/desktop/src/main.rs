//! The Notare desktop editor.
//!
//! The editing canvas shows each section as its own strip, laid out by the
//! shared engraver; the notation surface paints it with Vello on the GPU,
//! or with vello_cpu when there is no usable GPU or Force CPU rendering is
//! on. Editing goes through `notare-engine`'s commands, so every change can
//! be undone.

mod app;
mod board;
#[cfg(test)]
mod cheat_sheet;
mod commands;
mod cues;
mod diagrams;
mod drums;
mod files;
#[cfg(test)]
mod gate;
#[cfg(test)]
mod gate_diagrams;
#[cfg(test)]
mod gate_drums;
#[cfg(test)]
mod gate_marks;
#[cfg(test)]
mod gate_parts;
#[cfg(test)]
mod gate_popovers;
#[cfg(test)]
mod gate_ribbon;
#[cfg(test)]
mod gate_tab;
mod icons;
mod keymaps;
mod keys;
mod menus;
mod overlays;
mod painter;
mod popovers;
mod prefs;
mod renderer;
mod ribbon;
mod shell;
mod smoke;
mod style;
mod surface;
mod ui;
mod widgets;

use std::path::PathBuf;

use std::time::Duration;

use iced::{Element, Subscription, Task, Theme, event, keyboard, system, window};
use notare_engine::input::Profile;
use notare_engine::templates::{self, Template};
use notare_vello::backend::Decision;

use app::{Editor, Message, OverlayMessage, WindowMessage};
use prefs::Preferences;

fn main() -> iced::Result {
    let args: Vec<String> = std::env::args().collect();
    let prefs = Preferences::load();
    let decision = match renderer::start(&args, &prefs) {
        renderer::Startup::Run(decision) => decision,
        renderer::Startup::Exited(code) => std::process::exit(code),
    };
    let path = args
        .iter()
        .skip(1)
        .find(|a| !a.starts_with("--"))
        .map(PathBuf::from);
    let smoke_test = args.iter().any(|a| a == "--smoke-test");
    let mut app = iced::application(
        move || boot(path.clone(), decision.clone(), prefs.clone(), smoke_test),
        Editor::update,
        view,
    )
    .title(Editor::title)
    .theme(|editor: &Editor| -> Theme { editor.look().theme() })
    .subscription(subscription)
    .default_font(style::UI)
    .window(window::Settings {
        size: iced::Size::new(1280.0, 800.0),
        min_size: Some(iced::Size::new(900.0, 560.0)),
        icon: icons::brand::window_icon(),
        ..Default::default()
    });
    for font in style::FONTS {
        app = app.font(font);
    }
    app.run()
}

fn boot(
    path: Option<PathBuf>,
    renderer: Decision,
    prefs: Preferences,
    smoke_test: bool,
) -> (Editor, Task<Message>) {
    let mut editor = Editor::new(
        templates::new_score(Template::LeadSheet, "Untitled"),
        None,
        renderer,
        prefs,
    );
    if let Some(path) = path {
        editor.open(&path);
    } else if !smoke_test {
        // No file: the Start page.
        editor.shell.start = true;
    } else {
        // Something to paint: the sample score.
        let sample = include_str!("../../../fixtures/morning-song.notare.json");
        if let Ok(loaded) = notare_model::load_str(sample) {
            editor = Editor::new(
                loaded.score,
                None,
                editor.renderer.clone(),
                editor.prefs.clone(),
            );
        }
    }
    let scale = window::latest()
        .and_then(window::scale_factor)
        .map(|v| Message::Window(WindowMessage::ScaleFactor(v)));
    let dark = system::theme()
        .map(|mode| Message::Window(WindowMessage::SystemDark(mode == iced::theme::Mode::Dark)));
    let task = if smoke_test {
        Task::batch([dark, scale]).chain(smoke::screenshot().map(Message::Smoke))
    } else {
        Task::batch([dark, scale])
    };
    (editor, task)
}

fn view(editor: &Editor) -> Element<'_, Message> {
    ui::view(editor)
}

fn subscription(editor: &Editor) -> Subscription<Message> {
    // Keys no widget took (a focused text box keeps its own keys).
    let dorico = editor.input.prefs.profile == Profile::Dorico;
    let keys = keyboard::listen()
        .with(dorico)
        .filter_map(|(dorico, event)| match event {
            keyboard::Event::KeyPressed {
                key,
                physical_key,
                modifiers,
                ..
            } => {
                let octave = dorico
                    .then(|| keys::mac_octave_below(&physical_key, modifiers))
                    .flatten();
                octave
                    .or_else(|| keys::key_press(&key, &physical_key, modifiers))
                    .map(Message::Key)
            }
            _ => None,
        });
    let window = event::listen_with(|event, status, _| match event {
        iced::Event::Window(window::Event::Rescaled(s)) => {
            Some(Message::Window(WindowMessage::ScaleFactor(s)))
        }
        iced::Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => {
            Some(Message::Window(WindowMessage::Modifiers(m)))
        }
        // A text field takes Esc for itself; one that floats closes too.
        iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(keyboard::key::Named::Escape),
            ..
        }) if status == event::Status::Captured => {
            Some(Message::Overlay(OverlayMessage::FieldEscape))
        }
        _ => None,
    });
    let theme = system::theme_changes()
        .map(|mode| Message::Window(WindowMessage::SystemDark(mode == iced::theme::Mode::Dark)));
    let mut all = vec![keys, window, theme];
    if !editor.shell.toasts.is_empty() {
        all.push(
            iced::time::every(Duration::from_millis(250))
                .map(|v| Message::Overlay(OverlayMessage::Tick(v))),
        );
    }
    Subscription::batch(all)
}
