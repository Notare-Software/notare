//! Picks the GPU or CPU backend at startup.
//!
//! Force CPU rendering comes from `--cpu-render`, `NOTARE_RENDERER=cpu`, or
//! the saved preference, in that order. `NOTARE_RENDERER=auto` overrides the
//! preference the other way, and `NOTARE_RENDERER=gpu` also accepts a
//! software GPU adapter. Otherwise the GPU is probed. When the CPU
//! backend is chosen, Iced's own UI must use tiny-skia too: Iced reads that
//! from the `ICED_BACKEND` environment variable, so the editor starts itself
//! again with it set.

use notare_vello::backend::{self, Choice, Decision};

use crate::prefs::Preferences;

/// The environment variable that forces the CPU or GPU backend.
pub const ENV: &str = "NOTARE_RENDERER";

/// Set on the restarted process: the decision already made, so it is not
/// probed twice.
const DECIDED: &str = "NOTARE_RENDERER_DECIDED";

/// What the user asked for, and where it came from.
pub fn requested(args: &[String], prefs: &Preferences) -> (Choice, &'static str) {
    let env = std::env::var(ENV).ok();
    match backend::choice_from(args, env.as_deref()) {
        Some(choice) if args.iter().any(|a| a == "--cpu-render") => (choice, "--cpu-render"),
        Some(choice) => (choice, "NOTARE_RENDERER"),
        None if prefs.force_cpu_rendering => (Choice::Cpu, "Preferences"),
        None => (Choice::Auto, "default"),
    }
}

/// The outcome of startup: either a decision to run with, or the exit code of
/// a restarted editor.
pub enum Startup {
    /// Run the editor with this backend.
    Run(Decision),
    /// The editor ran in a child process with tiny-skia; exit with its code.
    Exited(i32),
}

/// Decides the backend, restarting the editor with tiny-skia for the CPU
/// backend when Iced has not been told yet.
pub fn start(args: &[String], prefs: &Preferences) -> Startup {
    if let Ok(reason) = std::env::var(DECIDED) {
        return Startup::Run(Decision {
            backend: notare_vello::Backend::Cpu,
            reason,
        });
    }
    let (choice, source) = requested(args, prefs);
    let mut decision = backend::choose(choice);
    if choice == Choice::Cpu {
        decision.reason = format!("Force CPU rendering ({source})");
    }
    eprintln!(
        "notare: renderer: {} ({})",
        decision.backend.name(),
        decision.reason
    );
    if decision.backend == notare_vello::Backend::Cpu && std::env::var_os("ICED_BACKEND").is_none()
    {
        let Ok(exe) = std::env::current_exe() else {
            return Startup::Run(decision);
        };
        let status = std::process::Command::new(exe)
            .args(&args[1..])
            .env("ICED_BACKEND", "tiny-skia")
            .env(DECIDED, &decision.reason)
            .status();
        return match status {
            Ok(status) => Startup::Exited(status.code().unwrap_or(1)),
            // If the restart fails, carry on: Iced may still use wgpu for the
            // UI, and the canvas is on the CPU either way.
            Err(_) => Startup::Run(decision),
        };
    }
    Startup::Run(decision)
}
