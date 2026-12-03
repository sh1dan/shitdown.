use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Default shitdown.cc lime accent (#caff40).
pub const LIME_RGB: [u8; 3] = [202, 255, 64];
pub const CONTRAST_RGB: [u8; 3] = [122, 163, 24];

/// Default preset color palette (with shitdown lime first).
pub const DEFAULT_PALETTE: [[u8; 3]; 10] = [
    [202, 255, 64],  // Shitdown Lime
    [255, 59, 48],   // Red
    [255, 149, 0],   // Orange
    [255, 204, 0],   // Yellow
    [52, 199, 89],   // Green
    [0, 199, 190],   // Teal
    [0, 122, 255],   // Blue
    [175, 82, 222],  // Purple
    [255, 255, 255], // White
    [20, 20, 22],    // Black
];

pub const ALL_BUTTON_IDS: [&str; 23] = [
    "pencil",
    "line",
    "arrow",
    "selection",
    "rectangle",
    "circle",
    "marker",
    "text",
    "pixelate",
    "invert",
    "circlecount",
    "move",
    "undo",
    "redo",
    "copy",
    "save",
    "upload",
    "openwith",
    "exit",
    "pin",
    "sizeincrease",
    "sizedecrease",
    "accept",
];

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GeometryLocation {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Center,
    Off,
}

impl GeometryLocation {
    pub const ALL: [GeometryLocation; 6] = [
        GeometryLocation::TopLeft,
        GeometryLocation::TopRight,
        GeometryLocation::BottomLeft,
        GeometryLocation::BottomRight,
        GeometryLocation::Center,
        GeometryLocation::Off,
    ];

    pub fn label(self) -> &'static str {
        match self {
            GeometryLocation::TopLeft => "Top Left",
            GeometryLocation::TopRight => "Top Right",
            GeometryLocation::BottomLeft => "Bottom Left",
            GeometryLocation::BottomRight => "Bottom Right",
            GeometryLocation::Center => "Center",
            GeometryLocation::Off => "Off",
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub save_dir: PathBuf,
    pub fixed_path: bool,
    pub preferred_ext: String,
    pub filename: String,
    /// Backdrop dimming opacity (0..=255), default ~160 (~63%).
    pub opacity: u8,
    /// UI accent color, defaults to shitdown lime.
    pub ui_color: [u8; 3],
    /// Secondary contrast color.
    pub contrast_color: [u8; 3],
    /// Active drawing color.
    pub draw_color: [u8; 3],
    /// Custom user color wheel presets.
    pub user_colors: Vec<[u8; 3]>,
    /// Enabled toolbar buttons by ID.
    pub enabled_buttons: Vec<String>,
    /// UI language code (`auto`, `en`, `ru`, ...).
    pub ui_language: String,
    /// Active stroke thickness in pixels.
    pub thickness: u32,
    pub undo_limit: usize,

    // General tab checkboxes
    pub launch_at_startup: bool,
    pub auto_unload_memory: bool,
    pub show_tray_icon: bool,
    pub show_desktop_notifications: bool,
    pub show_abort_notifications: bool,
    pub auto_check_updates: bool,
    pub show_welcome_on_launch: bool,
    pub ask_before_quit_capture: bool,
    pub allow_multiple_instances: bool,
    pub use_last_region: bool,
    pub show_help: bool,
    pub show_side_panel_button: bool,
    pub copy_on_double_click: bool,
    pub save_after_copy: bool,
    pub copy_path_after_save: bool,
    pub anti_alias_pin_zoom: bool,
    pub insecure_pixelate: bool,
    pub capture_active_monitor: bool,
    pub use_large_palette: bool,
    pub geometry_timeout_ms: u32,
    pub show_magnifier: bool,
    pub square_magnifier: bool,
    pub jpeg_quality: u8,
    pub reverse_arrow: bool,
    pub counter_outline: bool,
    pub copy_url_after_upload: bool,

    pub geometry_location: GeometryLocation,
    pub last_region: [i32; 4], // [w, h, x, y]
    pub hotkey: String,
    pub delay_ms: u64,
}

impl Default for Settings {
    fn default() -> Self {
        #[cfg(windows)]
        let home = std::env::var_os("USERPROFILE").map(PathBuf::from);
        #[cfg(not(windows))]
        let home = std::env::var_os("HOME").map(PathBuf::from);
        Self {
            save_dir: home.unwrap_or_else(|| PathBuf::from(".")).join("Pictures"),
            fixed_path: false,
            preferred_ext: "png".into(),
            filename: "%Y-%m-%d_%H-%M-%S".into(),
            opacity: 160,
            ui_color: LIME_RGB,
            contrast_color: CONTRAST_RGB,
            draw_color: [255, 59, 48],
            user_colors: DEFAULT_PALETTE.to_vec(),
            enabled_buttons: ALL_BUTTON_IDS.iter().map(|s| (*s).to_string()).collect(),
            ui_language: "auto".into(),
            thickness: 4,
            undo_limit: 100,
            launch_at_startup: true,
            auto_unload_memory: false,
            show_tray_icon: true,
            show_desktop_notifications: true,
            show_abort_notifications: true,
            auto_check_updates: true,
            show_welcome_on_launch: false,
            ask_before_quit_capture: false,
            allow_multiple_instances: false,
            use_last_region: false,
            show_help: true,
            show_side_panel_button: true,
            copy_on_double_click: true,
            save_after_copy: false,
            copy_path_after_save: false,
            anti_alias_pin_zoom: true,
            insecure_pixelate: false,
            capture_active_monitor: false,
            use_large_palette: false,
            geometry_timeout_ms: 3000,
            show_magnifier: false,
            square_magnifier: false,
            jpeg_quality: 75,
            reverse_arrow: false,
            counter_outline: true,
            copy_url_after_upload: true,
            geometry_location: GeometryLocation::BottomRight,
            last_region: [0, 0, 0, 0],
            hotkey: {
                #[cfg(target_os = "macos")]
                {
                    "Super+Shift+KeyX".into()
                }
                #[cfg(not(target_os = "macos"))]
                {
                    "PrintScreen".into()
                }
            },
            delay_ms: 250,
        }
    }
}

impl Settings {
    pub fn path() -> PathBuf {
        #[cfg(windows)]
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        #[cfg(not(windows))]
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("shitdown/settings.json")
    }

    pub fn load() -> Self {
        let mut s: Self = std::fs::read(Self::path())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        if s.user_colors.is_empty() {
            s.user_colors = DEFAULT_PALETTE.to_vec();
        }
        if s.enabled_buttons.is_empty() {
            s.enabled_buttons = ALL_BUTTON_IDS.iter().map(|id| (*id).to_string()).collect();
        }
        s
    }

    pub fn is_button_enabled(&self, id: &str) -> bool {
        self.enabled_buttons.iter().any(|b| b == id)
    }

    pub fn set_button_enabled(&mut self, id: &str, enabled: bool) {
        if enabled {
            if !self.is_button_enabled(id) {
                self.enabled_buttons.push(id.to_string());
            }
        } else {
            self.enabled_buttons.retain(|b| b != id);
        }
    }

    pub fn validate(&mut self) -> Result<(), String> {
        self.thickness = self.thickness.clamp(1, 60);
        self.undo_limit = self.undo_limit.clamp(1, 200);
        self.delay_ms = self.delay_ms.clamp(0, 10000);
        self.jpeg_quality = self.jpeg_quality.clamp(1, 100);
        if chrono::format::StrftimeItems::new(&self.filename)
            .any(|x| matches!(x, chrono::format::Item::Error))
        {
            return Err("Invalid filename date format.".into());
        }
        crate::desktop::parse_hotkey(&self.hotkey)?;
        Ok(())
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(
            path,
            serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())
    }

    pub fn export_to(&self, path: &std::path::Path) -> Result<(), String> {
        std::fs::write(
            path,
            serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())
    }

    pub fn import_from(path: &std::path::Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        let mut s: Self = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        s.validate()?;
        Ok(s)
    }

    pub fn filename(&self) -> String {
        let value = if chrono::format::StrftimeItems::new(&self.filename)
            .any(|x| matches!(x, chrono::format::Item::Error))
        {
            "screenshot".into()
        } else {
            chrono::Local::now().format(&self.filename).to_string()
        };
        let value: String = value
            .chars()
            .map(|c| {
                if c.is_control() || "<>:\"/\\|?*".contains(c) {
                    '_'
                } else {
                    c
                }
            })
            .take(120)
            .collect();
        let trimmed = value.trim_matches([' ', '.']);
        let ext = match self.preferred_ext.as_str() {
            "jpg" | "jpeg" => "jpg",
            "bmp" => "bmp",
            _ => "png",
        };
        format!(
            "{}.{ext}",
            if trimmed.is_empty() {
                "screenshot"
            } else {
                trimmed
            }
        )
    }
}

pub fn rgb_to_hex(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

pub fn hex_to_rgb(hex: &str) -> Option<[u8; 3]> {
    let s = hex.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some([r, g, b])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_filename() {
        let s = Settings {
            filename: "../a:b/%Y".into(),
            ..Default::default()
        };
        let name = s.filename();
        assert!(!name.contains('/'));
        assert!(!name.contains(':'));
        assert!(name.ends_with(".png"));
    }

    #[test]
    fn invalid_format_is_rejected() {
        let mut s = Settings {
            filename: "%Q".into(),
            ..Default::default()
        };
        assert!(s.validate().is_err());
    }

    #[test]
    fn hex_roundtrip() {
        assert_eq!(hex_to_rgb("#caff40"), Some([202, 255, 64]));
        assert_eq!(rgb_to_hex([202, 255, 64]), "#caff40");
    }
}
