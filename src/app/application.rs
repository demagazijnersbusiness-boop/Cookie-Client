//! Window and main loop. Frames are only drawn when something changed.

use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::{Fullscreen, Icon, Window, WindowId};

use crate::app::state::AppState;
use crate::rendering::Renderer;
use crate::settings::Store;
use crate::ui::{self, FrameStats, Ui};

/// Sent by egui (also from network threads) to ask for a new frame.
struct Repaint(Duration);

struct Graphics {
    window: Arc<Window>,
    renderer: Renderer,
    input: egui_winit::State,
}

struct App {
    ctx: egui::Context,
    state: AppState,
    ui: Ui,
    stats: FrameStats,
    graphics: Option<Graphics>,
    next_frame: Option<Instant>,
    last_frame: Instant,
    occluded: bool,
    error: Option<String>,
}

pub fn run(store: Store) -> Result<(), String> {
    let event_loop = EventLoop::<Repaint>::with_user_event()
        .build()
        .map_err(|e| format!("cannot create event loop: {e}"))?;
    let ctx = egui::Context::default();
    install_repaint_callback(&ctx, event_loop.create_proxy());
    ui::theme::apply(&ctx);

    let mut state = AppState::new(store, ctx.clone());
    state.startup();
    let mut app = App {
        ui: Ui::new(&ctx),
        state,
        ctx,
        stats: FrameStats::default(),
        graphics: None,
        next_frame: None,
        last_frame: Instant::now(),
        occluded: false,
        error: None,
    };
    event_loop.run_app(&mut app).map_err(|e| e.to_string())?;
    app.error.map_or(Ok(()), Err)
}

fn install_repaint_callback(ctx: &egui::Context, proxy: EventLoopProxy<Repaint>) {
    let proxy = std::sync::Mutex::new(proxy);
    ctx.set_request_repaint_callback(move |info| {
        if let Ok(proxy) = proxy.lock() {
            // Fails only while shutting down.
            let _ = proxy.send_event(Repaint(info.delay));
        }
    });
}

impl App {
    fn create_graphics(&mut self, event_loop: &ActiveEventLoop) -> Result<Graphics, String> {
        let attributes = Window::default_attributes()
            .with_title("Crystal Client")
            .with_inner_size(winit::dpi::LogicalSize::new(1240.0, 760.0))
            .with_min_inner_size(winit::dpi::LogicalSize::new(1000.0, 640.0))
            .with_window_icon(window_icon());
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .map_err(|e| e.to_string())?,
        );
        let renderer = Renderer::new(window.clone(), self.state.settings.vsync)?;
        self.stats.gpu = renderer.adapter_name().to_owned();
        let input = egui_winit::State::new(
            self.ctx.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            Some(renderer.max_texture_side()),
        );
        apply_fullscreen(&window, self.state.settings.fullscreen);
        Ok(Graphics {
            window,
            renderer,
            input,
        })
    }

    /// Earliest moment the FPS limit allows the next frame.
    fn frame_allowed_at(&self) -> Instant {
        let limit = self.state.settings.fps_limit.max(1);
        self.last_frame + Duration::from_secs_f64(1.0 / f64::from(limit))
    }

    fn schedule(&mut self, at: Instant) {
        let at = at.max(self.frame_allowed_at());
        self.next_frame = Some(self.next_frame.map_or(at, |current| current.min(at)));
    }

    fn redraw(&mut self, event_loop: &ActiveEventLoop) {
        let Some(graphics) = self.graphics.as_mut() else {
            return;
        };
        let started = Instant::now();
        self.stats.tick(started);
        self.last_frame = started;

        self.ctx.set_zoom_factor(self.state.settings.ui_scale);
        let input = graphics.input.take_egui_input(&graphics.window);
        let before = self.state.settings.clone();
        let output = self.ctx.run_ui(input, |root| {
            self.ui.show(root, &mut self.state, &self.stats);
        });
        graphics
            .input
            .handle_platform_output(&graphics.window, output.platform_output.clone());

        let settings = &self.state.settings;
        if settings.vsync != before.vsync {
            graphics.renderer.set_vsync(settings.vsync);
        }
        if settings.fullscreen != before.fullscreen {
            apply_fullscreen(&graphics.window, settings.fullscreen);
        }
        if *settings != before {
            self.ctx.request_repaint();
        }

        if let Err(error) = graphics.renderer.render(&self.ctx, output) {
            self.error = Some(error);
            event_loop.exit();
        }
        self.stats.cpu_ms = started.elapsed().as_secs_f32() * 1000.0;
        if self.state.exit_requested {
            event_loop.exit();
        }
    }
}

impl ApplicationHandler<Repaint> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.graphics.is_some() {
            return;
        }
        match self.create_graphics(event_loop) {
            Ok(graphics) => {
                graphics.window.request_redraw();
                self.graphics = Some(graphics);
            }
            Err(error) => {
                self.error = Some(error);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(graphics) = self.graphics.as_mut() else {
            return;
        };
        let response = graphics.input.on_window_event(&graphics.window, &event);
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                graphics.renderer.resize(size.width, size.height);
                graphics.window.request_redraw();
            }
            WindowEvent::Occluded(occluded) => {
                self.occluded = occluded;
                if !occluded {
                    graphics.window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => self.redraw(event_loop),
            _ if response.repaint => self.schedule(Instant::now()),
            _ => {}
        }
    }

    fn user_event(&mut self, _: &ActiveEventLoop, Repaint(delay): Repaint) {
        // Very long delays mean "no repaint needed".
        if let Some(at) = Instant::now().checked_add(delay) {
            self.schedule(at);
        }
    }

    fn new_events(&mut self, _: &ActiveEventLoop, _: StartCause) {
        if self.next_frame.is_some_and(|at| at <= Instant::now()) {
            self.next_frame = None;
            if let Some(graphics) = self.graphics.as_ref().filter(|_| !self.occluded) {
                graphics.window.request_redraw();
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // Sleep until the next planned frame; idle costs (almost) no CPU.
        event_loop.set_control_flow(match self.next_frame {
            Some(at) => ControlFlow::WaitUntil(at),
            None => ControlFlow::Wait,
        });
    }
}

fn apply_fullscreen(window: &Window, fullscreen: bool) {
    window.set_fullscreen(fullscreen.then_some(Fullscreen::Borderless(None)));
}

fn window_icon() -> Option<Icon> {
    let image = image::load_from_memory(ui::LOGO_PNG).ok()?.into_rgba8();
    let (width, height) = image.dimensions();
    Icon::from_rgba(image.into_raw(), width, height).ok()
}
