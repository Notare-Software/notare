//! The Notare desktop editor.
//!
//! The editing canvas shows each section as its own strip, laid out by the
//! shared engraver; the notation surface paints it with Vello on the GPU,
//! or with vello_cpu when there is no usable GPU or Force CPU rendering is
//! on. Editing goes through `notare-engine`'s commands, so every change can
//! be undone.

mod app;
mod board;
mod commands;
mod files;
#[cfg(test)]
mod gate;
#[cfg(test)]
mod gate_ribbon;
mod icons;
mod keys;
mod menus;
mod overlays;
mod painter;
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
use notare_engine::templates::{self, Template};
use notare_vello::backend::Decision;

use app::{Editor, Message};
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
        .map(Message::ScaleFactor);
    let dark = system::theme().map(|mode| Message::SystemDark(mode == iced::theme::Mode::Dark));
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
    let keys = keyboard::listen().filter_map(|event| match event {
        keyboard::Event::KeyPressed {
            key,
            physical_key,
            modifiers,
            ..
        } => {
            if key == keyboard::Key::Named(keyboard::key::Named::Space) && !modifiers.command() {
                return Some(Message::Space(true));
            }
            keys::key_press(&key, &physical_key, modifiers).map(Message::Key)
        }
        keyboard::Event::KeyReleased {
            key: keyboard::Key::Named(keyboard::key::Named::Space),
            ..
        } => Some(Message::Space(false)),
        _ => None,
    });
    let scale = event::listen_with(|event, _, _| match event {
        iced::Event::Window(window::Event::Rescaled(s)) => Some(Message::ScaleFactor(s)),
        _ => None,
    });
    let theme =
        system::theme_changes().map(|mode| Message::SystemDark(mode == iced::theme::Mode::Dark));
    let mut all = vec![keys, scale, theme];
    if !editor.shell.toasts.is_empty() {
        all.push(iced::time::every(Duration::from_millis(250)).map(Message::Tick));
    }
    Subscription::batch(all)
}
