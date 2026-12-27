//! `--smoke-test`: start the editor, take a screenshot once the window has
//! drawn, check that music was painted, and exit. The Builds workflow, which
//! is started by hand, runs it with forced CPU rendering, so the fallback path
//! is started for real.

use iced::Task;
use iced::window::{self, Screenshot};
use notare_vello::backend::Decision;

/// Waits for the first frames, then takes a screenshot of the window.
pub fn screenshot() -> Task<Screenshot> {
    // A few frames' wait: the surface paints once it knows its size.
    Task::future(async {
        std::thread::sleep(std::time::Duration::from_millis(1500));
    })
    .then(|()| window::latest())
    .and_then(window::screenshot)
}

/// Dark pixels a painted score must have at least.
const MIN_INK: usize = 2000;

/// Reports the screenshot and exits: 0 when music was painted, 1 otherwise.
pub fn finish<M>(shot: &Screenshot, renderer: &Decision) -> Task<M> {
    let ink = shot
        .rgba
        .chunks_exact(4)
        .filter(|p| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]) < 200)
        .count();
    println!(
        "smoke test: {} ({}), {}x{} window, {ink} dark pixels",
        renderer.backend.name(),
        renderer.reason,
        shot.size.width,
        shot.size.height
    );
    if ink < MIN_INK {
        eprintln!("smoke test failed: the window shows no music");
        std::process::exit(1);
    }
    iced::exit()
}
