//! Application state. Slow work runs on threads that send back a closure.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::auth::{self, Session};
use crate::content::{Instance, Loader, companion, modpack, modrinth, mods, new_id};
use crate::minecraft::{install, launch, manifest};
use crate::networking::server_status::{self, ServerStatus};
use crate::service;
use crate::settings::{Accounts, ServerEntry, Settings, Store};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Home,
    Play,
    Versions,
    Mods,
    Modpacks,
    Multiplayer,
    Cosmetics,
    Accounts,
    Settings,
    Pass,
    Plus,
    Friends,
    Staff,
}

/// The fields of the staff page.
#[derive(Default)]
pub struct StaffForm {
    pub message: String,
    pub to: String,
    pub everyone: bool,
    pub crystals: u32,
    pub days: u32,
}

/// How often announcements and gifts are fetched.
const NEWS_EVERY: Duration = Duration::from_secs(15);

type Update = Box<dyn FnOnce(&mut AppState, &egui::Context) + Send>;

/// Lets a worker thread change the state on the UI thread.
#[derive(Clone)]
pub struct Remote {
    sender: Sender<Update>,
    ctx: egui::Context,
}

impl Remote {
    pub fn send(&self, update: impl FnOnce(&mut AppState, &egui::Context) + Send + 'static) {
        // Fails only while the app is closing.
        if self.sender.send(Box::new(update)).is_ok() {
            self.ctx.request_repaint();
        }
    }
}

/// The one install/login task that can run at a time.
pub struct Job {
    pub title: String,
    pub detail: String,
    pub fraction: Option<f32>,
}

pub enum PingState {
    Idle,
    Loading,
    Online(ServerStatus),
    Failed(String),
}

pub struct ServerRow {
    pub entry: ServerEntry,
    pub ping: PingState,
    pub request: u64,
    pub icon: Option<egui::TextureHandle>,
}

#[derive(Default)]
pub struct ServerForm {
    pub name: String,
    pub address: String,
    pub editing: Option<usize>,
    pub error: Option<String>,
}

#[derive(Default)]
pub struct Browser {
    pub text: String,
    pub category: usize,
    pub sort: usize,
    pub page: usize,
    pub hits: Vec<modrinth::Hit>,
    pub loading: bool,
    pub error: Option<String>,
    pub searched: bool,
    request: u64,
}

/// A skin file that is previewed before it is uploaded.
pub struct SkinDraft {
    pub file: String,
    pub bytes: Vec<u8>,
    pub image: std::sync::Arc<egui::ColorImage>,
}

pub struct AppState {
    /// Dropped mods that wait for the "this can be dangerous" answer.
    pub pending_mods: Vec<PathBuf>,
    pub skins: HashMap<String, Option<std::sync::Arc<egui::ColorImage>>>,
    pub skin_draft: Option<SkinDraft>,
    pub skin_slim: bool,
    pub turn: (f32, f32),
    pub cookie: Option<service::Me>,
    pub cookie_token: Option<String>,
    pub cookie_error: Option<String>,
    pub cookie_busy: bool,
    pub staff: StaffForm,
    pub announcement: Option<service::Announcement>,
    /// The announcement the user closed.
    pub dismissed: i64,
    seen_gifts: std::collections::HashSet<i64>,
    next_news: std::time::Instant,
    pub friends: Vec<service::Friend>,
    pub code_input: String,
    pub friend_input: String,
    pub screen: Screen,
    pub settings: Settings,
    pub store: Store,
    pub instances: Vec<Instance>,
    pub accounts: Accounts,
    pub session: Option<std::sync::Arc<Session>>,
    pub manifest: std::sync::Arc<manifest::Manifest>,
    pub manifest_error: Option<String>,
    pub news: Vec<manifest::News>,
    pub job: Option<Job>,
    /// Name of the installation that is running.
    pub running: Option<String>,
    pub crash: Option<String>,
    pub notice: Option<String>,
    pub message: Option<String>,
    pub mods: Vec<mods::Installed>,
    pub mod_browser: Browser,
    pub pack_browser: Browser,
    pub mods_tab_installed: bool,
    pub servers: Vec<ServerRow>,
    pub form: ServerForm,
    pub direct_address: String,
    pub images: HashMap<String, Option<egui::TextureHandle>>,
    pub new_name: String,
    pub new_loader: Loader,
    pub version_filter: [bool; 4],
    pub version_search: String,
    pub selected_version: String,
    pub exit_requested: bool,
    next_request: u64,
    remote: Remote,
    receiver: Receiver<Update>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl AppState {
    pub fn new(store: Store, ctx: egui::Context) -> Self {
        let (settings, w1) = store.load_settings();
        let (servers, w2) = store.load_servers();
        let (mut instances, w3) = store.load_instances();
        let (accounts, w4) = store.load_accounts();
        if instances.is_empty() {
            instances.push(Instance {
                id: "cookie".into(),
                name: "Crystal FPS".into(),
                game_version: "26.4".into(),
                loader: Loader::Fabric,
                last_played: 0,
                wants_performance_mods: true,
            });
        }
        let (sender, receiver) = channel();
        let mut state = Self {
            pending_mods: Vec::new(),
            skins: HashMap::new(),
            skin_draft: None,
            skin_slim: false,
            turn: (0.45, 0.12),
            cookie: None,
            cookie_token: None,
            cookie_error: None,
            cookie_busy: false,
            staff: StaffForm::default(),
            announcement: None,
            dismissed: 0,
            seen_gifts: Default::default(),
            next_news: std::time::Instant::now(),
            friends: Vec::new(),
            code_input: String::new(),
            friend_input: String::new(),
            screen: Screen::Home,
            settings,
            store,
            instances,
            accounts,
            session: None,
            manifest: Default::default(),
            manifest_error: None,
            news: Vec::new(),
            job: None,
            running: None,
            crash: None,
            notice: w1.or(w2).or(w3).or(w4),
            message: None,
            mods: Vec::new(),
            mod_browser: Browser::default(),
            pack_browser: Browser::default(),
            mods_tab_installed: false,
            servers: servers.into_iter().map(ServerRow::new).collect(),
            form: ServerForm::default(),
            direct_address: String::new(),
            images: HashMap::new(),
            new_name: String::new(),
            new_loader: Loader::Fabric,
            version_filter: [true, false, false, false],
            version_search: String::new(),
            selected_version: String::new(),
            exit_requested: false,
            next_request: 0,
            remote: Remote { sender, ctx },
            receiver,
        };
        state.select(&state.settings.selected_instance.clone());
        state
    }

    /// Network things that should be there right after opening.
    pub fn startup(&mut self) {
        self.load_manifest();
        self.spawn(|remote| {
            if let Ok(news) = manifest::news() {
                remote.send(move |app, _| app.news = news);
            }
        });
        let selected = self.accounts.selected.clone();
        if !selected.is_empty() {
            self.sign_in(Some(selected));
        }
    }

    pub fn load_manifest(&mut self) {
        self.manifest_error = None;
        self.spawn(|remote| {
            let result = manifest::fetch();
            remote.send(|app, _| match result {
                Ok(manifest) => {
                    app.selected_version = manifest.latest.clone();
                    app.manifest = manifest.into();
                }
                Err(error) => app.manifest_error = Some(error),
            });
        });
    }

    fn spawn(&self, work: impl FnOnce(Remote) + Send + 'static) {
        let remote = self.remote.clone();
        std::thread::spawn(move || work(remote));
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(update) = self.receiver.try_recv() {
            update(self, ctx);
        }
    }

    pub fn go_to(&mut self, screen: Screen, ctx: &egui::Context) {
        let entered = self.screen != screen;
        self.screen = screen;
        self.message = None;
        if !entered {
            return;
        }
        match screen {
            Screen::Multiplayer => self.refresh_all(ctx),
            Screen::Mods => {
                self.refresh_mods();
                if !self.mod_browser.searched {
                    self.search(false);
                }
            }
            Screen::Modpacks if !self.pack_browser.searched => self.search(true),
            Screen::Friends => self.cookie_call("/v1/friends", None, ""),
            Screen::Home | Screen::Pass | Screen::Plus => self.refresh_cookie(),
            _ => {}
        }
    }

    // ---- installations ----

    pub fn instance(&self) -> &Instance {
        let id = &self.settings.selected_instance;
        self.instances
            .iter()
            .find(|i| &i.id == id)
            .unwrap_or(&self.instances[0])
    }

    pub fn data_dir(&self) -> PathBuf {
        self.store.data_dir(&self.settings.data_dir)
    }

    pub fn instance_dir(&self) -> PathBuf {
        self.instance().dir(&self.data_dir())
    }

    pub fn select(&mut self, id: &str) {
        let id = if self.instances.iter().any(|i| i.id == id) {
            id.to_owned()
        } else {
            self.instances[0].id.clone()
        };
        if self.settings.selected_instance != id {
            self.settings.selected_instance = id;
            self.save_settings();
        }
        // Search results belong to one version and loader.
        self.mod_browser.searched = false;
        self.mod_browser.hits.clear();
        self.refresh_mods();
    }

    pub fn create_instance(&mut self) {
        let version = self.selected_version.clone();
        if version.is_empty() {
            return;
        }
        let name = match self.new_name.trim() {
            "" => format!("{} {version}", self.new_loader.label()),
            name => name.to_owned(),
        };
        let id = new_id(&name, &self.instances);
        self.instances.push(Instance {
            id: id.clone(),
            name: name.clone(),
            game_version: version,
            loader: self.new_loader,
            ..Default::default()
        });
        self.new_name.clear();
        self.save_instances();
        self.select(&id);
        self.message = Some(format!("Installation '{name}' created and selected."));
    }

    /// Removes it from the list; the folder with worlds stays on disk.
    pub fn delete_instance(&mut self, id: &str) {
        if self.instances.len() > 1 && self.job.is_none() {
            self.instances.retain(|i| i.id != id);
            self.save_instances();
            self.select(&self.settings.selected_instance.clone());
        }
    }

    // ---- jobs ----

    /// Returns false when something else is still running.
    fn start_job(&mut self, title: &str) -> bool {
        if self.job.is_some() {
            self.notice = Some("Wait until the current task is done.".into());
            return false;
        }
        self.job = Some(Job {
            title: title.into(),
            detail: String::new(),
            fraction: None,
        });
        self.crash = None;
        true
    }

    fn progress(remote: &Remote, detail: String, fraction: Option<f32>) {
        remote.send(move |app, _| {
            if let Some(job) = &mut app.job {
                job.detail = detail;
                job.fraction = fraction;
            }
        });
    }

    fn finish_job(&mut self, result: Result<String, String>) {
        self.job = None;
        match result {
            Ok(text) => self.message = Some(text),
            Err(error) => {
                tracing::error!("{error}");
                self.notice = Some(error);
            }
        }
        self.refresh_mods();
    }

    // ---- account ----

    /// `None` opens the browser; `Some(uuid)` signs in silently.
    pub fn sign_in(&mut self, uuid: Option<String>) {
        if !self.start_job("Signing in") {
            return;
        }
        self.spawn(move |remote| {
            let status = |text: &str| Self::progress(&remote, text.to_owned(), None);
            let result = match &uuid {
                Some(uuid) => auth::refresh(uuid, &status),
                None => auth::login(&status),
            };
            remote.send(|app, _| match result {
                Ok(session) => {
                    let name = session.profile.name.clone();
                    app.signed_in(session);
                    app.finish_job(Ok(format!("Signed in as {name}")));
                }
                Err(error) => app.finish_job(Err(error)),
            });
        });
    }

    fn signed_in(&mut self, session: Session) {
        self.accounts
            .profiles
            .retain(|p| p.uuid != session.profile.uuid);
        self.accounts.profiles.push(session.profile.clone());
        self.accounts.selected = session.profile.uuid.clone();
        let other = self
            .cookie
            .as_ref()
            .is_some_and(|c| c.name != session.profile.name);
        if other {
            self.forget_cookie();
        }
        self.session = Some(session.into());
        self.save_accounts();
        if self.cookie_token.is_none() {
            self.connect_cookie();
        }
    }

    // ---- skins ----

    pub fn pick_skin(&mut self, path: &std::path::Path) {
        let loaded = std::fs::metadata(path)
            .ok()
            .filter(|m| m.len() <= 1 << 20)
            .and_then(|_| std::fs::read(path).ok())
            .ok_or_else(|| "Cannot read that skin file.".to_owned())
            .and_then(|bytes| auth::check_skin(&bytes).map(|picture| (bytes, picture)));
        match loaded {
            Ok((bytes, picture)) => {
                self.skin_draft = Some(SkinDraft {
                    file: path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    bytes,
                    image: std::sync::Arc::new(egui::ColorImage::from_rgba_unmultiplied(
                        [picture.width() as usize, picture.height() as usize],
                        picture.as_raw(),
                    )),
                });
                self.skin_slim = self.profile().is_some_and(|p| p.slim);
            }
            Err(error) => self.notice = Some(error),
        }
    }

    /// `true` uploads the previewed file, `false` goes back to the default skin.
    pub fn change_skin(&mut self, upload: bool) {
        let Some(session) = self.session.clone() else {
            self.notice = Some("Sign in first, then change your skin.".into());
            return;
        };
        let draft = self.skin_draft.as_ref().map(|d| d.bytes.clone());
        let slim = self.skin_slim;
        if (upload && draft.is_none()) || !self.start_job("Changing skin") {
            return;
        }
        self.spawn(move |remote| {
            let result = match draft {
                Some(bytes) if upload => auth::upload_skin(&session.access_token, &bytes, slim),
                _ => auth::reset_skin(&session.access_token),
            };
            remote.send(|app, _| match result {
                Ok(profile) => {
                    app.accounts
                        .profiles
                        .iter_mut()
                        .filter(|p| p.uuid == profile.uuid)
                        .for_each(|p| *p = profile.clone());
                    app.save_accounts();
                    app.skin_draft = None;
                    app.finish_job(Ok("Skin changed. Everyone sees it now.".into()));
                }
                Err(error) => app.finish_job(Err(error)),
            });
        });
    }

    /// The raw pixels of a skin or cape, downloaded on first use.
    pub fn skin(&mut self, url: &str) -> Option<std::sync::Arc<egui::ColorImage>> {
        if let Some(found) = self.skins.get(url) {
            return found.clone();
        }
        self.skins.insert(url.to_owned(), None);
        if url.starts_with("https://") {
            let url = url.to_owned();
            self.spawn(move |remote| {
                if let Some(picture) = load_picture(&url) {
                    remote.send(move |app, _| {
                        app.skins.insert(url, Some(picture.into()));
                    });
                }
            });
        }
        None
    }

    // ---- cookie server ----

    pub fn is_plus(&self) -> bool {
        self.cookie.as_ref().is_some_and(|c| c.plus)
    }

    pub fn owns_accent(&self, index: usize) -> bool {
        index == 0
            || crate::ui::theme::ACCENTS
                .get(index)
                .is_some_and(|(name, _)| {
                    self.cookie
                        .as_ref()
                        .is_none_or(|c| c.accents.iter().any(|a| a == name))
                })
    }

    fn forget_cookie(&mut self) {
        self.cookie = None;
        self.cookie_token = None;
        self.cookie_error = None;
        self.friends.clear();
    }

    pub fn role(&self) -> String {
        self.cookie
            .as_ref()
            .map_or_else(String::new, |c| c.role.clone())
    }

    /// Fetches announcements and gifts every few seconds while connected.
    pub fn poll_news(&mut self) {
        let now = std::time::Instant::now();
        if self.cookie_token.is_some() && now >= self.next_news {
            self.next_news = now + NEWS_EVERY;
            self.cookie_call("/v1/news", None, "");
        }
    }

    fn take_news(&mut self, news: service::News) {
        self.announcement = news.announcement;
        let mut fresh = false;
        for gift in news.gifts {
            if self.seen_gifts.insert(gift.id) {
                self.message = Some(gift.text());
                fresh = true;
            }
        }
        if fresh {
            self.refresh_cookie();
        }
    }

    pub fn connect_cookie(&mut self) {
        let Some(session) = self.session.clone() else {
            return;
        };
        if self.cookie_busy {
            return;
        }
        self.cookie_busy = true;
        self.cookie_error = None;
        let url = self.settings.service_url.clone();
        self.spawn(move |remote| {
            let result = service::connect(&url, &session);
            remote.send(|app, _| {
                app.cookie_busy = false;
                match result {
                    Ok((token, me)) => {
                        app.cookie_token = Some(token);
                        app.cookie = Some(me);
                    }
                    Err(error) => app.cookie_error = Some(error),
                }
            });
        });
    }

    pub fn refresh_cookie(&mut self) {
        if self.cookie_token.is_some() {
            self.cookie_call("/v1/me", None, "");
        }
    }

    /// One request to the Crystal server. The reply updates the profile or friends.
    pub fn cookie_call(
        &mut self,
        path: &'static str,
        body: Option<serde_json::Value>,
        done: &'static str,
    ) {
        let Some(token) = self.cookie_token.clone() else {
            return;
        };
        let url = self.settings.service_url.clone();
        self.spawn(move |remote| {
            let result = service::call(&url, path, &token, body.as_ref());
            remote.send(move |app, _| match result {
                Ok(value) => {
                    app.cookie_error = None;
                    if value.get("announcement").is_some() {
                        app.take_news(serde_json::from_value(value).unwrap_or_default());
                    } else if value.get("given_to").is_some() {
                        app.refresh_cookie();
                    } else if value.get("friends").is_some() {
                        app.friends =
                            serde_json::from_value(value["friends"].clone()).unwrap_or_default();
                    } else if let Ok(me) = serde_json::from_value(value) {
                        app.cookie = Some(me);
                    }
                    if !done.is_empty() {
                        app.message = Some(done.into());
                    }
                }
                Err(error) => {
                    if error == "Please sign in again" {
                        app.forget_cookie();
                        app.connect_cookie();
                    } else if done.is_empty() {
                        app.cookie_error = Some(error);
                    } else {
                        app.notice = Some(error);
                    }
                }
            });
        });
    }

    pub fn sign_out(&mut self, uuid: &str) {
        if let Err(error) = auth::forget_token(uuid) {
            self.notice = Some(error);
        }
        self.accounts.profiles.retain(|p| p.uuid != uuid);
        if self.accounts.selected == uuid {
            self.accounts.selected.clear();
            self.session = None;
            self.forget_cookie();
        }
        self.save_accounts();
    }

    pub fn set_cape(&mut self, cape: String) {
        let Some(session) = self.session.clone() else {
            return;
        };
        if !self.start_job("Setting cape") {
            return;
        }
        self.spawn(move |remote| {
            let result = auth::set_cape(&session.access_token, &cape);
            remote.send(|app, _| match result {
                Ok(profile) => {
                    app.accounts
                        .profiles
                        .iter_mut()
                        .filter(|p| p.uuid == profile.uuid)
                        .for_each(|p| *p = profile.clone());
                    app.save_accounts();
                    app.finish_job(Ok("Cape changed. Other players see it too.".into()));
                }
                Err(error) => app.finish_job(Err(error)),
            });
        });
    }

    pub fn profile(&self) -> Option<&auth::Profile> {
        self.accounts
            .profiles
            .iter()
            .find(|p| p.uuid == self.accounts.selected)
    }

    // ---- play ----

    pub fn play(&mut self, server: Option<String>) {
        if self.running.is_some() {
            self.notice = Some("Minecraft is already running.".into());
            return;
        }
        let Some(profile) = self.profile() else {
            self.screen = Screen::Accounts;
            self.notice = Some("Sign in with your Microsoft account first.".into());
            return;
        };
        let uuid = profile.uuid.clone();
        if !self.start_job("Preparing Minecraft") {
            return;
        }
        let instance = self.instance().clone();
        let settings = self.settings.clone();
        let data = self.data_dir();
        let known = self.manifest.clone();
        let cookie_token = self.cookie_token.clone();
        self.spawn(move |remote| {
            let result = prepare_and_start(
                &remote,
                &uuid,
                &instance,
                &settings,
                &data,
                &known,
                server.as_deref(),
                cookie_token,
            );
            match result {
                Ok(mut child) => {
                    let (name, dir) = (instance.name.clone(), instance.dir(&data));
                    let id = instance.id.clone();
                    remote.send(move |app, _| {
                        app.running = Some(name);
                        app.instances
                            .iter_mut()
                            .filter(|i| i.id == id)
                            .for_each(|i| i.last_played = now());
                        app.save_instances();
                        app.finish_job(Ok("Minecraft has started.".into()));
                    });
                    let status = child.wait();
                    let failed = !status.as_ref().is_ok_and(|s| s.success());
                    let report = failed.then(|| launch::log_tail(&dir));
                    remote.send(|app, _| {
                        app.running = None;
                        app.crash = report;
                        app.refresh_mods();
                    });
                }
                Err(error) => remote.send(|app, _| app.finish_job(Err(error))),
            }
        });
    }

    // ---- mods and modpacks ----

    pub fn refresh_mods(&mut self) {
        self.mods = mods::list(&self.instance_dir());
    }

    pub fn search(&mut self, packs: bool) {
        self.next_request += 1;
        let request = self.next_request;
        let instance = self.instance().clone();
        let browser = if packs {
            &mut self.pack_browser
        } else {
            &mut self.mod_browser
        };
        browser.request = request;
        browser.loading = true;
        browser.searched = true;
        browser.error = None;
        let (text, category, sort, page) = (
            browser.text.clone(),
            browser.category,
            browser.sort,
            browser.page,
        );
        self.spawn(move |remote| {
            let result = modrinth::search(&modrinth::Query {
                kind: if packs { "modpack" } else { "mod" },
                text: &text,
                category,
                sort,
                page,
                game_version: if packs { "" } else { &instance.game_version },
                loaders: if packs {
                    &["fabric", "quilt"]
                } else {
                    instance.loader.mod_tags()
                },
            });
            remote.send(move |app, _| {
                let browser = if packs {
                    &mut app.pack_browser
                } else {
                    &mut app.mod_browser
                };
                if browser.request != request {
                    return; // A newer search is on its way.
                }
                browser.loading = false;
                match result {
                    Ok(hits) => browser.hits = hits,
                    Err(error) => browser.error = Some(error),
                }
            });
        });
    }

    fn mod_job(
        &mut self,
        title: &str,
        work: impl FnOnce(PathBuf, Instance, &dyn Fn(&str)) -> Result<String, String> + Send + 'static,
    ) {
        if self.running.is_some() {
            self.notice = Some("Close Minecraft before changing mods.".into());
            return;
        }
        if !self.start_job(title) {
            return;
        }
        let (dir, instance) = (self.instance_dir(), self.instance().clone());
        self.spawn(move |remote| {
            let status = |text: &str| Self::progress(&remote, text.to_owned(), None);
            let result = work(dir, instance, &status);
            remote.send(|app, _| app.finish_job(result));
        });
    }

    pub fn install_mod(&mut self, project: String, title: String) {
        self.mod_job("Installing mod", move |dir, instance, status| {
            let skipped = mods::install(&dir, &instance, &[(project, title.clone())], status)?;
            if skipped.is_empty() {
                Ok(format!("{title} installed"))
            } else {
                Err(format!(
                    "{title} has no version for {}",
                    instance.describe()
                ))
            }
        });
    }

    pub fn update_mods(&mut self) {
        self.mod_job("Updating mods", |dir, instance, status| {
            mods::update_all(&dir, &instance, status).map(|n| format!("{n} mod(s) updated"))
        });
    }

    pub fn change_mod(&mut self, file: &str, enable: Option<bool>) {
        let dir = self.instance_dir();
        let result = match enable {
            Some(on) => mods::set_enabled(&dir, file, on),
            None => mods::remove(&dir, file),
        };
        if let Err(error) = result {
            self.notice = Some(error);
        }
        self.refresh_mods();
    }

    pub fn import_mods(&mut self, files: Vec<PathBuf>) {
        if self.instance().loader == Loader::Vanilla {
            self.notice = Some("Vanilla cannot load mods.".into());
            return;
        }
        let dir = self.instance_dir();
        let results: Vec<String> = files
            .iter()
            .map(|file| match mods::import(&dir, file) {
                Ok(title) => format!("{title} added"),
                Err(error) => error,
            })
            .collect();
        self.message = Some(results.join("\n"));
        self.refresh_mods();
    }

    /// Creates a new installation from a local `.mrpack` or a Modrinth project.
    pub fn install_pack(&mut self, source: PackSource) {
        if !self.start_job("Installing modpack") {
            return;
        }
        let data = self.data_dir();
        let existing = self.instances.clone();
        self.spawn(move |remote| {
            let result = install_pack(&remote, source, &data, &existing);
            remote.send(|app, _| match result {
                Ok(instance) => {
                    let (id, name) = (instance.id.clone(), instance.name.clone());
                    // An update replaces the entry with the same folder.
                    app.instances.retain(|i| i.id != id);
                    app.instances.push(instance);
                    app.save_instances();
                    app.select(&id);
                    app.finish_job(Ok(format!("Modpack '{name}' is ready.")));
                }
                Err(error) => app.finish_job(Err(error)),
            });
        });
    }

    // ---- images ----

    /// Returns the texture once downloaded; starts the download on first use.
    pub fn image(&mut self, url: &str) -> Option<egui::TextureHandle> {
        if let Some(found) = self.images.get(url) {
            return found.clone();
        }
        self.images.insert(url.to_owned(), None);
        if url.starts_with("https://") {
            let url = url.to_owned();
            self.spawn(move |remote| {
                let Some(picture) = load_picture(&url) else {
                    return;
                };
                remote.send(move |app, ctx| {
                    let texture = ctx.load_texture(&url, picture, texture_filter(&url));
                    app.images.insert(url, Some(texture));
                });
            });
        }
        None
    }

    // ---- servers ----

    pub fn refresh_all(&mut self, ctx: &egui::Context) {
        for index in 0..self.servers.len() {
            self.refresh(index, ctx);
        }
    }

    pub fn refresh(&mut self, index: usize, _ctx: &egui::Context) {
        self.next_request += 1;
        let request = self.next_request;
        let Some(row) = self.servers.get_mut(index) else {
            return;
        };
        if matches!(row.ping, PingState::Loading) {
            return;
        }
        row.request = request;
        row.ping = PingState::Loading;
        let address = row.entry.address.clone();
        self.spawn(move |remote| {
            let result = server_status::ping(&address).map_err(|e| e.to_string());
            remote.send(move |app, ctx| {
                let Some(row) = app.servers.iter_mut().find(|r| r.request == request) else {
                    return;
                };
                row.ping = match result {
                    Ok(status) => {
                        row.icon = status.icon.as_ref().map(|icon| {
                            ctx.load_texture(
                                "server-icon",
                                icon.clone(),
                                egui::TextureOptions::NEAREST,
                            )
                        });
                        PingState::Online(status)
                    }
                    Err(message) => PingState::Failed(message),
                };
            });
        });
    }

    pub fn submit_form(&mut self) -> Option<usize> {
        let address = self.form.address.trim().to_owned();
        if let Err(error) = server_status::parse_address(&address) {
            self.form.error = Some(error.to_string());
            return None;
        }
        let name = match self.form.name.trim() {
            "" => address.clone(),
            name => name.to_owned(),
        };
        let row = ServerRow::new(ServerEntry { name, address });
        let index = match self.form.editing {
            Some(index) if index < self.servers.len() => {
                self.servers[index] = row;
                index
            }
            _ => {
                self.servers.push(row);
                self.servers.len() - 1
            }
        };
        self.form = ServerForm::default();
        self.save_servers();
        Some(index)
    }

    pub fn start_edit(&mut self, index: usize) {
        if let Some(row) = self.servers.get(index) {
            self.form = ServerForm {
                name: row.entry.name.clone(),
                address: row.entry.address.clone(),
                editing: Some(index),
                error: None,
            };
        }
    }

    pub fn remove_server(&mut self, index: usize) {
        if index < self.servers.len() {
            self.servers.remove(index);
            self.form = ServerForm::default();
            self.save_servers();
        }
    }

    // ---- saving ----

    pub fn save_settings(&mut self) {
        let result = self.store.save_settings(&self.settings);
        self.check_saved(result);
    }

    fn save_instances(&mut self) {
        let result = self.store.save_instances(&self.instances);
        self.check_saved(result);
    }

    fn save_accounts(&mut self) {
        let result = self.store.save_accounts(&self.accounts);
        self.check_saved(result);
    }

    fn save_servers(&mut self) {
        let entries: Vec<_> = self.servers.iter().map(|r| r.entry.clone()).collect();
        let result = self.store.save_servers(&entries);
        self.check_saved(result);
    }

    fn check_saved(&mut self, result: std::io::Result<()>) {
        if let Err(error) = result {
            tracing::error!("save failed: {error}");
            self.notice = Some(format!("Saving failed: {error}"));
        }
    }

    /// Animations and running tasks need regular frames.
    pub fn repaint_interval(&self) -> Option<Duration> {
        if self.job.is_some() {
            Some(Duration::from_millis(50))
        } else {
            self.cookie_token.as_ref().map(|_| NEWS_EVERY)
        }
    }
}

impl ServerRow {
    fn new(entry: ServerEntry) -> Self {
        Self {
            entry,
            ping: PingState::Idle,
            request: 0,
            icon: None,
        }
    }
}

fn prepare_and_start(
    remote: &Remote,
    uuid: &str,
    instance: &Instance,
    settings: &Settings,
    data: &std::path::Path,
    known: &manifest::Manifest,
    server: Option<&str>,
    cookie_token: Option<String>,
) -> Result<std::process::Child, String> {
    let status = |text: &str| AppState::progress(remote, text.to_owned(), None);
    let session = auth::refresh(uuid, &status)?;
    let game_dir = instance.dir(data);
    if instance.wants_performance_mods && instance.loader != Loader::Vanilla {
        // One missing mod must never stop the game from starting.
        let mut skipped = Vec::new();
        let mut failed = false;
        for slug in mods::PERFORMANCE {
            match mods::install(
                &game_dir,
                instance,
                &[(slug.to_owned(), slug.to_owned())],
                &status,
            ) {
                Ok(unavailable) => skipped.extend(unavailable),
                Err(error) => {
                    tracing::warn!("{slug}: {error}");
                    skipped.push(slug.to_owned());
                    failed = true;
                }
            }
        }
        let id = instance.id.clone();
        remote.send(move |app, _| {
            // After an error the next start tries again.
            app.instances
                .iter_mut()
                .filter(|i| i.id == id)
                .for_each(|i| i.wants_performance_mods = failed);
            app.save_instances();
            if !skipped.is_empty() {
                app.notice = Some(format!("Not installed: {}", skipped.join(", ")));
            }
        });
    }
    let request = install::Request {
        data,
        game_dir: &game_dir,
        game_version: &instance.game_version,
        loader: instance.loader,
        java_path: &settings.java_path,
    };
    let progress =
        |fraction: f32, text: &str| AppState::progress(remote, text.to_owned(), Some(fraction));
    // Right after opening, the version list may not have arrived yet.
    let fetched;
    let known = if known.versions.is_empty() {
        fetched = manifest::fetch().unwrap_or_default();
        &fetched
    } else {
        known
    };
    let installed = install::install(&request, known, &progress)?;
    prepare_cookie_mod(remote, &game_dir, instance, &session.profile, &status);
    // A fresh token, so the game keeps a full week of access.
    let token = service::connect(&settings.service_url, &session)
        .map(|(token, _)| token)
        .ok()
        .or(cookie_token);
    companion::write_service(&game_dir, &settings.service_url, token.as_deref());
    status("Starting Minecraft...");
    let child = launch::start(&installed, &session, settings, &game_dir, server)?;
    remote.send(|app, _| app.signed_in(session));
    Ok(child)
}

pub enum PackSource {
    File(PathBuf),
    /// (project id, title)
    Modrinth(String, String),
}

fn install_pack(
    remote: &Remote,
    source: PackSource,
    data: &std::path::Path,
    existing: &[Instance],
) -> Result<Instance, String> {
    let progress = |done: usize, total: usize| {
        AppState::progress(
            remote,
            format!("File {done} of {total}"),
            Some(done as f32 / total as f32),
        );
    };
    let (file, id) = match source {
        PackSource::File(path) => (path, None),
        PackSource::Modrinth(project, title) => {
            AppState::progress(remote, format!("Downloading {title}..."), None);
            let release =
                modrinth::latest(&project, "", &[])?.ok_or("This modpack has no files")?;
            let path = data.join("packs").join(&release.filename);
            crate::net::fetch(&crate::net::Download {
                url: release.url,
                path: path.clone(),
                hash: release.hash,
            })?;
            (path, Some(format!("pack-{}", project.to_ascii_lowercase())))
        }
    };
    let mut instance = modpack::inspect(&file)?;
    instance.id = id.unwrap_or_else(|| new_id(&instance.name, existing));
    modpack::install(&file, &instance.dir(data), &progress)?;
    Ok(instance)
}

/// Installs the in-game Crystal mod for supported installations. Nothing here
/// stops the game from starting.
fn prepare_cookie_mod(
    remote: &Remote,
    game_dir: &std::path::Path,
    instance: &Instance,
    profile: &auth::Profile,
    status: &dyn Fn(&str),
) {
    let report = |text: String| {
        tracing::warn!("{text}");
        remote.send(move |app, _| app.notice = Some(text));
    };
    if !companion::supported(instance) {
        if let Err(error) = companion::sync(game_dir, None, false) {
            report(error);
        }
        return;
    }
    let jar = companion::built_in(&game_dir.join("config").join("cookieclient")).or_else(|| {
        std::env::current_exe()
            .ok()
            .and_then(|exe| companion::find_jar(&exe))
    });
    if jar.is_none() && !game_dir.join("mods").join(companion::JAR).is_file() {
        report("Crystal mod not built yet: run BUILD-MOD.bat (see README).".into());
        return;
    }
    if !companion::has_fabric_api(game_dir) {
        let api = [("fabric-api".to_owned(), "Fabric API".to_owned())];
        if let Err(error) = mods::install(game_dir, instance, &api, status) {
            tracing::warn!("Fabric API: {error}");
        }
    }
    let usable = companion::has_fabric_api(game_dir);
    if !usable {
        report("Crystal mod skipped: Fabric API is missing or disabled.".into());
    }
    let result = companion::sync(game_dir, jar.as_deref(), usable).and_then(|()| {
        companion::write_profile(game_dir, profile, &|url| crate::net::bytes(url).ok())
    });
    if let Err(error) = result {
        report(error);
    }
}

/// Official skins and capes are pixel art: filtering would blur them.
fn texture_filter(url: &str) -> egui::TextureOptions {
    if url.starts_with("https://textures.minecraft.net/") {
        egui::TextureOptions::NEAREST
    } else {
        egui::TextureOptions::LINEAR
    }
}

/// Downloads a picture and keeps it small in memory.
fn load_picture(url: &str) -> Option<egui::ColorImage> {
    let data = crate::net::bytes(url).ok()?;
    if data.len() > 4 << 20 {
        return None;
    }
    let mut picture = image::load_from_memory(&data).ok()?;
    if picture.width() > 512 {
        picture = picture.thumbnail(512, 512);
    }
    let rgba = picture.into_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(
        size,
        rgba.as_raw(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(name: &str) -> AppState {
        let dir = std::env::temp_dir().join(format!("cookie-state-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        AppState::new(Store::at(dir), egui::Context::default())
    }

    #[test]
    fn skins_are_not_blurred() {
        let skin = texture_filter("https://textures.minecraft.net/texture/abc");
        assert_eq!(skin, egui::TextureOptions::NEAREST);
        let icon = texture_filter("https://cdn.modrinth.com/icon.png");
        assert_eq!(icon, egui::TextureOptions::LINEAR);
    }

    #[test]
    fn servers_are_persisted_and_validated() {
        let mut app = state("servers");
        app.form.address = "bad address".into();
        assert_eq!(app.submit_form(), None);
        app.form.address = "play.example.org".into();
        assert_eq!(app.submit_form(), Some(0));
        assert_eq!(app.store.load_servers().0.len(), 1);
        app.remove_server(0);
        assert!(app.store.load_servers().0.is_empty());
    }

    #[test]
    fn installations_can_be_created_and_removed() {
        let mut app = state("instances");
        app.selected_version = "1.8.9".into();
        app.new_loader = Loader::Vanilla;
        app.create_instance();
        assert_eq!(app.instance().game_version, "1.8.9");
        assert_eq!(app.store.load_instances().0.len(), 2);
        let id = app.instance().id.clone();
        app.delete_instance(&id);
        assert_eq!(app.instances.len(), 1);
        app.delete_instance("cookie");
        assert_eq!(app.instances.len(), 1, "the last one stays");
    }

    #[test]
    fn playing_without_account_goes_to_accounts() {
        let mut app = state("noaccount");
        app.play(None);
        assert_eq!(app.screen, Screen::Accounts);
        assert!(app.job.is_none() && app.notice.is_some());
    }
}
