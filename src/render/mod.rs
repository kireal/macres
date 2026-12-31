//! Single-window `egui-winit` + pure-CPU `IOSurface` runner for macOS.
//!
//! Replaces `eframe` + `wgpu` completely so MacRes never touches Metal or OpenGL,
//! eliminating Apple `AGXMetal`'s per-GPU-core `IOAccelerator (graphics)` slab pools
//! and releasing all `IOSurface` memory (`0 B`) whenever the window is hidden or occluded.

mod raster;
mod surface;

use egui::{FullOutput, TexturesDelta, ViewportBuilder, ViewportId, ViewportInfo};
use egui_winit::ActionRequested;
use std::{
    io::Cursor,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    event::{DeviceEvent, DeviceId, StartCause, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    window::{Window, WindowId},
};

const MAX_TEXTURE_SIDE: usize = 2048;
const HIDDEN_REPAINT_INTERVAL: Duration = Duration::from_millis(100);
const MISSED_REDRAW_TIMEOUT: Duration = Duration::from_millis(250);
const MIN_FRAME_INTERVAL: Duration = Duration::from_millis(16);
const SURFACE_BUSY_RETRY: Duration = Duration::from_millis(4);
const SURFACE_BUSY_MAX_WAIT: Duration = Duration::from_millis(50);

/// Decode a PNG byte slice into `egui::IconData` (replaces `eframe::icon_data::from_png_bytes`).
pub fn icon_from_png(bytes: &[u8]) -> Result<egui::IconData, String> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or("icon size overflow")?];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    buf.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf
            .chunks_exact(3)
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::Grayscale => buf.into_iter().flat_map(|g| [g, g, g, 255]).collect(),
        png::ColorType::GrayscaleAlpha => buf
            .chunks_exact(2)
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Indexed => return Err("unexpected indexed PNG".into()),
    };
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
    window: Arc<Window>,
    egui_winit: egui_winit::State,
    surface: surface::Surface,
    raster: raster::Rasterizer,
    viewport_info: ViewportInfo,
    actions_requested: Vec<ActionRequested>,
    pending_raw_input: egui::RawInput,
    pending_deltas: TexturesDelta,
    beginning: Instant,
    is_first_frame: bool,
    should_close: bool,
    exited: bool,
    /// Temporary offscreen BGRA8 buffer used only for screenshots while hidden.
    offscreen_buf: Vec<u32>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.pending_deltas.clear();
        self.exit_once();
    }
}

impl Running {
    fn exit_once(&mut self) {
        if !self.exited {
            self.exited = true;
            self.egui_ctx.on_exit();
            self.app.on_exit();
            self.surface.release();
        }
    }

    fn is_hidden(&self) -> bool {
        self.viewport_info.occluded == Some(true)
            || self.window.is_visible() == Some(false)
            || self.window.is_minimized() == Some(true)
    }

    fn prepare_raw_input(&mut self, new_input: egui::RawInput) -> egui::RawInput {
        let mut raw_input = std::mem::take(&mut self.pending_raw_input);
        raw_input.append(new_input);
        raw_input.time = Some(self.beginning.elapsed().as_secs_f64());
        raw_input.max_texture_side = Some(MAX_TEXTURE_SIDE);
        self.app.raw_input_hook(&self.egui_ctx, &mut raw_input);
        raw_input
    }

    fn run_pass(&mut self, event_loop: &ActiveEventLoop, logic_only: bool) -> Option<Duration> {
        egui_winit::update_viewport_info(
            &mut self.viewport_info,
            &self.egui_ctx,
            &self.window,
            false,
        );

        let wants_paint_while_hidden = self
            .actions_requested
            .iter()
            .any(ActionRequested::wants_paint);
        let window_visible = self.is_first_frame || self.viewport_info.visible().unwrap_or(true);
        let should_paint = !logic_only && (window_visible || wants_paint_while_hidden);

        let mut raw_input = self.egui_winit.take_egui_input(&self.window);
        raw_input
            .viewports
            .insert(ViewportId::ROOT, self.viewport_info.clone());

        if !should_paint {
            // Release IOSurfaces whenever the window is hidden or occluded.
            if self.is_hidden() {
                self.surface.release();
            }
            let raw_input = self.prepare_raw_input(raw_input);
            let close_requested = raw_input.viewport().close_requested();
            let logic_output = self.egui_ctx.run_logic(&raw_input, |ctx| {
                self.app.logic(ctx);
            });
            self.pending_raw_input = raw_input;
            self.viewport_info.events.clear();

            self.egui_winit.handle_platform_output_with_event_loop(
                &self.window,
                event_loop,
                logic_output.platform_output,
            );

            let mut canceled = false;
            if let Some(commands) = logic_output.viewport_commands.get(&ViewportId::ROOT) {
                canceled = commands.contains(&egui::ViewportCommand::CancelClose);
            }
            if close_requested && !canceled {
                self.should_close = true;
            }
            for (id, commands) in logic_output.viewport_commands {
                if id == ViewportId::ROOT {
                    egui_winit::process_viewport_commands(
                        &self.egui_ctx,
                        &mut self.viewport_info,
                        commands,
                        &self.window,
                        &mut self.actions_requested,
                    );
                }
            }
            if !self.viewport_info.events.is_empty()
                || self
                    .actions_requested
                    .iter()
                    .any(ActionRequested::wants_paint)
            {
                return Some(Duration::ZERO);
            }
            return None;
        }

        let raw_input = self.prepare_raw_input(raw_input);
        let close_requested = raw_input.viewport().close_requested();

        let full_output: FullOutput = self.egui_ctx.run_ui(raw_input, |ui| {
            self.app.logic(ui.ctx());
            self.app.ui(ui);
        });

        let FullOutput {
            platform_output,
            textures_delta,
            shapes,
            pixels_per_point,
            mut viewport_output,
        } = full_output;

        self.pending_deltas.append(textures_delta);
        self.viewport_info.events.clear();

        if close_requested {
            let canceled = viewport_output
                .get(&ViewportId::ROOT)
                .is_some_and(|out| out.commands.contains(&egui::ViewportCommand::CancelClose));
            if !canceled {
                self.should_close = true;
            }
        }

        self.egui_winit.handle_platform_output_with_event_loop(
            &self.window,
            event_loop,
            platform_output,
        );

        let mut next_delay = None;
        // Apply any commands produced by this pass (including Screenshot / Close / WindowLevel).
        if let Some(root_out) = viewport_output.remove(&ViewportId::ROOT) {
            egui_winit::process_viewport_commands(
                &self.egui_ctx,
                &mut self.viewport_info,
                root_out.commands,
                &self.window,
                &mut self.actions_requested,
            );
            if root_out.repaint_delay < Duration::from_secs(3600 * 24) {
                next_delay = Some(root_out.repaint_delay);
            }
        }

        let mut screenshot_callbacks = Vec::new();
        self.actions_requested.retain(|cmd| {
            if let ActionRequested::Screenshot(cb) = cmd {
                screenshot_callbacks.push(cb.clone());
                false
            } else {
                true
            }
        });

        let clipped_primitives = self.egui_ctx.tessellate(shapes, pixels_per_point);
        self.raster.apply_textures_set(&self.pending_deltas);

        let clear = self.app.clear_color();
        let phys = self.window.inner_size();
        let scale = self.window.scale_factor();

        if phys.width > 0 && phys.height > 0 {
            if window_visible {
                if let Some(frame) = self.surface.begin_frame(phys.width, phys.height, scale) {
                    self.raster.paint(
                        frame.pixels,
                        frame.width,
                        frame.height,
                        frame.stride_px,
                        pixels_per_point,
                        clear,
                        &clipped_primitives,
                    );
                    if !screenshot_callbacks.is_empty() {
                        let image = Arc::new(raster::framebuffer_to_color_image(
                            frame.pixels,
                            frame.width,
                            frame.height,
                            frame.stride_px,
                        ));
                        for cb in screenshot_callbacks.drain(..) {
                            cb.complete(Arc::clone(&image));
                        }
                    }
                    self.window.pre_present_notify();
                    frame.present();
                }
            } else if !screenshot_callbacks.is_empty() {
                // Hidden window screenshot: rasterize into temporary CPU memory without
                // allocating any IOSurface, then immediately release the scratch buffer.
                let w = phys.width as usize;
                let h = phys.height as usize;
                self.offscreen_buf.resize(w * h, 0);
                self.raster.paint(
                    &mut self.offscreen_buf,
                    w,
                    h,
                    w,
                    pixels_per_point,
                    clear,
                    &clipped_primitives,
                );
                let image = Arc::new(raster::framebuffer_to_color_image(
                    &self.offscreen_buf,
                    w,
                    h,
                    w,
                ));
                self.offscreen_buf = Vec::new();
                for cb in screenshot_callbacks.drain(..) {
                    cb.complete(Arc::clone(&image));
                }
            }
        }

        self.raster.apply_textures_free(&self.pending_deltas);
        self.pending_deltas.clear();

        let mut queued_input = false;
        for action in self.actions_requested.drain(..) {
            match action {
                ActionRequested::Screenshot(_) | ActionRequested::PaintWhileHidden => {}
                ActionRequested::Cut => {
                    self.egui_winit
                        .egui_input_mut()
                        .events
                        .push(egui::Event::Cut);
                    queued_input = true;
                }
                ActionRequested::Copy => {
                    self.egui_winit
                        .egui_input_mut()
                        .events
                        .push(egui::Event::Copy);
                    queued_input = true;
                }
                ActionRequested::Paste => {
                    if let Some(contents) = self.egui_winit.clipboard_text() {
                        let contents = contents.replace("\r\n", "\n");
                        if !contents.is_empty() {
                            self.egui_winit
                                .egui_input_mut()
                                .events
                                .push(egui::Event::Paste(contents));
                            queued_input = true;
                        }
                    } else if let Some(image) = self.egui_winit.clipboard_image() {
                        self.egui_winit
                            .egui_input_mut()
                            .events
                            .push(egui::Event::PasteImage(Arc::new(image)));
                        queued_input = true;
                    }
                }
            }
        }

        if std::mem::take(&mut self.is_first_frame) {
            self.window.set_visible(true);
        }

        // If the app hid itself during this pass (e.g. Cmd+W -> CancelClose + mr_hide),
        // release IOSurface immediately instead of waiting for a later event.
        if self.is_hidden() {
            self.surface.release();
        }

        if queued_input || !self.viewport_info.events.is_empty() {
            Some(Duration::ZERO)
        } else {
            next_delay
        }
    }
}

struct Runner<F> {
    viewport: ViewportBuilder,
    centered: bool,
    proxy: Arc<Mutex<EventLoopProxy<UserEvent>>>,
    create_app: Option<F>,
    running: Option<Running>,
    next_repaint: Option<Instant>,
    redraw_deadline: Option<Instant>,
    last_present: Option<Instant>,
    surface_busy_since: Option<Instant>,
    urgent_redraw: bool,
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

    /// Returns `Some(retry_at)` when we should wait before painting the next visible frame
    /// (either to pace rapid 120Hz+ cursor events to ~60Hz or because WindowServer is still
    /// compositing the back `IOSurface`).
    fn defer_visible_present(&mut self, now: Instant) -> Option<Instant> {
        let Some(running) = &self.running else {
            return None;
        };
        if running.is_first_frame || running.is_hidden() {
            self.surface_busy_since = None;
            return None;
        }
        let phys = running.window.inner_size();
        if !self.urgent_redraw
            && let Some(last) = self.last_present
        {
            let earliest = last + MIN_FRAME_INTERVAL;
            if now < earliest {
                return Some(earliest);
            }
        }
        if !running.surface.next_ready(phys.width, phys.height) {
            let since = *self.surface_busy_since.get_or_insert(now);
            if now.saturating_duration_since(since) < SURFACE_BUSY_MAX_WAIT {
                return Some(now + SURFACE_BUSY_RETRY);
            }
        }
        self.surface_busy_since = None;
        None
    }

    fn check_redraw_requests(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();

        if let Some(when) = self.next_repaint
            && now >= when
        {
            if let Some(retry_at) = self.defer_visible_present(now) {
                self.next_repaint = Some(retry_at);
            } else {
                self.next_repaint = None;
                if let Some(running) = &mut self.running {
                    if running.is_hidden() {
                        let delay = running.run_pass(event_loop, false);
                        let close = running.should_close;
                        if close {
                            self.finish_and_exit(event_loop);
                            return;
                        }
                        if let Some(delay) = delay {
                            self.schedule_repaint(
                                Instant::now() + delay.max(HIDDEN_REPAINT_INTERVAL),
                            );
                        } else if let Some(t) = self.next_repaint {
                            self.next_repaint =
                                Some(t.max(Instant::now() + HIDDEN_REPAINT_INTERVAL));
                        }
                    } else {
                        running.window.request_redraw();
                        self.redraw_deadline
                            .get_or_insert(now + MISSED_REDRAW_TIMEOUT);
                    }
                }
            }
        }

        if let Some(deadline) = self.redraw_deadline
            && now >= deadline
        {
            self.redraw_deadline = None;
            if let Some(running) = &mut self.running {
                let delay = running.run_pass(event_loop, true);
                let close = running.should_close;
                if close {
                    self.finish_and_exit(event_loop);
                    return;
                }
                if let Some(delay) = delay {
                    self.schedule_repaint(Instant::now() + delay);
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
        if let Some(mut running) = self.running.take() {
            running.exit_once();
        }
        event_loop.exit();
    }
}

fn prepare_viewport_builder(
    mut builder: ViewportBuilder,
    centered: bool,
    event_loop: &ActiveEventLoop,
) -> ViewportBuilder {
    let clamp = builder.clamp_size_to_monitor_size.unwrap_or(true);
    if clamp && let Some(size) = builder.inner_size {
        let mut max_size = egui::Vec2::ZERO;
        for monitor in event_loop.available_monitors() {
            let logical = monitor.size().to_logical::<f32>(monitor.scale_factor());
            max_size = max_size.max(egui::vec2(logical.width, logical.height));
        }
        if max_size != egui::Vec2::ZERO {
            builder = builder.with_inner_size(size.min(max_size));
        }
    }
    if centered
        && builder.position.is_none()
        && let Some(monitor) = event_loop
            .primary_monitor()
            .or_else(|| event_loop.available_monitors().next())
    {
        let logical = monitor.size().to_logical::<f32>(monitor.scale_factor());
        let inner = builder.inner_size.unwrap_or(egui::vec2(800.0, 600.0));
        if logical.width > 0.0 && logical.height > 0.0 {
            builder = builder.with_position([
                (logical.width - inner.x) * 0.5,
                (logical.height - inner.y) * 0.5,
            ]);
        }
    }
    builder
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
        egui_ctx.set_embed_viewports(false);
        egui_ctx.options_mut(|o| {
            o.max_passes = std::num::NonZeroUsize::new(2).unwrap();
        });

        let mut builder =
            prepare_viewport_builder(self.viewport.clone(), self.centered, event_loop);
        let app_icon = builder.icon.take();
        let app_title = builder.title.clone().unwrap_or_else(|| "MacRes".to_owned());
        // Keep hidden until the first frame is rasterized to avoid a white flash on startup.
        builder = builder.with_visible(false);

        let window = match egui_winit::create_window(&egui_ctx, event_loop, &builder) {
            Ok(w) => Arc::new(w),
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

        let proxy = Arc::clone(&self.proxy);
        egui_ctx.set_request_repaint_callback(move |info| {
            let when = Instant::now() + info.delay;
            let _ = proxy.lock().unwrap().send_event(UserEvent::RequestRepaint {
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

        let mut running = Running {
            app,
            egui_ctx,
            window,
            egui_winit,
            surface: surf,
            raster: raster::Rasterizer::new(),
            viewport_info,
            actions_requested: Vec::new(),
            pending_raw_input: egui::RawInput::default(),
            pending_deltas: TexturesDelta::default(),
            beginning: Instant::now(),
            is_first_frame: true,
            should_close: false,
            exited: false,
            offscreen_buf: Vec::new(),
        };

        // Paint the first frame immediately before revealing the window.
        let delay = running.run_pass(event_loop, false);
        let close = running.should_close;
        self.last_present = Some(Instant::now());
        self.running = Some(running);
        if close {
            self.finish_and_exit(event_loop);
            return;
        }
        if let Some(delay) = delay {
            self.schedule_repaint(Instant::now() + delay);
        }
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
        if self.running.is_none() {
            return;
        }

        if matches!(event, WindowEvent::RedrawRequested) {
            self.redraw_deadline = None;
            let now = Instant::now();
            if let Some(retry_at) = self.defer_visible_present(now) {
                self.schedule_repaint(retry_at);
                self.check_redraw_requests(event_loop);
                return;
            }
            let Some(running) = &mut self.running else {
                return;
            };
            let delay = running.run_pass(event_loop, false);
            let close = running.should_close;
            self.urgent_redraw = false;
            self.surface_busy_since = None;
            self.last_present = Some(Instant::now());
            if close {
                self.finish_and_exit(event_loop);
                return;
            }
            if let Some(delay) = delay {
                self.schedule_repaint(Instant::now() + delay);
            }
            self.check_redraw_requests(event_loop);
            return;
        }

        let Some(running) = &mut self.running else {
            return;
        };

        let mut repaint_now = false;
        match &event {
            WindowEvent::Occluded(occluded) => {
                running.viewport_info.occluded = Some(*occluded);
                if *occluded {
                    running.surface.release();
                } else {
                    self.urgent_redraw = true;
                    repaint_now = true;
                }
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                self.urgent_redraw = true;
                repaint_now = true;
            }
            WindowEvent::CloseRequested => {
                if running.should_close {
                    self.finish_and_exit(event_loop);
                    return;
                }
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
        if let Some(mut running) = self.running.take() {
            running.exit_once();
        }
    }
}

pub fn run(
    viewport: ViewportBuilder,
    centered: bool,
    create_app: impl FnOnce(&egui::Context) -> std::io::Result<crate::ui::App>,
) -> Result<(), Box<dyn std::error::Error>> {
    let event_loop = EventLoop::<UserEvent>::with_user_event().build()?;
    let proxy = Arc::new(Mutex::new(event_loop.create_proxy()));
    let mut runner = Runner {
        viewport,
        centered,
        proxy,
        create_app: Some(create_app),
        running: None,
        next_repaint: None,
        redraw_deadline: None,
        last_present: None,
        surface_busy_since: None,
        urgent_redraw: false,
        startup_error: None,
    };
    event_loop.run_app(&mut runner)?;
    if let Some(err) = runner.startup_error {
        return Err(err);
    }
    Ok(())
}
