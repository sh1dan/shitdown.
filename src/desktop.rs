use eframe::egui;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState, hotkey::HotKey};
use std::sync::{
    Arc,
    mpsc::{self, Receiver},
};
#[cfg(not(target_os = "macos"))]
use tray_icon::{MouseButton, MouseButtonState, TrayIconEvent};
use tray_icon::{
    TrayIcon, TrayIconBuilder,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};

#[derive(Clone, Copy, Debug)]
pub enum Action {
    Capture,
    Launcher,
    History,
    SavePath,
    Configuration,
    About,
    Update,
    Quit,
}

/// Process-lifetime OS lock preventing multiple instances of the tray daemon (or capture overlay).
/// Automatically released by the OS kernel when the process exits or is terminated.
pub struct SingleInstanceGuard {
    #[cfg(windows)]
    handle: isize,
    #[cfg(not(windows))]
    _file: std::fs::File,
}

impl SingleInstanceGuard {
    /// Try to acquire a named per-user lock. Returns `None` if another live instance already holds it.
    pub fn try_acquire(name: &str) -> Option<Self> {
        #[cfg(windows)]
        {
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn CreateMutexW(
                    attrs: *const std::ffi::c_void,
                    initial_owner: i32,
                    name: *const u16,
                ) -> isize;
                fn GetLastError() -> u32;
                fn CloseHandle(handle: isize) -> i32;
            }
            const ERROR_ALREADY_EXISTS: u32 = 183;
            let wide: Vec<u16> = format!("Local\\shitdown_{name}_v1\0")
                .encode_utf16()
                .collect();
            let handle = unsafe { CreateMutexW(std::ptr::null(), 1, wide.as_ptr()) };
            if handle == 0 {
                return None;
            }
            let err = unsafe { GetLastError() };
            if err == ERROR_ALREADY_EXISTS {
                unsafe {
                    CloseHandle(handle);
                }
                return None;
            }
            Some(Self { handle })
        }
        #[cfg(not(windows))]
        {
            let lock_path = std::env::temp_dir().join(format!("shitdown_{name}.lock"));
            let file = std::fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(lock_path)
                .ok()?;
            if file.try_lock().is_err() {
                return None;
            }
            Some(Self { _file: file })
        }
    }
}

#[cfg(windows)]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn ReleaseMutex(handle: isize) -> i32;
            fn CloseHandle(handle: isize) -> i32;
        }
        unsafe {
            ReleaseMutex(self.handle);
            CloseHandle(self.handle);
        }
    }
}

/// Bring an existing top-level window with the exact given title to the foreground on Windows.
#[cfg(windows)]
pub fn focus_window_by_title(title: &str) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn FindWindowW(class_name: *const u16, window_name: *const u16) -> isize;
        fn ShowWindow(hwnd: isize, cmd_show: i32) -> i32;
        fn SetForegroundWindow(hwnd: isize) -> i32;
    }
    const SW_RESTORE: i32 = 9;
    let wide: Vec<u16> = format!("{title}\0").encode_utf16().collect();
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), wide.as_ptr());
        if hwnd != 0 {
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        }
    }
}

const LATEST_RELEASE_API: &str = "https://api.github.com/repos/sh1dan/shitdown./releases/latest";
pub const LATEST_RELEASE_URL: &str = "https://github.com/sh1dan/shitdown./releases/latest";

fn parse_semver(s: &str) -> Option<(u32, u32, u32)> {
    let trimmed = s.trim().trim_start_matches('v');
    let mut parts = trimmed
        .split('.')
        .map(|p| p.split(['-', '+']).next().unwrap_or("").parse::<u32>().ok());
    Some((
        parts.next()??,
        parts.next()??,
        parts.next().unwrap_or(Some(0))?,
    ))
}

pub fn is_newer_version(latest_tag: &str, current: &str) -> bool {
    match (parse_semver(latest_tag), parse_semver(current)) {
        (Some(latest), Some(cur)) => latest > cur,
        _ => false,
    }
}

/// Checks GitHub Releases once in the background; returns `Some(tag)` if a newer release exists.
pub fn check_latest_release() -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Release {
        tag_name: String,
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .user_agent(format!("shitdown/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .ok()?;
    let rel: Release = client
        .get(LATEST_RELEASE_API)
        .send()
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .ok()?;
    if is_newer_version(&rel.tag_name, env!("CARGO_PKG_VERSION")) {
        Some(rel.tag_name)
    } else {
        None
    }
}

pub fn parse_hotkey(value: &str) -> Result<HotKey, String> {
    let trimmed = value.trim();
    let lower = trimmed.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "printscreen" | "print screen" | "prtscr" | "prtsc" | "prntscr" | "prntsc" | "print"
    ) {
        return Ok(HotKey::new(None, global_hotkey::hotkey::Code::PrintScreen));
    }
    trimmed.parse::<HotKey>().map_err(|e| e.to_string())
}

pub struct Desktop {
    pub _tray: TrayIcon,
    menu: Menu,
    update_item: MenuItem,
    update_shown: bool,
    upd_rx: Receiver<String>,
    pub manager: GlobalHotKeyManager,
    pub hotkey: Option<HotKey>,
    events: Receiver<Action>,
}

impl Desktop {
    pub fn new(
        ctx: &egui::Context,
        shortcut: &str,
        auto_check_updates: bool,
    ) -> Result<(Self, Option<String>), String> {
        let menu = Menu::new();
        let (tx, rx) = mpsc::channel();
        let mut menu_actions = Vec::new();

        // System tray menu
        let update_item = MenuItem::new("Update available", false, None);
        let take = MenuItem::new("Take Screenshot", true, None);
        let launcher = MenuItem::new("Open Launcher", true, None);
        let history = MenuItem::new("Upload History", true, None);
        let save_path = MenuItem::new("Open Save Path", true, None);
        let config = MenuItem::new("Configuration", true, None);
        let about = MenuItem::new("About", true, None);
        let quit = MenuItem::new("Quit", true, None);

        menu.append(&take).map_err(|e| e.to_string())?;
        menu.append(&launcher).map_err(|e| e.to_string())?;
        menu.append(&history).map_err(|e| e.to_string())?;
        menu.append(&PredefinedMenuItem::separator())
            .map_err(|e| e.to_string())?;
        menu.append(&save_path).map_err(|e| e.to_string())?;
        menu.append(&PredefinedMenuItem::separator())
            .map_err(|e| e.to_string())?;
        menu.append(&config).map_err(|e| e.to_string())?;
        menu.append(&PredefinedMenuItem::separator())
            .map_err(|e| e.to_string())?;
        menu.append(&about).map_err(|e| e.to_string())?;
        menu.append(&PredefinedMenuItem::separator())
            .map_err(|e| e.to_string())?;
        menu.append(&quit).map_err(|e| e.to_string())?;

        menu_actions.push((update_item.id().clone(), Action::Update));
        menu_actions.push((take.id().clone(), Action::Capture));
        menu_actions.push((launcher.id().clone(), Action::Launcher));
        menu_actions.push((history.id().clone(), Action::History));
        menu_actions.push((save_path.id().clone(), Action::SavePath));
        menu_actions.push((config.id().clone(), Action::Configuration));
        menu_actions.push((about.id().clone(), Action::About));
        menu_actions.push((quit.id().clone(), Action::Quit));

        // Immediate event handlers wake winit's Win32 message loop in <2ms via request_repaint()!
        let sender = tx.clone();
        let context = ctx.clone();
        MenuEvent::set_event_handler(Some(Arc::new(move |ev: MenuEvent| {
            if let Some((_, action)) = menu_actions.iter().find(|(id, _)| *id == ev.id) {
                let _ = sender.send(*action);
                context.request_repaint();
            }
        })));

        #[cfg(not(target_os = "macos"))]
        {
            let sender = tx.clone();
            let context = ctx.clone();
            TrayIconEvent::set_event_handler(Some(move |ev| {
                if matches!(
                    ev,
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    }
                ) {
                    let _ = sender.send(Action::Capture);
                    context.request_repaint();
                }
            }));
        }

        let pixels = app_icon_rgba();
        let tray = TrayIconBuilder::new()
            .with_tooltip("shitdown")
            .with_menu(Box::new(menu.clone()))
            .with_menu_on_left_click(cfg!(target_os = "macos"))
            .with_icon(tray_icon::Icon::from_rgba(pixels, 32, 32).map_err(|e| e.to_string())?)
            .build()
            .map_err(|e| e.to_string())?;

        let manager = GlobalHotKeyManager::new().map_err(|e| e.to_string())?;
        let (hotkey, parse_warn) = match parse_hotkey(shortcut) {
            Ok(hk) => (hk, None),
            Err(e) => {
                #[cfg(target_os = "macos")]
                let fallback = HotKey::new(
                    Some(
                        global_hotkey::hotkey::Modifiers::META
                            | global_hotkey::hotkey::Modifiers::SHIFT,
                    ),
                    global_hotkey::hotkey::Code::KeyX,
                );
                #[cfg(not(target_os = "macos"))]
                let fallback = HotKey::new(None, global_hotkey::hotkey::Code::PrintScreen);
                (
                    fallback,
                    Some(format!("Invalid saved shortcut ({shortcut}): {e}.")),
                )
            }
        };
        let error = parse_warn.or_else(|| {
            manager
                .register(hotkey)
                .err()
                .map(|e| format!("Global shortcut unavailable ({shortcut}): {e}."))
        });
        let registered = if error.is_none() {
            Some(hotkey)
        } else {
            manager.register(hotkey).ok().map(|()| hotkey)
        };

        let context = ctx.clone();
        GlobalHotKeyEvent::set_event_handler(Some(move |ev: GlobalHotKeyEvent| {
            if ev.state == HotKeyState::Pressed {
                let _ = tx.send(Action::Capture);
                context.request_repaint();
            }
        }));

        let (upd_tx, upd_rx) = mpsc::channel::<String>();
        if auto_check_updates {
            let ctx_upd = ctx.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(3));
                loop {
                    if let Some(tag) = check_latest_release() {
                        let _ = upd_tx.send(tag);
                        ctx_upd.request_repaint();
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_secs(30 * 60));
                }
            });
        }

        Ok((
            Self {
                _tray: tray,
                menu,
                update_item,
                update_shown: false,
                upd_rx,
                manager,
                hotkey: registered,
                events: rx,
            },
            error,
        ))
    }

    pub fn poll_actions(&mut self) -> Vec<Action> {
        if !self.update_shown
            && let Ok(tag) = self.upd_rx.try_recv()
        {
            self.update_shown = true;
            self.update_item
                .set_text(format!("Update available ({tag})"));
            self.update_item.set_enabled(true);
            let _ = self.menu.prepend(&PredefinedMenuItem::separator());
            let _ = self.menu.prepend(&self.update_item);
            let _ = self
                ._tray
                .set_tooltip(Some(format!("shitdown — Update available ({tag})")));
        }
        self.events.try_iter().collect()
    }

    #[allow(dead_code)]
    pub fn set_hotkey(&mut self, value: &str) -> Result<(), String> {
        let next = parse_hotkey(value)?;
        if self.hotkey == Some(next) {
            return Ok(());
        }
        self.manager.register(next).map_err(|e| e.to_string())?;
        if let Some(old) = self.hotkey {
            let _ = self.manager.unregister(old);
        }
        self.hotkey = Some(next);
        Ok(())
    }
}

/// Pure Win32 tray + global-hotkey daemon with ZERO OpenGL/GPU context (~5 MB RAM, 0% CPU).
/// Runs a blocking `GetMessageW` loop and invokes `on_action` on every tray/menu/hotkey event.
/// Returning `false` from `on_action` exits the daemon cleanly.
#[cfg(windows)]
pub fn run_win32_daemon(
    shortcut: &str,
    auto_check_updates: bool,
    mut on_action: impl FnMut(Action) -> bool,
) -> Result<(), String> {
    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }
    #[repr(C)]
    struct Msg {
        hwnd: isize,
        message: u32,
        wparam: usize,
        lparam: isize,
        time: u32,
        pt: Point,
        lprivate: u32,
    }
    #[repr(C)]
    struct WndClassExW {
        cb_size: u32,
        style: u32,
        wnd_proc: unsafe extern "system" fn(isize, u32, usize, isize) -> isize,
        cls_extra: i32,
        wnd_extra: i32,
        instance: isize,
        icon: isize,
        cursor: isize,
        background: isize,
        menu_name: *const u16,
        class_name: *const u16,
        icon_sm: isize,
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetMessageW(lp_msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
        fn TranslateMessage(lp_msg: *const Msg) -> i32;
        fn DispatchMessageW(lp_msg: *const Msg) -> isize;
        fn PostQuitMessage(exit_code: i32);
        fn PostThreadMessageW(thread_id: u32, msg: u32, wparam: usize, lparam: isize) -> i32;
        fn DefWindowProcW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize;
        fn RegisterClassExW(wc: *const WndClassExW) -> u16;
        fn CreateWindowExW(
            ex_style: u32,
            class_name: *const u16,
            window_name: *const u16,
            style: u32,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            parent: isize,
            menu: isize,
            instance: isize,
            param: *const std::ffi::c_void,
        ) -> isize;
        fn DestroyWindow(hwnd: isize) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThreadId() -> u32;
        fn GetModuleHandleW(module_name: *const u16) -> isize;
    }

    // Hidden top-level window that responds cleanly to WM_CLOSE / WM_QUERYENDSESSION /
    // WM_ENDSESSION so Windows Installer (Restart Manager), Inno Setup, and OS shutdown
    // close shitdown cleanly in <10ms without hanging or leaving ghost tray icons.
    unsafe extern "system" fn shutdown_wnd_proc(
        hwnd: isize,
        msg: u32,
        wparam: usize,
        lparam: isize,
    ) -> isize {
        const WM_CLOSE: u32 = 0x0010;
        const WM_QUERYENDSESSION: u32 = 0x0011;
        const WM_ENDSESSION: u32 = 0x0016;
        match msg {
            WM_QUERYENDSESSION => 1,
            WM_CLOSE | WM_ENDSESSION => {
                unsafe {
                    PostQuitMessage(0);
                }
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    let cls: Vec<u16> = "shitdown_daemon_wnd\0".encode_utf16().collect();
    let title: Vec<u16> = "shitdown\0".encode_utf16().collect();
    let shutdown_hwnd = unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        let wc = WndClassExW {
            cb_size: std::mem::size_of::<WndClassExW>() as u32,
            style: 0,
            wnd_proc: shutdown_wnd_proc,
            cls_extra: 0,
            wnd_extra: 0,
            instance: hinst,
            icon: 0,
            cursor: 0,
            background: 0,
            menu_name: std::ptr::null(),
            class_name: cls.as_ptr(),
            icon_sm: 0,
        };
        RegisterClassExW(&wc);
        CreateWindowExW(
            0,
            cls.as_ptr(),
            title.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            hinst,
            std::ptr::null(),
        )
    };

    let menu = Menu::new();
    let (tx, rx) = mpsc::channel();
    let mut menu_actions = Vec::new();

    // Hidden/disabled until background check finds a newer GitHub release
    let update_item = MenuItem::new("Update available", false, None);
    let take = MenuItem::new("Take Screenshot", true, None);
    let launcher = MenuItem::new("Open Launcher", true, None);
    let history = MenuItem::new("Upload History", true, None);
    let save_path = MenuItem::new("Open Save Path", true, None);
    let config = MenuItem::new("Configuration", true, None);
    let about = MenuItem::new("About", true, None);
    let quit = MenuItem::new("Quit", true, None);

    menu.append(&take).map_err(|e| e.to_string())?;
    menu.append(&launcher).map_err(|e| e.to_string())?;
    menu.append(&history).map_err(|e| e.to_string())?;
    menu.append(&PredefinedMenuItem::separator())
        .map_err(|e| e.to_string())?;
    menu.append(&save_path).map_err(|e| e.to_string())?;
    menu.append(&config).map_err(|e| e.to_string())?;
    menu.append(&PredefinedMenuItem::separator())
        .map_err(|e| e.to_string())?;
    menu.append(&about).map_err(|e| e.to_string())?;
    menu.append(&PredefinedMenuItem::separator())
        .map_err(|e| e.to_string())?;
    menu.append(&quit).map_err(|e| e.to_string())?;

    menu_actions.push((update_item.id().clone(), Action::Update));
    menu_actions.push((take.id().clone(), Action::Capture));
    menu_actions.push((launcher.id().clone(), Action::Launcher));
    menu_actions.push((history.id().clone(), Action::History));
    menu_actions.push((save_path.id().clone(), Action::SavePath));
    menu_actions.push((config.id().clone(), Action::Configuration));
    menu_actions.push((about.id().clone(), Action::About));
    menu_actions.push((quit.id().clone(), Action::Quit));

    let sender = tx.clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |ev: MenuEvent| {
        if let Some((_, action)) = menu_actions.iter().find(|(id, _)| *id == ev.id) {
            let _ = sender.send(*action);
        }
    })));

    let sender = tx.clone();
    TrayIconEvent::set_event_handler(Some(move |ev| {
        if matches!(
            ev,
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }
        ) {
            let _ = sender.send(Action::Capture);
        }
    }));

    let pixels = app_icon_rgba();
    let tray = TrayIconBuilder::new()
        .with_tooltip("shitdown")
        .with_menu(Box::new(menu.clone()))
        .with_menu_on_left_click(false)
        .with_icon(tray_icon::Icon::from_rgba(pixels, 32, 32).map_err(|e| e.to_string())?)
        .build()
        .map_err(|e| e.to_string())?;

    let manager = GlobalHotKeyManager::new().map_err(|e| e.to_string())?;
    let hotkey = parse_hotkey(shortcut)
        .unwrap_or_else(|_| HotKey::new(None, global_hotkey::hotkey::Code::PrintScreen));
    let _ = manager.register(hotkey);

    GlobalHotKeyEvent::set_event_handler(Some(move |ev: GlobalHotKeyEvent| {
        if ev.state == HotKeyState::Pressed {
            let _ = tx.send(Action::Capture);
        }
    }));

    // Background update check: once 3s after launch, then every 30 min until a newer release is found.
    let (upd_tx, upd_rx) = mpsc::channel::<String>();
    if auto_check_updates {
        let tid = unsafe { GetCurrentThreadId() };
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(3));
            loop {
                if let Some(tag) = check_latest_release() {
                    let _ = upd_tx.send(tag);
                    unsafe {
                        PostThreadMessageW(tid, 0x0400 + 77, 0, 0);
                    }
                    break;
                }
                std::thread::sleep(std::time::Duration::from_secs(30 * 60));
            }
        });
    }

    let mut update_shown = false;
    let mut msg = Msg {
        hwnd: 0,
        message: 0,
        wparam: 0,
        lparam: 0,
        time: 0,
        pt: Point { x: 0, y: 0 },
        lprivate: 0,
    };

    // SAFETY: Standard Win32 message loop for the current thread's tray/hotkey windows.
    unsafe {
        while GetMessageW(&mut msg, 0, 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            if !update_shown && let Ok(tag) = upd_rx.try_recv() {
                update_shown = true;
                update_item.set_text(format!("Update available ({tag})"));
                update_item.set_enabled(true);
                let _ = menu.prepend(&PredefinedMenuItem::separator());
                let _ = menu.prepend(&update_item);
                let _ = tray.set_tooltip(Some(format!("shitdown — Update available ({tag})")));
            }
            for action in rx.try_iter() {
                if !on_action(action) {
                    PostQuitMessage(0);
                    break;
                }
            }
        }
        if shutdown_hwnd != 0 {
            DestroyWindow(shutdown_hwnd);
        }
    }
    // Notify caller to clean up any child windows even when exited via WM_CLOSE / WM_ENDSESSION.
    let _ = on_action(Action::Quit);
    Ok(())
}

/// Rasterize the exact website `favicon.svg` at 32x32 RGBA for both tray and window icon.
pub fn app_icon_rgba() -> Vec<u8> {
    let svg_bytes = include_bytes!("../assets/favicon.svg");
    if let Ok(tree) = resvg::usvg::Tree::from_data(svg_bytes, &resvg::usvg::Options::default())
        && let Some(mut pixmap) = resvg::tiny_skia::Pixmap::new(32, 32)
    {
        let size = tree.size();
        let sx = 32.0 / size.width().max(1.0);
        let sy = 32.0 / size.height().max(1.0);
        let transform = resvg::tiny_skia::Transform::from_scale(sx, sy);
        resvg::render(&tree, transform, &mut pixmap.as_mut());
        let mut rgba = pixmap.take();
        for px in rgba.as_chunks_mut::<4>().0 {
            let a = px[3] as u16;
            if a > 0 && a < 255 {
                px[0] = ((px[0] as u16 * 255) / a).min(255) as u8;
                px[1] = ((px[1] as u16 * 255) / a).min(255) as u8;
                px[2] = ((px[2] as u16 * 255) / a).min(255) as u8;
            }
        }
        return rgba;
    }
    [202, 255, 64, 255].repeat(32 * 32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_tags() {
        assert!(is_newer_version("v0.2.0", "0.1.0"));
        assert!(is_newer_version("v0.1.1", "0.1.0"));
        assert!(is_newer_version("v1.0.0", "0.9.9"));
        assert!(!is_newer_version("v0.1.0", "0.1.0"));
        assert!(!is_newer_version("v0.0.9", "0.1.0"));
    }

    #[test]
    fn single_instance_guard_blocks_duplicates_until_dropped() {
        let name = format!("unit_test_{}", std::process::id());
        let first = SingleInstanceGuard::try_acquire(&name);
        assert!(first.is_some());
        assert!(SingleInstanceGuard::try_acquire(&name).is_none());
        drop(first);
        assert!(SingleInstanceGuard::try_acquire(&name).is_some());
    }
}
