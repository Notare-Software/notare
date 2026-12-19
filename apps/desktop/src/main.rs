//! The Notare desktop editor.
//!
//! Phase 0 opens one score and draws it with the shared core: `notare-layout`
//! produces the display list and Vello paints it inside an Iced shader widget.

mod canvas;

use std::sync::Arc;

use iced::widget::{column, container, shader, text};
use iced::{Element, Length, Task, Theme};

const SAMPLE: &str = include_str!("../../../fixtures/morning-song.notare.json");

fn main() -> iced::Result {
    iced::application(Editor::boot, Editor::update, Editor::view)
        .title(Editor::title)
        .theme(Editor::theme)
        .window_size((960.0, 640.0))
        .run()
}

struct Editor {
    path: Option<String>,
    result: Result<Summary, String>,
}

struct Summary {
    title: String,
    instruments: Vec<String>,
    arrangement: Vec<String>,
    canvas: canvas::NotationCanvas,
}

#[derive(Debug, Clone)]
enum Message {}

impl Editor {
    fn boot() -> (Self, Task<Message>) {
        let path = std::env::args().nth(1);
        let json = match &path {
            Some(path) => std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}")),
            None => Ok(SAMPLE.to_owned()),
        };
        let result = json.and_then(|json| summarize(&json));
        (Editor { path, result }, Task::none())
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
        match message {}
    }

    fn view(&self) -> Element<'_, Message> {
        let source = self
            .path
            .as_deref()
            .unwrap_or("built-in sample (morning-song)");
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
                    ]
                    .spacing(4)
                )
                .padding([12, 16]),
                shader(summary.canvas.clone())
                    .width(Length::Fill)
                    .height(Length::Fill),
            ]
            .into(),
            Err(error) => container(
                column![
                    text("Could not open the score").size(28),
                    text(format!("{source}: {error}")),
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
        canvas: canvas::NotationCanvas::new(Arc::new(list)),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn summarizes_the_sample() {
        let summary = super::summarize(super::SAMPLE).unwrap();
        assert_eq!(summary.title, "Morning Song");
        assert_eq!(summary.arrangement.len(), 4);
    }
}
