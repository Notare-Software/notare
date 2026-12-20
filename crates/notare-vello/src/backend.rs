//! Choosing between the GPU and CPU backends.
//!
//! At startup the editor calls [`choose`]. Unless CPU rendering is forced, it
//! asks wgpu for an adapter and checks that Vello can create its renderer on
//! it. A missing adapter, a failing device, or a software adapter (Mesa
//! lavapipe, WARP) means the CPU backend: [`vello_cpu`] is built for the CPU,
//! while Vello's GPU compute shaders running on a software adapter are slow.

use vello::{AaSupport, Renderer, RendererOptions, wgpu};

/// Which painter draws the notation canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    /// Vello on wgpu.
    Gpu,
    /// vello_cpu into a pixel buffer.
    Cpu,
}

impl Backend {
    /// A short name for logs and Help › About.
    pub fn name(self) -> &'static str {
        match self {
            Backend::Gpu => "GPU (Vello on wgpu)",
            Backend::Cpu => "CPU (vello_cpu)",
        }
    }
}

/// What the user asked for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Choice {
    /// Use the GPU when it works.
    #[default]
    Auto,
    /// Force CPU rendering: skip the GPU check.
    Cpu,
    /// Prefer the GPU, accepting a software adapter (for testing, and for
    /// machines where lavapipe or WARP is fast enough).
    Gpu,
}

/// The backend in use and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    /// The backend.
    pub backend: Backend,
    /// Why, for the log and Help › About: the adapter's name, or what failed.
    pub reason: String,
}

/// Checks that Vello can run on a hardware GPU. Returns the adapter's name and
/// graphics API, or why it cannot.
pub fn probe_gpu() -> Result<String, String> {
    probe(false)
}

/// [`probe_gpu`], optionally accepting a software adapter.
pub fn probe(allow_software: bool) -> Result<String, String> {
    pollster::block_on(async {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::from_env_or_default());
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                ..Default::default()
            })
            .await
            .map_err(|_| "no GPU adapter found".to_owned())?;
        let info = adapter.get_info();
        let name = format!("{} ({:?})", info.name, info.backend);
        if info.device_type == wgpu::DeviceType::Cpu && !allow_software {
            return Err(format!("only a software adapter: {name}"));
        }
        let (device, _queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("notare renderer probe"),
                ..Default::default()
            })
            .await
            .map_err(|e| format!("{name} refused a device ({e})"))?;
        Renderer::new(
            &device,
            RendererOptions {
                antialiasing_support: AaSupport::area_only(),
                num_init_threads: std::num::NonZeroUsize::new(1),
                ..Default::default()
            },
        )
        .map_err(|e| format!("Vello cannot run on {name} ({e})"))?;
        Ok(name)
    })
}

/// Picks the backend for a choice, probing the GPU when allowed.
pub fn choose(choice: Choice) -> Decision {
    choose_with(choice, || probe(choice == Choice::Gpu))
}

/// [`choose`] with a given GPU probe, for tests.
pub fn choose_with(choice: Choice, probe: impl FnOnce() -> Result<String, String>) -> Decision {
    match choice {
        Choice::Cpu => Decision {
            backend: Backend::Cpu,
            reason: "Force CPU rendering is on".into(),
        },
        Choice::Auto | Choice::Gpu => match probe() {
            Ok(adapter) => Decision {
                backend: Backend::Gpu,
                reason: adapter,
            },
            Err(why) => Decision {
                backend: Backend::Cpu,
                reason: why,
            },
        },
    }
}

/// Reads the Force CPU rendering request from the command line
/// (`--cpu-render`) and the environment (`NOTARE_RENDERER=cpu`).
/// `NOTARE_RENDERER=auto` overrides the saved preference the other way, and
/// `gpu` also accepts a software GPU adapter.
/// Returns `None` when neither says anything.
pub fn choice_from(args: &[String], env: Option<&str>) -> Option<Choice> {
    if args.iter().any(|a| a == "--cpu-render") {
        return Some(Choice::Cpu);
    }
    match env.map(str::to_ascii_lowercase).as_deref() {
        Some("cpu") => Some(Choice::Cpu),
        Some("auto") => Some(Choice::Auto),
        Some("gpu") => Some(Choice::Gpu),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forced_cpu_skips_the_probe() {
        let d = choose_with(Choice::Cpu, || panic!("probed"));
        assert_eq!(d.backend, Backend::Cpu);
    }

    #[test]
    fn falls_back_when_the_probe_fails() {
        let d = choose_with(Choice::Auto, || Err("no GPU adapter".into()));
        assert_eq!(d.backend, Backend::Cpu);
        assert_eq!(d.reason, "no GPU adapter");
        let d = choose_with(Choice::Auto, || Ok("Test GPU (Vulkan)".into()));
        assert_eq!(d.backend, Backend::Gpu);
    }

    #[test]
    fn flag_and_environment() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            choice_from(&args(&["x", "--cpu-render"]), None),
            Some(Choice::Cpu)
        );
        assert_eq!(choice_from(&args(&[]), Some("CPU")), Some(Choice::Cpu));
        assert_eq!(choice_from(&args(&[]), Some("gpu")), Some(Choice::Gpu));
        assert_eq!(choice_from(&args(&[]), Some("auto")), Some(Choice::Auto));
        assert_eq!(choice_from(&args(&[]), Some("")), None);
        assert_eq!(choice_from(&args(&[]), None), None);
    }
}
