//! Window layout: icon rail, top bar, page area, status bar and drop target.

mod pages;
mod skin;
pub mod theme;
mod widgets;

use std::path::PathBuf;
use std::time::Instant;

use egui::{Align2, Color32, Sense, vec2};

use crate::app::state::{AppState, Screen};

use theme::*;
use widgets::{Icon, rail_button};

pub const LOGO_PNG: &[u8] = include_bytes!("../../assets/icons/cookie.png");
const PLUS_PNG: &[u8] = include_bytes!("../../assets/icons/cookie-plus.png");
const BROKEN_PNG: &[u8] = include_bytes!("../../assets/icons/cookie-broken.png");
const HERO_JPG: &[u8] = include_bytes!("../../assets/art/hero.jpg");

/// Seconds the tab popup stays.
const POPUP: f32 = 1.2;

/// 0 to 1, shooting a little past 1 on the way.
fn pop(t: f32) -> f32 {
    let u = t - 1.0;
    1.0 + 2.7 * u * u * u + 1.7 * u * u
}

/// Cheap frame statistics for the optional overlay.
#[derive(Default)]
pub struct FrameStats {
    pub cpu_ms: f32,
    pub fps: u32,
    pub gpu: String,
    frames: u32,
    window_start: Option<Instant>,
}

impl FrameStats {
    pub fn tick(&mut self, now: Instant) {
        let start = *self.window_start.get_or_insert(now);
        self.frames += 1;
        let elapsed = now.duration_since(start).as_secs_f32();
        if elapsed >= 1.0 {
            self.fps = (self.frames as f32 / elapsed).round() as u32;
            self.frames = 0;
            self.window_start = Some(now);
        }
    }
}

pub struct Ui {
    pub logo: egui::TextureHandle,
    pub plus: egui::TextureHandle,
    pub broken: egui::TextureHandle,
    pub hero: egui::TextureHandle,
    accent: usize,
    tab: Option<Screen>,
    switched: Instant,
}

fn texture(
    ctx: &egui::Context,
    name: &str,
    bytes: &[u8],
    options: egui::TextureOptions,
) -> egui::TextureHandle {
    let image = image::load_from_memory(bytes)
        .expect("embedded image is valid")
        .into_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    ctx.load_texture(
        name,
        egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw()),
        options,
    )
}

fn extension(path: &std::path::Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

impl Ui {
    pub fn new(ctx: &egui::Context) -> Self {
        let smooth = egui::TextureOptions::LINEAR;
        Self {
            logo: texture(ctx, "logo", LOGO_PNG, smooth),
            plus: texture(ctx, "plus", PLUS_PNG, smooth),
            broken: texture(ctx, "broken", BROKEN_PNG, smooth),
            hero: texture(ctx, "hero", HERO_JPG, smooth),
            accent: 0,
            tab: None,
            switched: Instant::now(),
        }
    }

    pub fn show(&mut self, root: &mut egui::Ui, app: &mut AppState, stats: &FrameStats) {
        let ctx = root.ctx().clone();
        app.poll(&ctx);
        app.poll_news();
        // A locked accent (from the event pass) falls back to Cookie.
        let wanted = if app.owns_accent(app.settings.accent) {
            app.settings.accent
        } else {
            0
        };
        if self.accent != wanted {
            self.accent = wanted;
            theme::set_accent(&ctx, wanted);
        }
        if let Some(interval) = app.repaint_interval() {
            ctx.request_repaint_after(interval);
        }

        egui::Panel::left("rail")
            .exact_size(66.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(SIDEBAR)
                    .inner_margin(egui::Margin::symmetric(11, 12)),
            )
            .show(root, |ui| self.rail(ui, app));

        egui::Panel::top("topbar")
            .exact_size(54.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(SIDEBAR)
                    .inner_margin(egui::Margin::symmetric(18, 9)),
            )
            .show(root, |ui| self.top_bar(ui, app));

        if app.job.is_some() || app.running.is_some() {
            egui::Panel::bottom("status")
                .exact_size(52.0)
                .resizable(false)
                .frame(egui::Frame::new().fill(SIDEBAR).inner_margin(10.0))
                .show(root, |ui| self.status_bar(ui, app));
        }

        // A new tab fades in from below and a popup names it.
        if self.tab != Some(app.screen) {
            if self.tab.is_some() {
                self.switched = Instant::now();
            }
            self.tab = Some(app.screen);
        }
        let age = self.switched.elapsed().as_secs_f32();
        let enter = (age / 0.28).min(1.0);

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BACKGROUND).inner_margin(22.0))
            .show(root, |ui| {
                self.banners(ui, app);
                ui.add_space((1.0 - pop(enter)).max(-0.2) * 40.0);
                ui.multiply_opacity(0.15 + 0.85 * enter);
                egui::ScrollArea::vertical()
                    .id_salt(app.screen as u8)
                    .auto_shrink(false)
                    .show(ui, |ui| pages::show(ui, app, self));
            });
        if age < POPUP {
            self.popup(&ctx, app.screen, age);
            ctx.request_repaint();
        }

        self.drop_target(&ctx, app);

        if app.settings.show_stats {
            egui::Area::new(egui::Id::unique("stats"))
                .anchor(egui::Align2::RIGHT_BOTTOM, [-10.0, -10.0])
                .interactable(false)
                .show(&ctx, |ui| {
                    widgets::card().show(ui, |ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        ui.monospace(format!("{} FPS | {:.2} ms", stats.fps, stats.cpu_ms));
                        ui.small(&stats.gpu);
                    });
                });
        }
    }

    fn popup(&self, ctx: &egui::Context, screen: Screen, age: f32) {
        let name = match screen {
            Screen::Home => "Home",
            Screen::Play => "Installations",
            Screen::Versions => "Versions",
            Screen::Mods => "Mods",
            Screen::Modpacks => "Modpacks",
            Screen::Multiplayer => "Servers",
            Screen::Cosmetics => "Wardrobe",
            Screen::Accounts => "Accounts",
            Screen::Settings => "Settings",
            Screen::Pass => "2027 Event Pass",
            Screen::Plus => "Crystal+",
            Screen::Friends => "Friends",
            Screen::Staff => "Staff",
        };
        let shown = pop((age / 0.25).min(1.0)) * ((POPUP - age) / 0.25).clamp(0.0, 1.0);
        egui::Area::new(egui::Id::unique("tab-popup"))
            .anchor(Align2::CENTER_BOTTOM, [0.0, 50.0 - 74.0 * shown])
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                widgets::card().show(ui, |ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                    ui.horizontal(|ui| {
                        ui.add(egui::Image::new((self.logo.id(), vec2(22.0, 22.0))));
                        ui.label(egui::RichText::new(name).font(heavy(15.0)));
                    });
                });
            });
    }

    fn rail(&self, ui: &mut egui::Ui, app: &mut AppState) {
        ui.spacing_mut().item_spacing.y = 5.0;
        ui.add(egui::Image::new((self.logo.id(), vec2(44.0, 44.0))));
        ui.add_space(10.0);
        let entries = [
            (Screen::Home, Icon::Home, "Home"),
            (Screen::Play, Icon::Play, "Installations"),
            (Screen::Mods, Icon::Mods, "Mods"),
            (Screen::Modpacks, Icon::Packs, "Modpacks"),
            (Screen::Versions, Icon::Versions, "Versions"),
            (Screen::Multiplayer, Icon::Servers, "Servers"),
            (Screen::Cosmetics, Icon::Cosmetics, "Wardrobe"),
            (Screen::Friends, Icon::Friends, "Friends"),
            (Screen::Pass, Icon::Pass, "2027 Event Pass"),
            (Screen::Plus, Icon::Plus, "Crystal+ and codes"),
        ];
        for (screen, icon, label) in entries {
            if rail_button(ui, icon, label, app.screen == screen).clicked() {
                app.go_to(screen, ui.ctx());
            }
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            if rail_button(
                ui,
                Icon::Settings,
                "Settings",
                app.screen == Screen::Settings,
            )
            .clicked()
            {
                app.go_to(Screen::Settings, ui.ctx());
            }
            if !app.role().is_empty()
                && rail_button(ui, Icon::Staff, "Staff", app.screen == Screen::Staff).clicked()
            {
                app.go_to(Screen::Staff, ui.ctx());
            }
        });
    }

    fn top_bar(&self, ui: &mut egui::Ui, app: &mut AppState) {
        ui.horizontal_centered(|ui| {
            ui.label(egui::RichText::new("Crystal Client").font(heavy(17.0)));
            if app.is_plus() {
                ui.add(egui::Image::new((self.plus.id(), vec2(22.0, 22.0))))
                    .on_hover_text("Crystal+ is active");
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Account chip.
                let profile = app.profile().cloned();
                let name = profile
                    .as_ref()
                    .map_or("Sign in".to_owned(), |p| p.name.clone());
                let width = 58.0 + name.len() as f32 * 8.0;
                let (rect, response) =
                    ui.allocate_exact_size(vec2(width.max(100.0), 36.0), Sense::click());
                let fill = if response.hovered() {
                    PANEL_HOVER
                } else {
                    PANEL
                };
                ui.painter().rect_filled(rect, 9, fill);
                let face = egui::Rect::from_min_size(rect.min + vec2(7.0, 6.0), vec2(24.0, 24.0));
                match profile
                    .and_then(|p| p.skin_url)
                    .and_then(|url| app.skin(&url))
                {
                    Some(picture) => skin::head(ui.painter(), &picture, face),
                    None => {
                        ui.painter().rect_filled(face, 4, BORDER);
                    }
                }
                ui.painter().text(
                    face.right_center() + vec2(10.0, 0.0),
                    Align2::LEFT_CENTER,
                    name,
                    heavy(13.0),
                    TEXT,
                );
                if response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    app.go_to(Screen::Accounts, ui.ctx());
                }
                let role = app.role();
                if !role.is_empty() {
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(role.to_uppercase())
                            .font(heavy(12.0))
                            .color(GOLD),
                    );
                }
                // Balance.
                if let Some(cookies) = app.cookie.as_ref().map(|c| c.cookies) {
                    ui.add_space(6.0);
                    if widgets::button(ui, &format!("{cookies} crystals")).clicked() {
                        app.go_to(Screen::Plus, ui.ctx());
                    }
                    ui.add(egui::Image::new((self.logo.id(), vec2(22.0, 22.0))));
                }
            });
        });
    }

    /// Dropping a mod always asks first: a mod is a program.
    fn drop_target(&self, ctx: &egui::Context, app: &mut AppState) {
        let (hovering, dropped) = ctx.input(|i| {
            let dropped: Vec<PathBuf> = i
                .raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect();
            (!i.raw.hovered_files.is_empty(), dropped)
        });
        for path in dropped {
            match extension(&path).as_str() {
                "jar" => app.pending_mods.push(path),
                "mrpack" => app.install_pack(crate::app::state::PackSource::File(path)),
                "png" => {
                    app.pick_skin(&path);
                    app.go_to(Screen::Cosmetics, ctx);
                }
                _ => app.notice = Some("Only .jar, .mrpack and skin .png files work here.".into()),
            }
        }
        if !hovering && app.pending_mods.is_empty() {
            return;
        }
        let names: Vec<String> = app
            .pending_mods
            .iter()
            .filter_map(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .collect();
        egui::Modal::new(egui::Id::unique("mod-warning"))
            .backdrop_color(Color32::from_black_alpha(200))
            .frame(widgets::card().inner_margin(26.0))
            .show(ctx, |ui| {
                ui.set_width(380.0);
                ui.vertical_centered(|ui| {
                    ui.add(egui::Image::new((self.broken.id(), vec2(150.0, 150.0))));
                    ui.label(
                        egui::RichText::new("This can be dangerous")
                            .font(heavy(22.0))
                            .color(DANGER),
                    );
                    ui.label(
                        "A mod is a program that runs on your PC. A bad one can steal your \
                         account or damage files. Only add mods from makers you trust.",
                    );
                    ui.add_space(8.0);
                    if names.is_empty() {
                        ui.colored_label(MUTED, "Drop the file to continue.");
                        return;
                    }
                    ui.colored_label(MUTED, names.join(", "));
                    ui.colored_label(MUTED, format!("Goes into: {}", app.instance().name));
                    ui.add_space(8.0);
                    if widgets::primary_button(ui, "Cancel", "", vec2(260.0, 40.0), true).clicked()
                    {
                        app.pending_mods.clear();
                    }
                    if widgets::button(ui, "I trust it, add the mod").clicked() {
                        let files = std::mem::take(&mut app.pending_mods);
                        app.import_mods(files);
                        app.mods_tab_installed = true;
                        app.go_to(Screen::Mods, ui.ctx());
                    }
                });
            });
    }

    fn status_bar(&self, ui: &mut egui::Ui, app: &mut AppState) {
        ui.horizontal_centered(|ui| {
            ui.add(egui::Image::new((self.logo.id(), vec2(28.0, 28.0))));
            if let Some(job) = &app.job {
                ui.label(egui::RichText::new(&job.title).font(heavy(13.0)));
                ui.colored_label(MUTED, &job.detail);
                match job.fraction {
                    Some(fraction) => {
                        let bar = egui::ProgressBar::new(fraction)
                            .show_percentage()
                            .fill(accent(ui.ctx()));
                        ui.add(bar.desired_width(ui.available_width()));
                    }
                    None => {
                        ui.spinner();
                    }
                }
            } else if let Some(name) = &app.running {
                ui.colored_label(SUCCESS, format!("Minecraft is running: {name}"));
            }
        });
    }

    /// Errors, success messages and the crash screen.
    fn banners(&self, ui: &mut egui::Ui, app: &mut AppState) {
        if let Some(a) = app.announcement.clone().filter(|a| a.id != app.dismissed) {
            let color = accent(ui.ctx());
            widgets::card()
                .stroke(egui::Stroke::new(2.0, color))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!("{}  {}", a.role.to_uppercase(), a.by))
                                .font(heavy(13.0))
                                .color(GOLD),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if widgets::button(ui, "Dismiss").clicked() {
                                app.dismissed = a.id;
                            }
                        });
                    });
                    ui.add(egui::Label::new(egui::RichText::new(a.text).font(heavy(20.0))).wrap());
                });
            ui.add_space(8.0);
        }
        for (text, color, is_error) in [
            (app.notice.clone(), DANGER, true),
            (app.message.clone(), SUCCESS, false),
        ] {
            let Some(text) = text else { continue };
            widgets::panel(ui, |ui| {
                ui.horizontal(|ui| {
                    if widgets::button(ui, "Dismiss").clicked() {
                        if is_error {
                            app.notice = None
                        } else {
                            app.message = None
                        }
                    }
                    ui.add(egui::Label::new(egui::RichText::new(text).color(color)).wrap());
                });
            });
            ui.add_space(8.0);
        }
        if let Some(log) = app.crash.clone() {
            widgets::panel(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::Image::new((self.broken.id(), vec2(34.0, 34.0))));
                    ui.colored_label(DANGER, "Minecraft crashed");
                    if widgets::button(ui, "Copy log").clicked() {
                        ui.ctx().copy_text(log.clone());
                    }
                    if widgets::button(ui, "Close").clicked() {
                        app.crash = None;
                    }
                });
                egui::ScrollArea::vertical()
                    .id_salt("crash")
                    .max_height(140.0)
                    .show(ui, |ui| ui.monospace(&log));
            });
            ui.add_space(8.0);
        }
    }
}
