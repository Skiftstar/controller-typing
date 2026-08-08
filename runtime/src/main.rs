use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use anyhow::Result;
use clap::Parser;

use controller_typing_runtime::config::BindingsConfig;
use controller_typing_runtime::input::gamepad::Gamepad;
use controller_typing_runtime::input::state::ControllerState;
use controller_typing_runtime::layout::LayoutSet;
use controller_typing_runtime::output::null::NullBackend;
use controller_typing_runtime::output::OutputBackend;

#[derive(Parser, Debug)]
#[command(about = "Controller-to-keyboard/mouse daemon")]
struct Cli {
    /// Bindings config (button -> role mapping). Falls back to built-in
    /// defaults with a warning if the file doesn't exist.
    #[arg(long, default_value = "bindings.json")]
    config: PathBuf,

    /// Directory containing layout.json / symbol_layout.json /
    /// uppercase_layout.json / number_layout.json (produced by the Python
    /// tooling at the repo root).
    #[arg(long, default_value = "layout")]
    layout_dir: PathBuf,

    /// Print resolved direction/layer/action for every event and tick — the
    /// calibration tool for confirming axis-sign and face-button-naming
    /// conventions against your actual controller (see README).
    #[arg(long)]
    debug: bool,

    /// Log what would be injected instead of touching the real keyboard/mouse.
    #[arg(long)]
    dry_run: bool,
}

#[cfg(target_os = "linux")]
fn make_real_backend() -> Result<Box<dyn OutputBackend>> {
    use controller_typing_runtime::output::linux::UinputBackend;
    Ok(Box::new(UinputBackend::new()?))
}

#[cfg(target_os = "windows")]
fn make_real_backend() -> Result<Box<dyn OutputBackend>> {
    use controller_typing_runtime::output::windows::SendInputBackend;
    Ok(Box::new(SendInputBackend::new()?))
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn make_real_backend() -> Result<Box<dyn OutputBackend>> {
    anyhow::bail!("no output backend for this platform; use --dry-run")
}

fn main() -> Result<()> {
    env_logger::init();
    let args = Cli::parse();

    let config = BindingsConfig::load(&args.config)?;
    let layout = LayoutSet::load(&args.layout_dir)?;
    let tick_rate_hz = config.tick_rate_hz.max(1);

    let mut backend: Box<dyn OutputBackend> = if args.dry_run {
        log::info!("--dry-run: logging actions instead of injecting them");
        Box::new(NullBackend::new())
    } else {
        make_real_backend()?
    };

    let mut gamepad = Gamepad::new()?;
    let mut state = ControllerState::new(config, layout)?;

    let tick_duration = Duration::from_secs_f64(1.0 / tick_rate_hz as f64);
    let mut last = Instant::now();

    log::info!("controller-typing-runtime running (tick rate {tick_rate_hz}Hz)");

    loop {
        for event in gamepad.poll() {
            if args.debug {
                println!("[debug] event: {event:?}");
            }
            state.handle_event(event, backend.as_mut());
            if args.debug
                && let Some(line) = state.last_debug_line() {
                    println!("[debug] {line}  mouse_mode={}", state.mouse_mode());
                }
        }

        let now = Instant::now();
        let dt = (now - last).as_secs_f32();
        last = now;
        state.tick(dt, backend.as_mut());

        let elapsed = now.elapsed();
        if elapsed < tick_duration {
            thread::sleep(tick_duration - elapsed);
        }
    }
}
