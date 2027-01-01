//! Single-window `egui-winit` runner that draws on the CPU.
//!
//! Metal's driver keeps large per-GPU-core buffers that count toward our
//! memory. Presenting IOSurfaces through CoreAnimation avoids them, and lets
//! a hidden window release every pixel buffer.

mod raster;
mod surface;

use egui::{FullOutput, ViewportBuilder, ViewportId, ViewportInfo};
use egui_winit::ActionRequested;
use std::{
    io::Cursor,
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    event::{DeviceEvent, DeviceId, StartCause, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS},
    window::{Window, WindowId},
};

// The largest side a theme pack may use. egui also makes its glyph atlas this
// wide, but only as tall as it needs to be.
const MAX_TEXTURE_SIDE: usize = 4096;
const HIDDEN_REPAINT_INTERVAL: Duration = Duration::from_millis(100);
const MISSED_REDRAW_TIMEOUT: Duration = Duration::from_millis(250);
const MIN_FRAME_INTERVAL: Duration = Duration::from_millis(16);
const SURFACE_BUSY_RETRY: Duration = Duration::from_millis(4);
const SURFACE_BUSY_MAX_WAIT: Duration = Duration::from_millis(50);

/// Decode one of our own RGBA icons.
pub fn icon_from_png(bytes: &[u8]) -> Result<egui::IconData, String> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut rgba = vec![0; reader.output_buffer_size().ok_or("icon size overflow")?];
    let info = reader.next_frame(&mut rgba).map_err(|e| e.to_string())?;
    if info.color_type != png::ColorType::Rgba {
        return Err("expected an RGBA icon".into());
    }
    rgba.truncate(info.buffer_size());
    Ok(egui::IconData {
        rgba,
        width: info.width,
        height: info.height,
    })
}

#[derive(Debug)]
enum UserEvent {
    RequestRepaint {
        when: Instant,
        cumulative_pass_nr: u64,
    },
}

struct Running {
    app: crate::ui::App,
    egui_ctx: egui::Context,
    window: Window,
    egui_winit: egui_winit::State,
    surface: surface::Surface,
    raster: raster::Rasterizer,
    viewport_info: ViewportInfo,
    actions_requested: Vec<ActionRequested>,
    pending_raw_input: egui::RawInput,
    beginning: Instant,
    show_after_paint: bool,
    next_frame_at: Option<Instant>,
    should_close: bool,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.egui_ctx.on_exit();
        self.app.on_exit();
    }
}

impl Running {
    fn is_hidden(&self) -> bool {
        !self.show_after_paint
            && (self.viewport_info.occluded == Some(true)
                || self.window.is_visible() == Some(false)
                || self.window.is_minimized() == Some(true))
    }

    fn wants_paint(&self) -> bool {
        self.actions_requested
            .iter()
            .any(ActionRequested::wants_paint)
    }

    fn run_pass(&mut self, event_loop: &ActiveEventLoop, logic_only: bool) -> Option<Duration> {
        let start = Instant::now();
        egui_winit::update_viewport_info(
            &mut self.viewport_info,
            &self.egui_ctx,
            &self.window,
            false,
        );
        let visible = !self.is_hidden();
        let mut info = self.viewport_info.clone();
        if !visible {
            info.occluded = Some(true);
        }
        let mut input = std::mem::take(&mut self.pending_raw_input);
        input.append(self.egui_winit.take_egui_input(&self.window));
        input.viewports.insert(ViewportId::ROOT, info);
        input.time = Some(self.beginning.elapsed().as_secs_f64());
        input.max_texture_side = Some(MAX_TEXTURE_SIDE);
        self.app.raw_input_hook(&self.egui_ctx, &mut input);
        let close_requested = input.viewport().close_requested();
        self.viewport_info.events.clear();

        let mut next_delay = None;
        let (platform, commands, frame) = if !logic_only && (visible || self.wants_paint()) {
            // Budget the render time inside the interval between frame starts.
            self.next_frame_at = visible.then_some(start + MIN_FRAME_INTERVAL);
            let mut out = self.egui_ctx.run_ui(input, |ui| {
                self.app.logic(ui.ctx());
                self.app.ui(ui);
            });
            let commands = out.viewport_output.remove(&ViewportId::ROOT).map(|root| {
                if root.repaint_delay < Duration::from_secs(3600 * 24) {
                    next_delay = Some(root.repaint_delay);
                }
                root.commands
            });
            (
                std::mem::take(&mut out.platform_output),
                commands,
                Some(out),
            )
        } else {
            let mut out = self.egui_ctx.run_logic(&input, |ctx| self.app.logic(ctx));
            self.pending_raw_input = input;
            (
                out.platform_output,
                out.viewport_commands.remove(&ViewportId::ROOT),
                None,
            )
        };

        if visible {
            self.egui_winit.handle_platform_output_with_event_loop(
                &self.window,
                event_loop,
                platform,
            );
        }
        let commands = commands.unwrap_or_default();
        self.should_close =
            close_requested && !commands.contains(&egui::ViewportCommand::CancelClose);
        egui_winit::process_viewport_commands(
            &self.egui_ctx,
            &mut self.viewport_info,
            commands,
            &self.window,
            &mut self.actions_requested,
        );

        // Cmd+W can hide the window during app.logic.
        let hidden = self.is_hidden();
        if hidden {
            self.surface.release();
        }
        if let Some(output) = frame {
            self.paint(output, !hidden);
            if std::mem::take(&mut self.show_after_paint) {
                self.window.set_visible(true);
            }
        }
        if !self.viewport_info.events.is_empty() || self.wants_paint() {
            Some(Duration::ZERO)
        } else {
            next_delay
        }
    }

    fn paint(&mut self, output: FullOutput, window_visible: bool) {
        let FullOutput {
            mut textures_delta,
            shapes,
            pixels_per_point,
            ..
        } = output;
        // Nothing sends the clipboard commands. egui-winit handles their keys.
        let mut screenshots = Vec::new();
        for action in self.actions_requested.drain(..) {
            if let ActionRequested::Screenshot(callback) = action {
                screenshots.push(callback);
            }
        }
        let exporting = !screenshots.is_empty();

        let clipped_primitives = self.egui_ctx.tessellate(shapes, pixels_per_point);
        self.raster.apply_textures_set(&textures_delta);

        let clear = self.app.clear_color();
        let size = self.window.inner_size();
        let (width, height) = (size.width as usize, size.height as usize);
        let raster = &self.raster;
        let tiles = raster.tiles(
            [width, height],
            pixels_per_point,
            clear,
            &clipped_primitives,
        );
        // Most pointer moves change little or nothing.
        let unchanged = self.surface.shows(&tiles) && !exporting;
        let mut draw = |fb: &mut raster::Framebuffer<'_>, old: &raster::Tiles| {
            let damage = tiles.changed_since(old);
            raster.paint(fb, pixels_per_point, clear, &clipped_primitives, &damage);
            if !screenshots.is_empty() {
                let image = Arc::new(fb.to_color_image());
                for callback in screenshots.drain(..) {
                    callback.complete(Arc::clone(&image));
                }
            }
        };
        if width > 0 && height > 0 && !unchanged {
            if window_visible
                && let Some(mut frame) = self.surface.begin_frame(size.width, size.height)
            {
                draw(&mut frame.buffer, &frame.old);
                self.window.pre_present_notify();
                frame.present(tiles);
            } else if exporting {
                // Covered windows can still be exported or mirrored.
                let mut pixels = vec![0; width * height];
                let mut fb = raster::Framebuffer {
                    pixels: &mut pixels,
                    width,
                    height,
                    stride: width,
                };
                draw(&mut fb, &raster::Tiles::default());
            }
        }

        self.raster.apply_textures_free(&textures_delta);
        textures_delta.clear();
    }
}

struct Runner<F> {
    viewport: ViewportBuilder,
    proxy: EventLoopProxy<UserEvent>,
    create_app: Option<F>,
    running: Option<Running>,
    next_repaint: Option<Instant>,
    redraw_deadline: Option<Instant>,
    surface_busy_since: Option<Instant>,
    startup_error: Option<Box<dyn std::error::Error>>,
}

impl<F> Runner<F>
where
    F: FnOnce(&egui::Context) -> std::io::Result<crate::ui::App>,
{
    fn schedule_repaint(&mut self, when: Instant) {
        self.next_repaint = Some(match self.next_repaint {
            Some(existing) => existing.min(when),
            None => when,
        });
    }

    fn run_pass(&mut self, event_loop: &ActiveEventLoop, logic_only: bool) {
        let Some(running) = &mut self.running else {
            return;
        };
        self.redraw_deadline = None;
        self.surface_busy_since = None;
        let delay = running.run_pass(event_loop, logic_only);
        if running.should_close {
            self.finish_and_exit(event_loop);
        } else if let Some(delay) = delay {
            let delay = if running.is_hidden() {
                delay.max(HIDDEN_REPAINT_INTERVAL)
            } else {
                delay
            };
            self.schedule_repaint(Instant::now() + delay);
        }
    }

    fn redraw(&mut self, event_loop: &ActiveEventLoop) {
        self.redraw_deadline = None;
        let Some(running) = &mut self.running else {
            return;
        };
        if !running.is_hidden() {
            let now = Instant::now();
            if let Some(when) = running.next_frame_at.filter(|t| *t > now) {
                self.schedule_repaint(when);
                return;
            }
            // Give WindowServer a bounded chance to release the back buffer.
            let size = running.window.inner_size();
            if !running.surface.next_ready(size.width, size.height)
                && now.duration_since(*self.surface_busy_since.get_or_insert(now))
                    < SURFACE_BUSY_MAX_WAIT
            {
                let retry = now + SURFACE_BUSY_RETRY;
                running.next_frame_at = Some(retry);
                self.schedule_repaint(retry);
                return;
            }
        }
        self.run_pass(event_loop, false);
    }

    fn check_redraw_requests(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        if self.redraw_deadline.is_some_and(|t| now >= t) {
            self.run_pass(event_loop, true);
        }
        if self.next_repaint.is_some_and(|t| now >= t)
            && let Some(running) = &self.running
        {
            self.next_repaint = None;
            if running.is_hidden() {
                self.run_pass(event_loop, false);
            } else if self.redraw_deadline.is_none() {
                // Coalesce input before waking AppKit for a drawing opportunity.
                if let Some(when) = running.next_frame_at.filter(|t| *t > now) {
                    self.next_repaint = Some(when);
                } else {
                    running.window.request_redraw();
                    self.redraw_deadline = Some(now + MISSED_REDRAW_TIMEOUT);
                }
            }
        }

        let wake = match (self.next_repaint, self.redraw_deadline) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        event_loop.set_control_flow(match wake {
            Some(when) => ControlFlow::WaitUntil(when),
            None => ControlFlow::Wait,
        });
    }

    fn finish_and_exit(&mut self, event_loop: &ActiveEventLoop) {
        self.running = None;
        event_loop.exit();
    }
}

impl<F> ApplicationHandler<UserEvent> for Runner<F>
where
    F: FnOnce(&egui::Context) -> std::io::Result<crate::ui::App>,
{
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.running.is_some() {
            return;
        }
        let Some(create_app) = self.create_app.take() else {
            return;
        };

        let egui_ctx = egui::Context::default();
        let mut builder = std::mem::take(&mut self.viewport);
        let app_icon = builder.icon.take();
        let app_title = builder.title.clone().unwrap_or_else(|| "MacRes".to_owned());
        // Show interactive windows after the first frame. Snapshots stay offscreen.
        let show_after_paint = builder.visible.replace(false).unwrap_or(true);

        let window = match egui_winit::create_window(&egui_ctx, event_loop, &builder) {
            Ok(w) => w,
            Err(err) => {
                self.startup_error = Some(Box::new(err));
                event_loop.exit();
                return;
            }
        };

        // Set the macOS Dock icon and app menu title once, then drop the 512x512 RGBA IconData.
        surface::set_app_icon(app_icon.as_deref(), &app_title);
        drop(app_icon);

        let surf = match surface::Surface::new(&window) {
            Ok(s) => s,
            Err(err) => {
                self.startup_error = Some(err.into());
                event_loop.exit();
                return;
            }
        };

        let mut viewport_info = ViewportInfo::default();
        egui_winit::update_viewport_info(&mut viewport_info, &egui_ctx, &window, true);
        {
            let ppp = egui_winit::pixels_per_point(&egui_ctx, &window);
            egui_ctx.input_mut(|i| {
                i.raw
                    .viewports
                    .insert(ViewportId::ROOT, viewport_info.clone());
                i.pixels_per_point = ppp;
                i.max_texture_side = MAX_TEXTURE_SIDE;
            });
        }

        let proxy = self.proxy.clone();
        egui_ctx.set_request_repaint_callback(move |info| {
            let when = Instant::now() + info.delay;
            let _ = proxy.send_event(UserEvent::RequestRepaint {
                when,
                cumulative_pass_nr: info.current_cumulative_pass_nr,
            });
        });

        let egui_winit = egui_winit::State::new(
            egui_ctx.clone(),
            ViewportId::ROOT,
            event_loop,
            Some(window.scale_factor() as f32),
            event_loop.system_theme(),
            Some(MAX_TEXTURE_SIDE),
        );

        let app = match create_app(&egui_ctx) {
            Ok(app) => app,
            Err(err) => {
                self.startup_error = Some(Box::new(err));
                event_loop.exit();
                return;
            }
        };

        eprintln!("MacRes • CoreAnimation • IOSurface");

        self.running = Some(Running {
            app,
            egui_ctx,
            window,
            egui_winit,
            surface: surf,
            raster: raster::Rasterizer::default(),
            viewport_info,
            actions_requested: if show_after_paint {
                Vec::new()
            } else {
                // Let a small snapshot settle its zoom before the export request.
                vec![ActionRequested::PaintWhileHidden]
            },
            pending_raw_input: egui::RawInput::default(),
            beginning: Instant::now(),
            show_after_paint,
            next_frame_at: None,
            should_close: false,
        });
        self.run_pass(event_loop, false);
        self.check_redraw_requests(event_loop);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        let UserEvent::RequestRepaint {
            when,
            cumulative_pass_nr,
        } = event;
        let current = self
            .running
            .as_ref()
            .map_or(0, |r| r.egui_ctx.cumulative_pass_nr_for(ViewportId::ROOT));
        if current == cumulative_pass_nr || current == cumulative_pass_nr + 1 {
            let when = if self.running.as_ref().is_some_and(Running::is_hidden) {
                when.max(Instant::now() + HIDDEN_REPAINT_INTERVAL)
            } else {
                when
            };
            self.schedule_repaint(when);
        }
        self.check_redraw_requests(event_loop);
    }

    fn new_events(&mut self, event_loop: &ActiveEventLoop, _cause: StartCause) {
        self.check_redraw_requests(event_loop);
    }

    fn device_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _device_id: DeviceId,
        event: DeviceEvent,
    ) {
        if let DeviceEvent::MouseMotion { delta } = event
            && let Some(running) = &mut self.running
            && running.egui_winit.on_mouse_motion(delta)
        {
            self.schedule_repaint(Instant::now());
        }
        self.check_redraw_requests(event_loop);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(running) = &mut self.running else {
            return;
        };

        let mut repaint_now = false;
        match &event {
            WindowEvent::RedrawRequested => {
                self.redraw(event_loop);
                self.check_redraw_requests(event_loop);
                return;
            }
            WindowEvent::Occluded(occluded) => {
                running.viewport_info.occluded = Some(*occluded);
                if *occluded {
                    running.surface.release();
                } else {
                    running.next_frame_at = None;
                    repaint_now = true;
                }
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                running.next_frame_at = None;
                repaint_now = true;
            }
            WindowEvent::CloseRequested => {
                running
                    .viewport_info
                    .events
                    .push(egui::ViewportEvent::Close);
                running.egui_ctx.request_repaint();
                repaint_now = true;
            }
            WindowEvent::Destroyed => {
                self.finish_and_exit(event_loop);
                return;
            }
            _ => {}
        }

        let response = running.egui_winit.on_window_event(&running.window, &event);
        if repaint_now || response.repaint {
            self.schedule_repaint(Instant::now());
        }
        self.check_redraw_requests(event_loop);
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.running = None;
    }
}

pub fn run(
    viewport: ViewportBuilder,
    create_app: impl FnOnce(&egui::Context) -> std::io::Result<crate::ui::App>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut builder = EventLoop::<UserEvent>::with_user_event();
    // Respect background launches and never activate the app for a snapshot.
    builder.with_activate_ignoring_other_apps(false);
    if viewport.visible == Some(false) {
        builder
            .with_activation_policy(ActivationPolicy::Prohibited)
            .with_default_menu(false);
    }
    let event_loop = builder.build()?;
    let proxy = event_loop.create_proxy();
    let mut runner = Runner {
        viewport,
        proxy,
        create_app: Some(create_app),
        running: None,
        next_repaint: None,
        redraw_deadline: None,
        surface_busy_since: None,
        startup_error: None,
    };
    event_loop.run_app(&mut runner)?;
    if let Some(err) = runner.startup_error {
        return Err(err);
    }
    Ok(())
}
