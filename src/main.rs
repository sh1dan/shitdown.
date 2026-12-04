#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod capture;
mod cli;
mod config_ui;
mod desktop;
mod editor;
mod icons;
mod screen;
mod settings;
mod upload;

use capture::{CaptureCommand, CaptureSession};
use cli::{CliArgs, Subcommand};
use config_ui::ConfigUiState;
use desktop::{Action, Desktop};
use eframe::egui::{self, Color32, Pos2, Rect, Vec2, ViewportBuilder, ViewportId};
use image::RgbaImage;
use settings::Settings;
use std::{
    io::{Cursor, Write},
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
    time::Duration,
};

pub fn debug_log(msg: &str) {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ENABLED.get_or_init(|| std::env::var_os("SHITDOWN_DEBUG").is_some()) {
        return;
    }
    let ts = chrono::Local::now().format("%H:%M:%S%.3f");
    let line = format!("[{ts}] {msg}");
    eprintln!("{line}");
    let log_path = Settings::path()
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join("debug.log");
    if let Some(parent) = log_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
    {
        let _ = writeln!(f, "{line}");
    }
}

fn open_folder(dir: &std::path::Path) {
    let _ = std::fs::create_dir_all(dir);
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(dir).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(dir).spawn();
    #[cfg(target_os = "linux")]
    let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
}

fn open_with_app(file: &std::path::Path) {
    #[cfg(windows)]
    let _ = std::process::Command::new("rundll32")
        .args(["shell32.dll,OpenAs_RunDLL", &file.to_string_lossy()])
        .spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(file).spawn();
    #[cfg(target_os = "linux")]
    let _ = std::process::Command::new("xdg-open").arg(file).spawn();
}

fn centered_pos(ctx: &egui::Context, win_w: f32, win_h: f32) -> Pos2 {
    let ppp = ctx.pixels_per_point().max(1.0);
    if let Ok(mons) = xcap::Monitor::all()
        && let Some(m) = mons
            .iter()
            .find(|m| m.is_primary().unwrap_or(false))
            .or_else(|| mons.first())
    {
        let mw = m.width().unwrap_or(1920) as f32 / ppp;
        let mh = m.height().unwrap_or(1080) as f32 / ppp;
        let mx = m.x().unwrap_or(0) as f32 / ppp;
        let my = m.y().unwrap_or(0) as f32 / ppp;
        return Pos2::new(
            mx + ((mw - win_w) * 0.5).max(0.0),
            my + ((mh - win_h) * 0.5).max(0.0),
        );
    }
    Pos2::new(300.0, 200.0)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CaptureArea {
    RectangularRegion,
    FullScreen,
}

#[derive(Clone, Copy)]
struct CaptureRequest {
    auto_fullscreen: bool,
    explicit_region: Option<[i32; 4]>,
}

enum Event {
    Capture(Result<screen::CapturedDesktop, String>, CaptureRequest),
    Upload(Result<upload::Uploaded, String>),
    SaveResult(String),
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct HistoryEntry {
    link: String,
    delete: String,
    timestamp: String,
}

fn history_path() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("shitdown/history.json")
}

fn load_history() -> Vec<HistoryEntry> {
    std::fs::read(history_path())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save_history(items: &[HistoryEntry]) {
    let path = history_path();
    if let Some(p) = path.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    if let Ok(bytes) = serde_json::to_vec_pretty(items) {
        let _ = std::fs::write(path, bytes);
    }
}

struct PinWindow {
    id: u64,
    image: RgbaImage,
    texture: Option<egui::TextureHandle>,
    zoom: f32,
    spawn_size: Vec2,
    frames: u8,
}

fn os_version_lines() -> &'static (String, String) {
    static INFO: std::sync::OnceLock<(String, String)> = std::sync::OnceLock::new();
    INFO.get_or_init(|| {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let out = std::process::Command::new("reg")
                .args([
                    "query",
                    r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion",
                    "/v",
                    "CurrentBuildNumber",
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
                .unwrap_or_default();
            let build: u32 = out
                .lines()
                .find(|l| l.contains("CurrentBuildNumber"))
                .and_then(|l| l.split_whitespace().last())
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            if build > 0 {
                let win_ver = if build >= 22000 { "11" } else { "10" };
                return (
                    format!("winnt: 10.0.{build}"),
                    format!("windows: {win_ver}"),
                );
            }
        }
        (
            format!("os: {}", std::env::consts::OS),
            format!("arch: {}", std::env::consts::ARCH),
        )
    })
}

fn render_about_text() -> (String, String, String, String) {
    let ver = format!(
        "shitdown v{} ({})",
        env!("CARGO_PKG_VERSION"),
        env!("SHITDOWN_GIT_HASH")
    );
    let compiled = format!("Compiled with Rust {}", env!("SHITDOWN_RUSTC_VERSION"));
    let (os1, os2) = os_version_lines();
    (ver, compiled, os1.clone(), os2.clone())
}

#[derive(Default)]
struct WindowPos {
    /// Frozen position passed to `ViewportBuilder::with_position` while the window is open
    /// (constant during drags so `eframe` never fights the user with `SetWindowPos`!).
    spawn: Option<Pos2>,
    /// Last known `outer_rect.min`, restored the next time the window opens.
    saved: Option<Pos2>,
    /// Counts painted frames while hidden (`with_visible(false)`) to eliminate the 1-frame
    /// Win32 white flash before OpenGL swaps its first dark frame.
    frames: u8,
}

impl WindowPos {
    fn open_pos(&mut self, ctx: &egui::Context, w: f32, h: f32) -> Pos2 {
        *self
            .spawn
            .get_or_insert_with(|| self.saved.unwrap_or_else(|| centered_pos(ctx, w, h)))
    }

    fn track(&mut self, vp_ctx: &egui::Context, root_ctx: &egui::Context) {
        if self.frames < 2 {
            self.frames += 1;
            if self.frames == 2 {
                vp_ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                vp_ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            } else {
                vp_ctx.request_repaint();
                root_ctx.request_repaint_after(Duration::from_millis(16));
            }
        } else if let Some(r) = vp_ctx.input(|i| i.viewport().outer_rect) {
            self.saved = Some(r.min);
        }
    }

    fn on_closed(&mut self) {
        self.spawn = None;
        self.frames = 0;
    }
}

struct App {
    settings: Settings,
    config_ui: ConfigUiState,
    desktop: Option<Desktop>,
    app_icon: egui::IconData,

    // Independent native OS windows + jitter-free remembered positions
    show_launcher: bool,
    reopen_launcher_after_capture: bool,
    launcher_pos: WindowPos,
    show_config: bool,
    config_pos: WindowPos,
    show_history: bool,
    history_pos: WindowPos,
    show_about: bool,
    about_pos: WindowPos,
    capture_session: Option<(Box<CaptureSession>, Pos2, Vec2, u8)>,
    pins: Vec<PinWindow>,
    next_pin_id: u64,

    // Capture Launcher fields
    launcher_area: CaptureArea,
    launcher_delay_sec: u32,
    launcher_w: u32,
    launcher_h: u32,
    launcher_x: i32,
    launcher_y: i32,

    busy: bool,
    in_flight_jobs: usize,
    standalone_ui: bool,
    /// Which view (if any) is rendered directly on the single root OpenGL viewport
    /// (1 GL context instead of 2 — halves startup latency and cuts ~12-20 MB peak RAM!).
    direct_root_view: Option<Subcommand>,
    event_tx: Sender<Event>,
    event_rx: Receiver<Event>,
    status: String,
    uploaded: Option<upload::Uploaded>,
    upload_history: Vec<HistoryEntry>,
    quitting: bool,
    pending_startup: Option<(Subcommand, Option<[i32; 4]>)>,
    cli_args: CliArgs,
    capture_guard: Option<desktop::SingleInstanceGuard>,
}

impl App {
    fn new(
        cc: &eframe::CreationContext<'_>,
        cli_args: CliArgs,
        app_icon: egui::IconData,
        channel: (Sender<Event>, Receiver<Event>),
        initial_capture: Option<(screen::CapturedDesktop, CaptureRequest)>,
        capture_guard: Option<desktop::SingleInstanceGuard>,
    ) -> Self {
        let startup = cli_args.command;
        let region = cli_args.region;
        egui_extras::install_image_loaders(&cc.egui_ctx);

        let settings = Settings::load();
        let accent = Color32::from_rgb(
            settings.ui_color[0],
            settings.ui_color[1],
            settings.ui_color[2],
        );

        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(24, 24, 27);
        visuals.window_fill = Color32::from_rgb(28, 28, 32);
        visuals.selection.bg_fill = accent.linear_multiply(0.35);
        visuals.widgets.active.bg_fill = accent.linear_multiply(0.45);
        cc.egui_ctx.set_visuals(visuals);

        let mut style = (*cc.egui_ctx.style()).clone();
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        style.spacing.button_padding = Vec2::new(10.0, 6.0);
        cc.egui_ctx.set_style(style);

        let standalone_ui = startup != Subcommand::Tray;
        let (desktop, tray_warn) = if standalone_ui {
            (None, None)
        } else {
            match Desktop::new(&cc.egui_ctx, &settings.hotkey, settings.auto_check_updates) {
                Ok((d, warn)) => {
                    debug_log(&format!(
                        "[INIT] Desktop OK hotkey={:?} warn={warn:?}",
                        d.hotkey
                    ));
                    (Some(d), warn)
                }
                Err(e) => {
                    debug_log(&format!("[INIT] Desktop FAILED: {e}"));
                    (None, Some(format!("Tray/hotkey unavailable: {e}")))
                }
            }
        };

        let status = tray_warn.unwrap_or_else(|| {
            format!(
                "Ready · Press {} or click tray icon to capture.",
                settings.hotkey
            )
        });

        let lr = settings.last_region;
        let config_ui = ConfigUiState::new(&settings);
        let (event_tx, event_rx) = channel;

        let direct_root_view = if initial_capture.is_some() {
            Some(Subcommand::Gui)
        } else if matches!(
            startup,
            Subcommand::Config | Subcommand::Launcher | Subcommand::History | Subcommand::About
        ) {
            Some(startup)
        } else {
            None
        };
        let capture_session = initial_capture.map(|(captured, req)| {
            let w = captured.image.width() as f32;
            let h = captured.image.height() as f32;
            let mut session = CaptureSession::new(&cc.egui_ctx, captured.image);
            session.accept_on_select = cli_args.accept_on_select;
            if req.auto_fullscreen {
                session.selection = Some(Rect::from_min_max(Pos2::ZERO, Pos2::new(w, h)));
            } else if let Some([rw, rh, rx, ry]) = req
                .explicit_region
                .or_else(|| settings.use_last_region.then_some(settings.last_region))
                && rw > 0
                && rh > 0
            {
                let min = Pos2::new(rx.max(0) as f32, ry.max(0) as f32);
                let max = Pos2::new((min.x + rw as f32).min(w), (min.y + rh as f32).min(h));
                if max.x > min.x && max.y > min.y {
                    session.selection = Some(Rect::from_min_max(min, max));
                }
            }
            let ppp = cc.egui_ctx.pixels_per_point().max(1.0);
            let logical_size = Vec2::new(w / ppp, h / ppp + 1.0);
            let origin = Pos2::new(
                captured.origin_x as f32 / ppp,
                captured.origin_y as f32 / ppp,
            );
            // Resize/position the single root viewport to exact logical DPI dimensions
            cc.egui_ctx
                .send_viewport_cmd(egui::ViewportCommand::OuterPosition(origin));
            cc.egui_ctx
                .send_viewport_cmd(egui::ViewportCommand::InnerSize(logical_size));
            (Box::new(session), origin, logical_size, 2)
        });

        Self {
            settings,
            config_ui,
            desktop,
            app_icon,
            show_launcher: startup == Subcommand::Launcher,
            reopen_launcher_after_capture: false,
            launcher_pos: WindowPos::default(),
            show_config: startup == Subcommand::Config,
            config_pos: WindowPos::default(),
            show_history: startup == Subcommand::History,
            history_pos: WindowPos::default(),
            show_about: startup == Subcommand::About,
            about_pos: WindowPos::default(),
            capture_session,
            pins: Vec::new(),
            next_pin_id: 1,
            launcher_area: CaptureArea::RectangularRegion,
            launcher_delay_sec: 0,
            launcher_w: lr[0].max(0) as u32,
            launcher_h: lr[1].max(0) as u32,
            launcher_x: lr[2],
            launcher_y: lr[3],
            busy: false,
            in_flight_jobs: 0,
            standalone_ui,
            direct_root_view,
            event_tx,
            event_rx,
            status,
            uploaded: None,
            upload_history: load_history(),
            quitting: false,
            pending_startup: if direct_root_view.is_some() {
                None
            } else {
                matches!(
                    startup,
                    Subcommand::Gui | Subcommand::Full | Subcommand::Screen
                )
                .then_some((startup, region))
            },
            cli_args,
            capture_guard,
        }
    }

    fn start_capture(
        &mut self,
        ctx: &egui::Context,
        delay_override_ms: Option<u64>,
        req: CaptureRequest,
    ) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.capture_session = None;
        if self.show_launcher {
            self.reopen_launcher_after_capture = true;
            self.show_launcher = false;
            if self.direct_root_view == Some(Subcommand::Launcher) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            }
        }
        self.status = "Capturing screen…".into();

        let single_idx = if self.settings.capture_active_monitor {
            Some(0)
        } else {
            None
        };
        let delay = delay_override_ms.unwrap_or(50);
        self.in_flight_jobs += 1;
        let tx = self.event_tx.clone();
        let ctx_clone = ctx.clone();

        std::thread::spawn(move || {
            if delay > 0 {
                std::thread::sleep(Duration::from_millis(delay));
            }
            let res = screen::capture_desktop(single_idx);
            let _ = tx.send(Event::Capture(res, req));
            ctx_clone.request_repaint();
        });
    }

    fn copy_image(&mut self, img: &RgbaImage) {
        match arboard::Clipboard::new().and_then(|mut cb| {
            cb.set_image(arboard::ImageData {
                width: img.width() as usize,
                height: img.height() as usize,
                bytes: img.as_raw().into(),
            })
        }) {
            Ok(()) => {
                self.status = "Screenshot copied to clipboard.".into();
                if self.settings.save_after_copy {
                    let _ = std::fs::create_dir_all(&self.settings.save_dir);
                    if let Ok(path) =
                        cli::resolve_output_path(&self.settings.save_dir, &self.settings)
                    {
                        let _ = cli::save_image_formatted(img, &path, self.settings.jpeg_quality);
                    }
                }
            }
            Err(e) => self.status = format!("Clipboard error: {e}"),
        }
    }

    fn save_image(&mut self, ctx: &egui::Context, img: RgbaImage) {
        let filename = self.settings.filename();
        let save_dir = self.settings.save_dir.clone();
        let jpeg_quality = self.settings.jpeg_quality;
        let copy_path_after_save = self.settings.copy_path_after_save;

        if self.settings.fixed_path {
            let _ = std::fs::create_dir_all(&save_dir);
            if let Ok(path) = cli::resolve_output_path(&save_dir, &self.settings) {
                match cli::save_image_formatted(&img, &path, jpeg_quality) {
                    Ok(()) => {
                        if copy_path_after_save && let Ok(mut cb) = arboard::Clipboard::new() {
                            let _ = cb.set_text(path.display().to_string());
                        }
                        self.status = format!("Saved to {}", path.display());
                    }
                    Err(e) => self.status = format!("Save failed: {e}"),
                }
            }
            return;
        }

        // Run the native Explorer Save dialog off the UI thread AFTER the AlwaysOnTop
        // capture viewport has been moved off-screen, so the dialog never gets trapped behind it.
        let exit_when_done = self.standalone_ui
            && self.pins.is_empty()
            && !self.show_launcher
            && !self.show_config
            && !self.show_history
            && !self.show_about;
        self.in_flight_jobs += 1;
        let tx = self.event_tx.clone();
        let ctx_clone = ctx.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            let _ = std::fs::create_dir_all(&save_dir);
            let target = rfd::FileDialog::new()
                .set_directory(&save_dir)
                .set_file_name(&filename)
                .add_filter("PNG Image", &["png"])
                .add_filter("JPEG Image", &["jpg", "jpeg"])
                .add_filter("BMP Image", &["bmp"])
                .save_file();
            let msg = if let Some(path) = target {
                match cli::save_image_formatted(&img, &path, jpeg_quality) {
                    Ok(()) => {
                        if copy_path_after_save && let Ok(mut cb) = arboard::Clipboard::new() {
                            let _ = cb.set_text(path.display().to_string());
                        }
                        format!("Saved to {}", path.display())
                    }
                    Err(e) => format!("Save failed: {e}"),
                }
            } else {
                "Save cancelled.".into()
            };
            if exit_when_done {
                std::process::exit(0);
            }
            let _ = tx.send(Event::SaveResult(msg));
            ctx_clone.request_repaint();
        });
    }

    fn upload_image(&mut self, ctx: &egui::Context, img: RgbaImage) {
        // Always match the uploaded PNG payload with a .png filename
        let raw_name = self.settings.filename();
        let filename = match raw_name.rsplit_once('.') {
            Some((stem, _)) => format!("{stem}.png"),
            None => format!("{raw_name}.png"),
        };
        self.busy = true;
        self.in_flight_jobs += 1;
        self.status = "Uploading to shitdown.cc…".into();
        let tx = self.event_tx.clone();
        let ctx_clone = ctx.clone();
        std::thread::spawn(move || {
            let mut png = Vec::new();
            let res = match img.write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png) {
                Ok(()) => upload::send(png, filename),
                Err(e) => Err(format!("PNG encode error: {e}")),
            };
            let _ = tx.send(Event::Upload(res));
            ctx_clone.request_repaint();
        });
    }

    fn poll_background(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.event_rx.try_recv() {
            self.in_flight_jobs = self.in_flight_jobs.saturating_sub(1);
            self.busy = false;
            match event {
                Event::Capture(Ok(captured), req) => {
                    let w = captured.image.width() as f32;
                    let h = captured.image.height() as f32;
                    let mut session = CaptureSession::new(ctx, captured.image);

                    // Normal screenshot starts with NO selection (`None`) so user drags to select.
                    // Pre-selection ONLY happens for FullScreen, explicit Launcher/CLI region, or use_last_region.
                    if req.auto_fullscreen {
                        session.selection = Some(Rect::from_min_max(Pos2::ZERO, Pos2::new(w, h)));
                    } else if let Some([rw, rh, rx, ry]) = req.explicit_region.or_else(|| {
                        self.settings
                            .use_last_region
                            .then_some(self.settings.last_region)
                    }) && rw > 0
                        && rh > 0
                    {
                        let min = Pos2::new(rx.max(0) as f32, ry.max(0) as f32);
                        let max = Pos2::new((min.x + rw as f32).min(w), (min.y + rh as f32).min(h));
                        if max.x > min.x && max.y > min.y {
                            session.selection = Some(Rect::from_min_max(min, max));
                        }
                    }

                    let ppp = ctx.pixels_per_point().max(1.0);
                    let logical_size = Vec2::new(w / ppp, h / ppp + 1.0);
                    let origin = Pos2::new(
                        captured.origin_x as f32 / ppp,
                        captured.origin_y as f32 / ppp,
                    );
                    debug_log(&format!(
                        "[CAPTURE READY] img={}x{} ppp={ppp} origin={origin:?} logical_size={logical_size:?} preselected={:?}",
                        w, h, session.selection
                    ));
                    self.capture_session = Some((Box::new(session), origin, logical_size, 0));
                }
                Event::Capture(Err(e), _) => {
                    self.status = format!("Capture failed: {e}");
                    self.show_launcher = true;
                }
                Event::Upload(Ok(done)) => {
                    if self.settings.copy_url_after_upload
                        && let Ok(mut cb) = arboard::Clipboard::new()
                    {
                        let _ = cb.set_text(done.link.clone());
                    }
                    self.upload_history.insert(
                        0,
                        HistoryEntry {
                            link: done.link.clone(),
                            delete: done.delete.clone(),
                            timestamp: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
                        },
                    );
                    self.upload_history.truncate(50);
                    save_history(&self.upload_history);
                    self.status = format!("Uploaded: {} (copied to clipboard)", done.link);
                    self.uploaded = Some(done);
                    self.show_history = true;
                }
                Event::Upload(Err(e)) => {
                    self.status = format!("Upload failed: {e}");
                    self.show_launcher = true;
                }
                Event::SaveResult(msg) => {
                    self.status = msg;
                }
            }
        }

        let actions: Vec<Action> = self
            .desktop
            .as_mut()
            .map(Desktop::poll_actions)
            .unwrap_or_default();

        for action in actions {
            debug_log(&format!("[ACTION] handling {action:?}"));
            match action {
                Action::Capture => self.start_capture(
                    ctx,
                    None,
                    CaptureRequest {
                        auto_fullscreen: false,
                        explicit_region: None,
                    },
                ),
                Action::Launcher => {
                    self.show_launcher = true;
                    debug_log("[WINDOW] show_launcher = true");
                }
                Action::History => {
                    self.show_history = true;
                    debug_log("[WINDOW] show_history = true");
                }
                Action::SavePath => {
                    open_folder(&self.settings.save_dir);
                }
                Action::Configuration => {
                    self.show_config = true;
                    debug_log("[WINDOW] show_config = true");
                }
                Action::About => {
                    self.show_about = true;
                    debug_log("[WINDOW] show_about = true");
                }
                Action::Update => {
                    ctx.open_url(egui::OpenUrl::new_tab(desktop::LATEST_RELEASE_URL));
                }
                Action::Quit => {
                    debug_log("[APP] Quit requested");
                    self.quitting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    fn render_launcher_ui(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested() || i.key_pressed(egui::Key::Escape)) {
            self.show_launcher = false;
            return;
        }
        let accent = Color32::from_rgb(
            self.settings.ui_color[0],
            self.settings.ui_color[1],
            self.settings.ui_color[2],
        );

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(Color32::from_rgb(32, 32, 35))
                    .inner_margin(12.0),
            )
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new("Capture Mode")
                        .strong()
                        .size(13.5)
                        .color(Color32::WHITE),
                );
                ui.add_space(6.0);

                let field_w = (ui.available_width() - 68.0).max(180.0);
                egui::Grid::new("launcher_grid")
                    .num_columns(2)
                    .spacing([10.0, 6.0])
                    .show(ui, |ui| {
                        ui.label("Area:");
                        let area_label = match self.launcher_area {
                            CaptureArea::RectangularRegion => "Rectangular Region",
                            CaptureArea::FullScreen => "Full Screen",
                        };
                        egui::ComboBox::from_id_salt("launcher_area")
                            .width(field_w)
                            .selected_text(area_label)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.launcher_area,
                                    CaptureArea::RectangularRegion,
                                    "Rectangular Region",
                                );
                                ui.selectable_value(
                                    &mut self.launcher_area,
                                    CaptureArea::FullScreen,
                                    "Full Screen",
                                );
                            });
                        ui.end_row();

                        ui.label("Delay:");
                        ui.add_sized(
                            [field_w, 24.0],
                            egui::DragValue::new(&mut self.launcher_delay_sec)
                                .range(0..=30)
                                .custom_formatter(|n, _| {
                                    if n as u32 == 0 {
                                        "No Delay".into()
                                    } else if n as u32 == 1 {
                                        "1 second".into()
                                    } else {
                                        format!("{} seconds", n as u32)
                                    }
                                }),
                        );
                        ui.end_row();

                        ui.label("WxH+x+y");
                        let box_w = ((field_w - 18.0) / 4.0).max(48.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.add_sized(
                                [box_w, 24.0],
                                egui::DragValue::new(&mut self.launcher_w).range(0..=7680),
                            );
                            ui.add_sized(
                                [box_w, 24.0],
                                egui::DragValue::new(&mut self.launcher_h).range(0..=4320),
                            );
                            ui.add_sized(
                                [box_w, 24.0],
                                egui::DragValue::new(&mut self.launcher_x).range(-7680..=7680),
                            );
                            ui.add_sized(
                                [box_w, 24.0],
                                egui::DragValue::new(&mut self.launcher_y).range(-4320..=4320),
                            );
                        });
                        ui.end_row();
                    });

                ui.add_space(10.0);
                ui.vertical_centered(|ui| {
                    let btn = egui::Button::new("Take new screenshot")
                        .stroke(egui::Stroke::new(1.2_f32, accent))
                        .min_size(Vec2::new(150.0, 28.0));
                    if ui.add_enabled(!self.busy, btn).clicked() {
                        let full = self.launcher_area == CaptureArea::FullScreen;
                        if self.direct_root_view == Some(Subcommand::Launcher) {
                            // Minimize Launcher out of the way before capture, then restore it
                            // automatically as soon as the capture process finishes.
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                            let exe = std::env::current_exe()
                                .unwrap_or_else(|_| PathBuf::from("shitdown.exe"));
                            let mut cmd = std::process::Command::new(exe);
                            cmd.arg(if full { "full" } else { "gui" });
                            let delay_ms = if self.launcher_delay_sec == 0 {
                                180
                            } else {
                                self.launcher_delay_sec as u64 * 1000
                            };
                            cmd.args(["-d", &delay_ms.to_string()]);
                            if !full && self.launcher_w > 0 && self.launcher_h > 0 {
                                cmd.args([
                                    "--region",
                                    &format!(
                                        "{}x{}+{}+{}",
                                        self.launcher_w,
                                        self.launcher_h,
                                        self.launcher_x,
                                        self.launcher_y
                                    ),
                                ]);
                            }
                            #[cfg(windows)]
                            {
                                use std::os::windows::process::CommandExt;
                                cmd.creation_flags(0x0000_0008);
                            }
                            let ctx_clone = ctx.clone();
                            std::thread::spawn(move || {
                                if let Ok(mut child) = cmd.spawn() {
                                    let _ = child.wait();
                                }
                                ctx_clone
                                    .send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                                ctx_clone.send_viewport_cmd(egui::ViewportCommand::Focus);
                                ctx_clone.request_repaint();
                            });
                        } else {
                            let explicit = if self.launcher_w > 0 && self.launcher_h > 0 {
                                Some([
                                    self.launcher_w as i32,
                                    self.launcher_h as i32,
                                    self.launcher_x,
                                    self.launcher_y,
                                ])
                            } else {
                                None
                            };
                            let delay_ms = if self.launcher_delay_sec == 0 {
                                180
                            } else {
                                self.launcher_delay_sec as u64 * 1000
                            };
                            self.start_capture(
                                ctx,
                                Some(delay_ms),
                                CaptureRequest {
                                    auto_fullscreen: full,
                                    explicit_region: explicit,
                                },
                            );
                        }
                    }
                });
            });
    }

    fn render_history_ui(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested() || i.key_pressed(egui::Key::Escape)) {
            self.show_history = false;
            return;
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(Color32::from_rgb(44, 44, 48))
                    .inner_margin(10.0),
            )
            .show(ctx, |ui| {
                let avail_w = ui.available_width();
                let list_h = (ui.available_height() - 48.0).max(140.0);

                egui::Frame::NONE
                    .fill(Color32::from_rgb(30, 30, 34))
                    .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(66, 66, 72)))
                    .inner_margin(6.0)
                    .show(ui, |ui| {
                        ui.set_min_size(Vec2::new((avail_w - 14.0).max(240.0), list_h));
                        if self.upload_history.is_empty() {
                            ui.centered_and_justified(|ui| {
                                ui.label(
                                    egui::RichText::new("History is empty")
                                        .color(Color32::from_rgb(155, 155, 162)),
                                );
                            });
                        } else {
                            egui::ScrollArea::vertical()
                                .id_salt("upload_history_scroll")
                                .max_height(list_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    let mut remove_idx = None;
                                    let row_w = ui.available_width();
                                    for (idx, item) in self.upload_history.iter().enumerate() {
                                        egui::Frame::group(ui.style())
                                            .fill(Color32::from_rgb(46, 46, 50))
                                            .inner_margin(8.0)
                                            .show(ui, |ui| {
                                                ui.set_min_width((row_w - 20.0).max(200.0));
                                                ui.horizontal(|ui| {
                                                    let link_resp = ui.add(
                                                        egui::Label::new(
                                                            egui::RichText::new(&item.link)
                                                                .color(Color32::WHITE),
                                                        )
                                                        .sense(egui::Sense::click()),
                                                    );
                                                    if link_resp
                                                        .on_hover_cursor(
                                                            egui::CursorIcon::PointingHand,
                                                        )
                                                        .clicked()
                                                    {
                                                        ctx.open_url(egui::OpenUrl::new_tab(
                                                            &item.link,
                                                        ));
                                                    }
                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(
                                                            egui::Align::Center,
                                                        ),
                                                        |ui| {
                                                            ui.label(
                                                                egui::RichText::new(
                                                                    &item.timestamp,
                                                                )
                                                                .size(11.5)
                                                                .color(Color32::from_rgb(
                                                                    155, 155, 162,
                                                                )),
                                                            );
                                                        },
                                                    );
                                                });
                                                ui.add_space(4.0);
                                                let btn_w =
                                                    ((ui.available_width() - 18.0) / 4.0).max(60.0);
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 6.0;
                                                    if ui
                                                        .add_sized(
                                                            [btn_w, 24.0],
                                                            egui::Button::new("Copy URL"),
                                                        )
                                                        .clicked()
                                                        && let Ok(mut cb) =
                                                            arboard::Clipboard::new()
                                                    {
                                                        let _ = cb.set_text(item.link.clone());
                                                    }
                                                    if ui
                                                        .add_sized(
                                                            [btn_w, 24.0],
                                                            egui::Button::new("Open"),
                                                        )
                                                        .clicked()
                                                    {
                                                        ctx.open_url(egui::OpenUrl::new_tab(
                                                            &item.link,
                                                        ));
                                                    }
                                                    if ui
                                                        .add_sized(
                                                            [btn_w, 24.0],
                                                            egui::Button::new("Delete Link"),
                                                        )
                                                        .clicked()
                                                        && let Ok(mut cb) =
                                                            arboard::Clipboard::new()
                                                    {
                                                        let _ = cb.set_text(item.delete.clone());
                                                    }
                                                    if ui
                                                        .add_sized(
                                                            [btn_w, 24.0],
                                                            egui::Button::new("Remove"),
                                                        )
                                                        .clicked()
                                                    {
                                                        remove_idx = Some(idx);
                                                    }
                                                });
                                            });
                                        ui.add_space(4.0);
                                    }
                                    if let Some(i) = remove_idx {
                                        self.upload_history.remove(i);
                                        save_history(&self.upload_history);
                                    }
                                });
                        }
                    });

                ui.add_space(6.0);
                if ui
                    .add_enabled(
                        !self.upload_history.is_empty(),
                        egui::Button::new("Clear History").min_size(Vec2::new(avail_w, 24.0)),
                    )
                    .clicked()
                {
                    self.upload_history.clear();
                    save_history(&self.upload_history);
                }
            });
    }

    fn render_about_ui(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested() || i.key_pressed(egui::Key::Escape)) {
            self.show_about = false;
            return;
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(Color32::from_rgb(32, 32, 35))
                    .inner_margin(10.0),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.vertical_centered(|ui| {
                    ui.add_space(2.0);
                    ui.add(
                        egui::Image::new(egui::include_image!("../assets/favicon.svg"))
                            .fit_to_exact_size(Vec2::splat(60.0)),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new("License")
                            .strong()
                            .underline()
                            .size(13.0)
                            .color(Color32::WHITE),
                    );
                    ui.label(
                        egui::RichText::new("AGPL-3.0-only")
                            .size(12.0)
                            .color(Color32::from_rgb(220, 220, 226)),
                    );
                    ui.add_space(6.0);
                    let (ver_line, compiled_line, os_line1, os_line2) = render_about_text();
                    ui.label(
                        egui::RichText::new("Version")
                            .strong()
                            .underline()
                            .size(13.0)
                            .color(Color32::WHITE),
                    );
                    ui.label(
                        egui::RichText::new(&ver_line)
                            .size(12.0)
                            .color(Color32::from_rgb(220, 220, 226)),
                    );
                    ui.label(
                        egui::RichText::new(&compiled_line)
                            .size(12.0)
                            .color(Color32::from_rgb(205, 205, 212)),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(&os_line1)
                            .size(12.0)
                            .color(Color32::from_rgb(195, 195, 202)),
                    );
                    ui.label(
                        egui::RichText::new(&os_line2)
                            .size(12.0)
                            .color(Color32::from_rgb(195, 195, 202)),
                    );
                });

                ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                    if ui
                        .add_sized([ui.available_width(), 24.0], egui::Button::new("Copy Info"))
                        .clicked()
                    {
                        let (ver_line, compiled_line, os_line1, os_line2) = render_about_text();
                        let info = format!(
                            "{ver_line}\n{compiled_line}\n{os_line1}\n{os_line2}\nUpload host: https://shitdown.cc",
                        );
                        if let Ok(mut cb) = arboard::Clipboard::new() {
                            let _ = cb.set_text(info);
                            self.status = "System info copied.".into();
                        }
                    }
                });
            });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) {
            if self.standalone_ui {
                std::process::exit(0);
            } else if !self.quitting {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
        }

        if let Some((cmd, region)) = self.pending_startup.take() {
            match cmd {
                Subcommand::Gui => self.start_capture(
                    ctx,
                    Some(60),
                    CaptureRequest {
                        auto_fullscreen: false,
                        explicit_region: region,
                    },
                ),
                Subcommand::Full | Subcommand::Screen => self.start_capture(
                    ctx,
                    Some(60),
                    CaptureRequest {
                        auto_fullscreen: true,
                        explicit_region: region,
                    },
                ),
                _ => {}
            }
        }

        self.poll_background(ctx);
        if self.in_flight_jobs > 0 {
            ctx.request_repaint_after(Duration::from_millis(16));
        }

        // 1. Capture Overlay: either rendered directly on the single root viewport (fast path!)
        //    or as a child viewport when launched from Capture Launcher / macOS tray.
        let mut finish_capture: Option<(CaptureCommand, Option<Rect>)> = None;
        if let Some((session, origin, size, frames)) = &mut self.capture_session {
            if self.direct_root_view == Some(Subcommand::Gui) {
                if let Some(cmd) = session.ui(ctx, &mut self.settings) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                        egui::WindowLevel::Normal,
                    ));
                    ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(Pos2::new(
                        -32000.0, -32000.0,
                    )));
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(1.0, 1.0)));
                    finish_capture = Some((cmd, session.selection));
                }
            } else {
                let vp_id = ViewportId::from_hash_of("shitdown_capture_overlay");
                let builder = ViewportBuilder::default()
                    .with_title("shitdown capture")
                    .with_decorations(false)
                    .with_always_on_top()
                    .with_taskbar(false)
                    .with_visible(false)
                    .with_position(*origin)
                    .with_inner_size(*size);
                ctx.show_viewport_immediate(vp_id, builder, |vp_ctx, _class| {
                    if let Some(cmd) = session.ui(vp_ctx, &mut self.settings) {
                        vp_ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                        vp_ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        finish_capture = Some((cmd, session.selection));
                    }
                    if *frames < 2 {
                        *frames += 1;
                        if *frames == 2 {
                            vp_ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                            vp_ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                        } else {
                            vp_ctx.request_repaint();
                            ctx.request_repaint_after(Duration::from_millis(16));
                        }
                    }
                });
            }
        }
        if let Some((cmd, sel)) = finish_capture {
            self.capture_session = None;
            // Release single-capture lock immediately once the overlay closes so the user can
            // take another screenshot even while a Pin window or Upload History stays open.
            self.capture_guard = None;
            if self.reopen_launcher_after_capture {
                self.reopen_launcher_after_capture = false;
                self.show_launcher = true;
                if self.direct_root_view == Some(Subcommand::Launcher) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
            }
            if let Some(s) = sel {
                self.settings.last_region = [
                    s.width().round() as i32,
                    s.height().round() as i32,
                    s.min.x.round() as i32,
                    s.min.y.round() as i32,
                ];
                self.launcher_w = self.settings.last_region[0].max(0) as u32;
                self.launcher_h = self.settings.last_region[1].max(0) as u32;
                self.launcher_x = self.settings.last_region[2];
                self.launcher_y = self.settings.last_region[3];
                let _ = self.settings.save();
            }
            match cmd {
                CaptureCommand::Copy(img) => self.copy_image(&img),
                CaptureCommand::Save(img) => self.save_image(ctx, img),
                CaptureCommand::Upload(img) => self.upload_image(ctx, img),
                CaptureCommand::Accept(img) => {
                    let has_cli_action = self.cli_args.clipboard
                        || self.cli_args.path.is_some()
                        || self.cli_args.raw
                        || self.cli_args.pin
                        || self.cli_args.upload
                        || self.cli_args.print_geometry;
                    if !has_cli_action {
                        self.upload_image(ctx, img);
                    } else {
                        if self.cli_args.print_geometry
                            && let Some(s) = sel
                        {
                            println!(
                                "{}x{}+{}+{}",
                                s.width().round() as i32,
                                s.height().round() as i32,
                                s.min.x.round() as i32,
                                s.min.y.round() as i32
                            );
                        }
                        if self.cli_args.clipboard {
                            self.copy_image(&img);
                        }
                        if let Some(p) = &self.cli_args.path
                            && let Ok(dest) = cli::resolve_output_path(p, &self.settings)
                        {
                            let _ =
                                cli::save_image_formatted(&img, &dest, self.settings.jpeg_quality);
                        }
                        if self.cli_args.raw
                            && let Ok(bytes) = cli::encode_png(&img)
                        {
                            let _ = std::io::stdout().write_all(&bytes);
                        }
                        if self.cli_args.pin {
                            let id = self.next_pin_id;
                            self.next_pin_id += 1;
                            let ppp = ctx.pixels_per_point().max(1.0);
                            let spawn_size = Vec2::new(
                                (img.width() as f32 / ppp).clamp(80.0, 1280.0),
                                (img.height() as f32 / ppp).clamp(60.0, 960.0),
                            );
                            self.pins.push(PinWindow {
                                id,
                                image: img.clone(),
                                texture: None,
                                zoom: 1.0,
                                spawn_size,
                                frames: 0,
                            });
                        }
                        if self.cli_args.upload {
                            self.upload_image(ctx, img);
                        }
                    }
                }
                CaptureCommand::Pin(img) => {
                    let id = self.next_pin_id;
                    self.next_pin_id += 1;
                    let ppp = ctx.pixels_per_point().max(1.0);
                    let spawn_size = Vec2::new(
                        (img.width() as f32 / ppp).clamp(80.0, 1280.0),
                        (img.height() as f32 / ppp).clamp(60.0, 960.0),
                    );
                    self.pins.push(PinWindow {
                        id,
                        image: img,
                        texture: None,
                        zoom: 1.0,
                        spawn_size,
                        frames: 0,
                    });
                }
                CaptureCommand::OpenWith(img) => {
                    let temp = std::env::temp_dir().join(self.settings.filename());
                    if cli::save_image_formatted(&img, &temp, self.settings.jpeg_quality).is_ok() {
                        open_with_app(&temp);
                    }
                }
                CaptureCommand::Cancel => {
                    self.status = "Capture cancelled.".into();
                }
            }
        }

        // 2. Configuration native OS window (520x760)
        if self.show_config {
            if self.direct_root_view == Some(Subcommand::Config) {
                if ctx.input(|i| i.viewport().close_requested())
                    || self.config_ui.show(
                        ctx,
                        &mut self.settings,
                        &mut self.desktop,
                        &mut self.status,
                    )
                {
                    self.show_config = false;
                }
            } else {
                let pos = self.config_pos.open_pos(ctx, 520.0, 760.0);
                let vp_id = ViewportId::from_hash_of("shitdown_config_window");
                let builder = ViewportBuilder::default()
                    .with_title("Configuration")
                    .with_icon(self.app_icon.clone())
                    .with_visible(false)
                    .with_position(pos)
                    .with_inner_size([520.0, 760.0])
                    .with_min_inner_size([490.0, 740.0]);
                ctx.show_viewport_immediate(vp_id, builder, |vp_ctx, _class| {
                    self.config_pos.track(vp_ctx, ctx);
                    if vp_ctx.input(|i| i.viewport().close_requested())
                        || self.config_ui.show(
                            vp_ctx,
                            &mut self.settings,
                            &mut self.desktop,
                            &mut self.status,
                        )
                    {
                        self.show_config = false;
                    }
                });
            }
        } else {
            self.config_pos.on_closed();
        }

        // 3. Capture Launcher native OS window (fixed-size dialog, close button only)
        if self.show_launcher {
            if self.direct_root_view == Some(Subcommand::Launcher) {
                self.render_launcher_ui(ctx);
            } else {
                let pos = self.launcher_pos.open_pos(ctx, 385.0, 196.0);
                let vp_id = ViewportId::from_hash_of("shitdown_launcher_window");
                let builder = ViewportBuilder::default()
                    .with_title("Capture Launcher")
                    .with_icon(self.app_icon.clone())
                    .with_visible(false)
                    .with_position(pos)
                    .with_inner_size([385.0, 196.0])
                    .with_resizable(false)
                    .with_minimize_button(false)
                    .with_maximize_button(false);
                ctx.show_viewport_immediate(vp_id, builder, |vp_ctx, _class| {
                    self.launcher_pos.track(vp_ctx, ctx);
                    self.render_launcher_ui(vp_ctx);
                });
            }
        } else {
            self.launcher_pos.on_closed();
        }

        // 4. Upload History native OS window
        if self.show_history {
            if self.direct_root_view == Some(Subcommand::History) {
                self.render_history_ui(ctx);
            } else {
                let pos = self.history_pos.open_pos(ctx, 520.0, 380.0);
                let vp_id = ViewportId::from_hash_of("shitdown_history_window");
                let builder = ViewportBuilder::default()
                    .with_title("Upload History")
                    .with_icon(self.app_icon.clone())
                    .with_visible(false)
                    .with_position(pos)
                    .with_inner_size([520.0, 380.0]);
                ctx.show_viewport_immediate(vp_id, builder, |vp_ctx, _class| {
                    self.history_pos.track(vp_ctx, ctx);
                    self.render_history_ui(vp_ctx);
                });
            }
        } else {
            self.history_pos.on_closed();
        }

        // 5. About native OS window (244x258)
        if self.show_about {
            if self.direct_root_view == Some(Subcommand::About) {
                self.render_about_ui(ctx);
            } else {
                let pos = self.about_pos.open_pos(ctx, 244.0, 258.0);
                let vp_id = ViewportId::from_hash_of("shitdown_about_window");
                let builder = ViewportBuilder::default()
                    .with_title("About")
                    .with_icon(self.app_icon.clone())
                    .with_visible(false)
                    .with_position(pos)
                    .with_inner_size([244.0, 258.0])
                    .with_resizable(false);
                ctx.show_viewport_immediate(vp_id, builder, |vp_ctx, _class| {
                    self.about_pos.track(vp_ctx, ctx);
                    self.render_about_ui(vp_ctx);
                });
            }
        } else {
            self.about_pos.on_closed();
        }

        // 6. Multiple independent Pin-to-Screen native windows!
        let mut close_pins = Vec::new();
        let mut copy_imgs = Vec::new();
        let mut save_imgs = Vec::new();
        let mut upload_imgs = Vec::new();
        let pin_filter = if self.settings.anti_alias_pin_zoom {
            egui::TextureOptions::LINEAR
        } else {
            egui::TextureOptions::NEAREST
        };
        let accent = Color32::from_rgb(
            self.settings.ui_color[0],
            self.settings.ui_color[1],
            self.settings.ui_color[2],
        );

        for pin in &mut self.pins {
            let vp_id = ViewportId::from_hash_of(("shitdown_pin", pin.id));
            let builder = ViewportBuilder::default()
                .with_title("Pinned capture")
                .with_decorations(false)
                .with_always_on_top()
                .with_visible(false)
                .with_position(Pos2::new(
                    180.0 + (pin.id as f32 * 24.0) % 160.0,
                    140.0 + (pin.id as f32 * 24.0) % 120.0,
                ))
                .with_inner_size(pin.spawn_size);

            ctx.show_viewport_immediate(vp_id, builder, |vp_ctx, _class| {
                if pin.frames < 2 {
                    pin.frames += 1;
                    if pin.frames == 2 {
                        vp_ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    } else {
                        vp_ctx.request_repaint();
                        ctx.request_repaint();
                    }
                }
                let tex = pin.texture.get_or_insert_with(|| {
                    let ci = egui::ColorImage::from_rgba_unmultiplied(
                        [pin.image.width() as usize, pin.image.height() as usize],
                        pin.image.as_raw(),
                    );
                    vp_ctx.load_texture(format!("pin_tex_{}", pin.id), ci, pin_filter)
                });
                let scroll = vp_ctx.input(|i| i.raw_scroll_delta.y);
                if scroll.abs() > 1.0 {
                    let ppp = vp_ctx.pixels_per_point().max(1.0);
                    let factor = if scroll > 0.0 { 1.1 } else { 0.9 };
                    pin.zoom = (pin.zoom * factor).clamp(0.25, 4.0);
                    let w = ((pin.image.width() as f32 / ppp) * pin.zoom).clamp(80.0, 1920.0);
                    let h = ((pin.image.height() as f32 / ppp) * pin.zoom).clamp(60.0, 1080.0);
                    vp_ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(w, h)));
                }
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE.stroke(egui::Stroke::new(2.0_f32, accent)))
                    .show(vp_ctx, |ui| {
                        let rect = ui.max_rect();
                        ui.painter().image(
                            tex.id(),
                            rect,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                        let resp = ui.allocate_rect(rect, egui::Sense::click_and_drag());
                        if resp.drag_started_by(egui::PointerButton::Primary) {
                            vp_ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                        }
                        resp.context_menu(|ui| {
                            if ui.button("Copy Image").clicked() {
                                copy_imgs.push(pin.image.clone());
                                ui.close();
                            }
                            if ui.button("Save Image...").clicked() {
                                save_imgs.push(pin.image.clone());
                                ui.close();
                            }
                            if ui.button("Upload to shitdown.cc").clicked() {
                                upload_imgs.push(pin.image.clone());
                                close_pins.push(pin.id);
                                ui.close();
                            }
                            if ui.button("Close Pin (Esc)").clicked() {
                                close_pins.push(pin.id);
                                ui.close();
                            }
                        });
                    });
                vp_ctx.input(|i| {
                    let ctrl = i.modifiers.ctrl || i.modifiers.command;
                    let copy_ev = i.events.iter().any(|e| matches!(e, egui::Event::Copy));
                    if copy_ev || (ctrl && i.key_pressed(egui::Key::C)) {
                        copy_imgs.push(pin.image.clone());
                    } else if ctrl && i.key_pressed(egui::Key::S) {
                        save_imgs.push(pin.image.clone());
                    } else if i.viewport().close_requested()
                        || i.key_pressed(egui::Key::Escape)
                        || (ctrl && i.key_pressed(egui::Key::Q))
                    {
                        close_pins.push(pin.id);
                    }
                });
            });
        }
        for img in copy_imgs {
            self.copy_image(&img);
        }
        for img in save_imgs {
            self.save_image(ctx, img);
        }
        for img in upload_imgs {
            self.upload_image(ctx, img);
        }
        if !close_pins.is_empty() {
            self.pins.retain(|p| !close_pins.contains(&p.id));
        }

        // Exit short-lived UI processes cleanly as soon as all windows & background jobs finish,
        // immediately releasing 100% of OpenGL/GPU RAM back to the OS with zero zombie processes!
        if self.standalone_ui
            && self.capture_session.is_none()
            && !self.show_config
            && !self.show_launcher
            && !self.show_history
            && !self.show_about
            && self.pins.is_empty()
            && self.in_flight_jobs == 0
            && self.pending_startup.is_none()
        {
            std::process::exit(0);
        }
    }
}

fn run_headless_cli(args: &CliArgs) -> Result<(), String> {
    let settings = Settings::load();
    if let Some(delay) = args.delay_ms
        && delay > 0
    {
        std::thread::sleep(Duration::from_millis(delay));
    }
    let single = if args.command == Subcommand::Screen {
        Some(0)
    } else {
        None
    };
    let captured = screen::capture_desktop(single)?;
    let img = if let Some([w, h, x, y]) = args.region {
        let rx = (x - captured.origin_x).max(0) as f32;
        let ry = (y - captured.origin_y).max(0) as f32;
        editor::crop(&captured.image, [rx, ry], [rx + w as f32, ry + h as f32])
            .ok_or_else(|| "Requested region is outside captured desktop.".to_string())?
    } else {
        captured.image
    };

    if args.clipboard
        && let Ok(mut cb) = arboard::Clipboard::new()
    {
        let _ = cb.set_image(arboard::ImageData {
            width: img.width() as usize,
            height: img.height() as usize,
            bytes: img.as_raw().into(),
        });
    }
    if let Some(p) = &args.path {
        let dest = cli::resolve_output_path(p, &settings)?;
        cli::save_image_formatted(&img, &dest, settings.jpeg_quality)?;
    }
    if args.raw {
        let bytes = cli::encode_png(&img)?;
        std::io::stdout()
            .write_all(&bytes)
            .map_err(|e| e.to_string())?;
    }
    if args.upload {
        let bytes = cli::encode_png(&img)?;
        let done = upload::send(bytes, settings.filename())?;
        println!("{}", done.link);
    }
    Ok(())
}

fn main() -> eframe::Result<()> {
    std::panic::set_hook(Box::new(|info| {
        let log_path = Settings::path()
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."))
            .join("crash.log");
        if let Some(parent) = log_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&log_path, format!("{info}\n"));
    }));

    let parsed = match cli::parse_args(std::env::args()) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("Error: {e}");
            std::process::exit(1);
        }
    };

    if matches!(parsed.command, Subcommand::Tray) && !Settings::path().exists() {
        let defaults = Settings::default();
        if defaults.launch_at_startup {
            config_ui::set_autostart(true);
        }
        let _ = defaults.save();
    }

    // Cross-platform OS single-instance lock:
    // - Tray daemon: strictly 1 instance per user (eliminates duplicate tray icons!).
    // - Singleton dialogs (Configuration, Capture Launcher, Upload History, About):
    //   strictly 1 window per dialog (focuses existing window on Windows).
    // - Capture overlay (`gui`/`full`/`screen`): strictly 1 active capture unless
    //   `allow_multiple_instances` is enabled in Configuration.
    let mut capture_guard = None;
    let _instance_guard = match parsed.command {
        Subcommand::Tray => {
            let Some(guard) = desktop::SingleInstanceGuard::try_acquire("tray_daemon") else {
                return Ok(());
            };
            Some(guard)
        }
        Subcommand::Gui | Subcommand::Full | Subcommand::Screen => {
            let s = Settings::load();
            if !s.allow_multiple_instances {
                let Some(guard) = desktop::SingleInstanceGuard::try_acquire("capture_gui") else {
                    return Ok(());
                };
                capture_guard = Some(guard);
            }
            None
        }
        Subcommand::Config => {
            let Some(guard) = desktop::SingleInstanceGuard::try_acquire("win_config") else {
                #[cfg(windows)]
                desktop::focus_window_by_title("Configuration");
                return Ok(());
            };
            Some(guard)
        }
        Subcommand::Launcher => {
            let Some(guard) = desktop::SingleInstanceGuard::try_acquire("win_launcher") else {
                #[cfg(windows)]
                desktop::focus_window_by_title("Capture Launcher");
                return Ok(());
            };
            Some(guard)
        }
        Subcommand::History => {
            let Some(guard) = desktop::SingleInstanceGuard::try_acquire("win_history") else {
                #[cfg(windows)]
                desktop::focus_window_by_title("Upload History");
                return Ok(());
            };
            Some(guard)
        }
        Subcommand::About => {
            let Some(guard) = desktop::SingleInstanceGuard::try_acquire("win_about") else {
                #[cfg(windows)]
                desktop::focus_window_by_title("About");
                return Ok(());
            };
            Some(guard)
        }
        Subcommand::Help | Subcommand::Version => None,
    };

    match parsed.command {
        Subcommand::Help => {
            println!(
                "shitdown. — capture. edit. share.\n\nUsage:\n  shitdown [gui|full|screen|launcher|config|history|about] [OPTIONS]\n\nOptions:\n  -p, --path <PATH>       Save path or directory\n  -c, --clipboard         Copy screenshot to clipboard\n  -d, --delay <MS>        Delay before capture in ms\n  -r, --raw               Write PNG bytes to stdout\n  -g, --print-geometry    Print selection WxH+x+y to stdout\n  -s, --accept-on-select  Accept immediately upon releasing selection\n  --pin                   Pin capture on desktop\n  --region <WxH+x+y>      Capture region geometry\n  --upload                Upload to shitdown.cc\n  -v, --version           Print version"
            );
            return Ok(());
        }
        Subcommand::Version => {
            println!(
                "shitdown {} ({})",
                env!("CARGO_PKG_VERSION"),
                env!("SHITDOWN_GIT_HASH")
            );
            return Ok(());
        }
        Subcommand::Full | Subcommand::Screen
            if parsed.path.is_some() || parsed.clipboard || parsed.raw || parsed.upload =>
        {
            if let Err(e) = run_headless_cli(&parsed) {
                eprintln!("Error: {e}");
                std::process::exit(1);
            }
            return Ok(());
        }
        #[cfg(windows)]
        Subcommand::Tray => {
            // Lightweight pure-Win32 tray & hotkey daemon (~2 MB RAM, 0% CPU, zero OpenGL).
            // Spawns short-lived UI subcommands on demand and frees 100% of GPU RAM on close.
            let settings = Settings::load();
            let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("shitdown.exe"));
            let mut gui_children: Vec<std::process::Child> = Vec::new();
            let mut active_launcher: Option<std::process::Child> = None;
            let mut active_config: Option<std::process::Child> = None;
            let mut active_history: Option<std::process::Child> = None;
            let mut active_about: Option<std::process::Child> = None;

            let is_alive = |slot: &mut Option<std::process::Child>| -> bool {
                if let Some(child) = slot {
                    if child.try_wait().ok().flatten().is_none() {
                        return true;
                    }
                    *slot = None;
                }
                false
            };

            let _ = desktop::run_win32_daemon(
                &settings.hotkey,
                settings.auto_check_updates,
                |action| {
                    use std::os::windows::process::CommandExt;
                    const DETACHED_PROCESS: u32 = 0x0000_0008;

                    let spawn_sub = |arg: &str| {
                        std::process::Command::new(&exe)
                            .arg(arg)
                            .creation_flags(DETACHED_PROCESS)
                            .spawn()
                            .ok()
                    };

                    match action {
                        Action::Capture => {
                            // Prune exited capture/pin children; single-overlay exclusion is
                            // enforced by the OS-level `capture_gui` mutex (which releases as
                            // soon as the overlay closes so you can still capture while Pins exist).
                            gui_children.retain_mut(|c| c.try_wait().ok().flatten().is_none());
                            if let Some(child) = spawn_sub("gui") {
                                gui_children.push(child);
                            }
                        }
                        Action::Launcher => {
                            if is_alive(&mut active_launcher) {
                                desktop::focus_window_by_title("Capture Launcher");
                            } else {
                                active_launcher = spawn_sub("launcher");
                            }
                        }
                        Action::History => {
                            if is_alive(&mut active_history) {
                                desktop::focus_window_by_title("Upload History");
                            } else {
                                active_history = spawn_sub("history");
                            }
                        }
                        Action::Configuration => {
                            if is_alive(&mut active_config) {
                                desktop::focus_window_by_title("Configuration");
                            } else {
                                active_config = spawn_sub("config");
                            }
                        }
                        Action::About => {
                            if is_alive(&mut active_about) {
                                desktop::focus_window_by_title("About");
                            } else {
                                active_about = spawn_sub("about");
                            }
                        }
                        Action::SavePath => {
                            let s = Settings::load();
                            open_folder(&s.save_dir);
                        }
                        Action::Update => {
                            let _ = std::process::Command::new("cmd")
                                .args(["/C", "start", "", desktop::LATEST_RELEASE_URL])
                                .spawn();
                        }
                        Action::Quit => {
                            for mut c in gui_children.drain(..) {
                                let _ = c.kill();
                            }
                            for slot in [
                                &mut active_launcher,
                                &mut active_config,
                                &mut active_history,
                                &mut active_about,
                            ] {
                                if let Some(mut c) = slot.take() {
                                    let _ = c.kill();
                                }
                            }
                            return false;
                        }
                    }
                    true
                },
            );
            return Ok(());
        }
        _ => {}
    }

    // For direct GUI capture, grab the screen immediately (~20ms) and open ONE single
    // borderless AlwaysOnTop root viewport (1 OpenGL context instead of 2 — 2x faster & less RAM!).
    let (event_tx, event_rx) = mpsc::channel();
    let initial_capture = if matches!(
        parsed.command,
        Subcommand::Gui | Subcommand::Full | Subcommand::Screen
    ) {
        if let Some(delay) = parsed.delay_ms
            && delay > 0
        {
            std::thread::sleep(Duration::from_millis(delay));
        }
        let settings = Settings::load();
        let single_idx = if settings.capture_active_monitor {
            Some(0)
        } else {
            None
        };
        let req = CaptureRequest {
            auto_fullscreen: matches!(parsed.command, Subcommand::Full | Subcommand::Screen),
            explicit_region: parsed.region,
        };
        screen::capture_desktop(single_idx).ok().map(|c| (c, req))
    } else {
        None
    };

    let icon = egui::IconData {
        rgba: desktop::app_icon_rgba(),
        width: 32,
        height: 32,
    };
    let app_icon = icon.clone();
    let viewport = if let Some((ref captured, _)) = initial_capture {
        ViewportBuilder::default()
            .with_title("shitdown capture")
            .with_icon(icon)
            .with_decorations(false)
            .with_always_on_top()
            .with_taskbar(false)
            .with_position(Pos2::new(
                captured.origin_x as f32,
                captured.origin_y as f32,
            ))
            .with_inner_size([
                captured.image.width() as f32,
                captured.image.height() as f32 + 1.0,
            ])
    } else {
        match parsed.command {
            Subcommand::Config => ViewportBuilder::default()
                .with_title("Configuration")
                .with_icon(icon)
                .with_inner_size([520.0, 760.0])
                .with_min_inner_size([490.0, 740.0]),
            Subcommand::Launcher => ViewportBuilder::default()
                .with_title("Capture Launcher")
                .with_icon(icon)
                .with_inner_size([385.0, 196.0])
                .with_resizable(false)
                .with_minimize_button(false)
                .with_maximize_button(false),
            Subcommand::History => ViewportBuilder::default()
                .with_title("Upload History")
                .with_icon(icon)
                .with_inner_size([520.0, 380.0]),
            Subcommand::About => ViewportBuilder::default()
                .with_title("About")
                .with_icon(icon)
                .with_inner_size([244.0, 258.0])
                .with_resizable(false),
            _ => ViewportBuilder::default()
                .with_title("shitdown")
                .with_icon(icon)
                .with_decorations(false)
                .with_taskbar(false)
                .with_position(Pos2::new(-32000.0, -32000.0))
                .with_inner_size([1.0, 1.0]),
        }
    };
    let options = eframe::NativeOptions {
        viewport,
        depth_buffer: 0,
        stencil_buffer: 0,
        multisampling: 0,
        centered: matches!(
            parsed.command,
            Subcommand::Config | Subcommand::Launcher | Subcommand::History | Subcommand::About
        ),
        ..Default::default()
    };
    eframe::run_native(
        "shitdown",
        options,
        Box::new(move |cc| {
            Ok(Box::new(App::new(
                cc,
                parsed,
                app_icon,
                (event_tx, event_rx),
                initial_capture,
                capture_guard,
            )))
        }),
    )
}
