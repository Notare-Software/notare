//! The Notare desktop editor.
//!
//! The editing canvas shows each section as its own strip, laid out by the
//! shared engraver; the notation surface paints it with Vello on the GPU,
//! or with vello_cpu when there is no usable GPU or Force CPU rendering is
//! on. Editing goes through `notare-engine`'s commands, so every change can
//! be undone.

mod app;
mod board;
mod files;
#[cfg(test)]
mod gate;
mod keys;
mod painter;
mod prefs;
mod renderer;
mod smoke;
mod surface;
mod ui;

use std::path::PathBuf;

use iced::{Element, Subscription, Task, Theme, event, keyboard, window};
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
    iced::application(
        move || boot(path.clone(), decision.clone(), prefs.clone(), smoke_test),
        Editor::update,
        view,
    )
    .title(Editor::title)
    .theme(|_: &Editor| Theme::Light)
    .subscription(subscription)
    .window_size((1280.0, 800.0))
    .run()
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
    } else if smoke_test {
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
    let task = if smoke_test {
        scale.chain(smoke::screenshot().map(Message::Smoke))
    } else {
        scale
    };
    (editor, task)
}

fn view(editor: &Editor) -> Element<'_, Message> {
    ui::view(editor)
}

fn subscription(_: &Editor) -> Subscription<Message> {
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
    Subscription::batch([keys, scale])
}
