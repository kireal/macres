#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
compile_error!("MacRes requires an Apple silicon Mac.");

mod agent_data;
mod archive;
mod config_lock;
mod containers;
mod control;
mod history;
mod icons;
mod insights;
mod patterns;
mod process;
mod socket;
mod swarm;
mod telemetry;
mod viewer;

mod ui;

use eframe::egui;
use std::{io, path::PathBuf, time::Duration};

const APP_ICON: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/icon.png"));

// The GUI and headless commands share one profile. Never resolve it relative
// to the working directory when a launcher supplies a missing or invalid HOME.
fn support_dir() -> io::Result<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME").ok_or(io::ErrorKind::NotFound)?);
    if !home.is_absolute() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(home.join("Library/Application Support/MacRes"))
}

struct Launch {
    theme: Option<ui::ThemeKey>,
    size: [f32; 2],
    snapshot: Option<PathBuf>,
    after: Duration,
    view: String,
    counters_only: bool,
    still: bool,
    private: bool,
}
impl Launch {
    fn read(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<Self, &'static str> {
        let mut opts = Self {
            theme: None,
            size: [1760.0, 930.0],
            snapshot: None,
            after: Duration::from_secs(10),
            view: String::new(),
            counters_only: false,
            still: false,
            private: false,
        };
        while let Some(key) = args.next() {
            match key.to_str() {
                Some("--snapshot") => opts.snapshot = args.next().map(PathBuf::from),
                Some("--after") => {
                    if let Some(seconds) = args.next().and_then(|v| v.to_str()?.parse::<u64>().ok())
                    {
                        opts.after = Duration::from_secs(seconds.clamp(1, 900));
                    }
                }
                Some("--counters-only") => opts.counters_only = true,
                Some("--still") => opts.still = true,
                Some("--private") => opts.private = true,
                Some("--theme") => {
                    opts.theme = Some(
                        args.next()
                            .and_then(|v| ui::ThemeKey::available(v.to_str()?))
                            .ok_or(ui::Skin::USAGE)?,
                    );
                }
                Some("--view") => {
                    opts.view = args
                        .next()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_ascii_lowercase()
                }
                Some("--size") => {
                    if let Some(value) = args.next()
                        && let Some((w, h)) = value.to_string_lossy().split_once('x')
                        && let (Ok(w), Ok(h)) = (w.parse::<u32>(), h.parse::<u32>())
                    {
                        opts.size = [w.clamp(740, 8000) as f32, h.clamp(480, 5000) as f32];
                    }
                }
                _ => {}
            }
        }
        Ok(opts)
    }
}

fn main() -> eframe::Result {
    // Headless commands never initialize AppKit, Metal, SSH or samplers.
    if let Some(code) = control::command().or_else(archive::cli::command) {
        std::process::exit(code);
    }

    unsafe extern "C" {
        fn mr_window_frame(frame: *mut f32) -> bool;
        fn mr_startup_error(message: *const libc::c_char);
    }
    let mut launch = Launch::read(std::env::args_os().skip(1)).unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(2)
    });
    let capture = launch.snapshot.is_some();
    let mut frame = [0., 0., launch.size[0], launch.size[1]];
    // SAFETY: AppKit reads and writes four floats synchronously on the main thread.
    let positioned = !capture && unsafe { mr_window_frame(frame.as_mut_ptr()) };
    if positioned {
        launch.size = [frame[2], frame[3]];
    }
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("MacRes")
            .with_icon(ui::window_icon())
            .with_inner_size(launch.size)
            .with_min_inner_size([740.0, 480.0])
            .with_clamp_size_to_monitor_size(!capture)
            .with_fullsize_content_view(true)
            .with_title_shown(false)
            .with_titlebar_shown(false)
            .with_resizable(true)
            .with_active(!capture)
            .with_mouse_passthrough(capture)
            .with_window_level(if capture {
                egui::WindowLevel::AlwaysOnBottom
            } else {
                egui::WindowLevel::Normal
            }),
        renderer: eframe::Renderer::Wgpu,
        centered: !positioned,
        persist_window: false,
        ..Default::default()
    };
    if positioned {
        options.viewport = options.viewport.with_position([frame[0], frame[1]]);
    }
    let result = eframe::run_native(
        "MacRes",
        options,
        Box::new(move |cc| {
            let state = cc
                .wgpu_render_state
                .as_ref()
                .ok_or("GPU initialization failed")?;
            let info = state.adapter.get_info();
            if info.backend != wgpu::Backend::Metal {
                return Err("MacRes requires Metal".into());
            }
            eprintln!("MacRes • Metal • {}", info.name);
            Ok(Box::new(ui::App::new(&cc.egui_ctx, launch)?))
        }),
    );
    if !capture
        && let Err(err) = &result
        && let Ok(text) = std::ffi::CString::new(err.to_string())
    {
        // SAFETY: the alert borrows a valid C string until it closes.
        unsafe { mr_startup_error(text.as_ptr()) }
    }
    result
}
