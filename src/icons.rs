use eframe::egui::ImageSource;

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Pencil,
    Line,
    Arrow,
    Selection,
    Rectangle,
    Circle,
    Marker,
    Text,
    CircleCount,
    Pixelate,
    Invert,
    Move,
    Undo,
    Redo,
    Copy,
    Save,
    Upload,
    Pin,
    Exit,
    Accept,
    Config,
    Graphics,
    NameEdition,
    Apps,
    Colorize,
    Filepath,
    Shortcut,
    Close,
    SizeIncrease,
    SizeDecrease,
}

impl Icon {
    /// Black Material SVG icon (for light backgrounds like `#caff40` lime).
    pub fn source(self) -> ImageSource<'static> {
        match self {
            Icon::Pencil => egui_svg(
                "bytes://b/pencil.svg",
                include_bytes!("../assets/icons/pencil.svg"),
            ),
            Icon::Line => egui_svg(
                "bytes://b/line.svg",
                include_bytes!("../assets/icons/line.svg"),
            ),
            Icon::Arrow => egui_svg(
                "bytes://b/arrow.svg",
                include_bytes!("../assets/icons/arrow-bottom-left.svg"),
            ),
            Icon::Selection => egui_svg(
                "bytes://b/selection.svg",
                include_bytes!("../assets/icons/square-outline.svg"),
            ),
            Icon::Rectangle => egui_svg(
                "bytes://b/rectangle.svg",
                include_bytes!("../assets/icons/square.svg"),
            ),
            Icon::Circle => egui_svg(
                "bytes://b/circle.svg",
                include_bytes!("../assets/icons/circle-outline.svg"),
            ),
            Icon::Marker => egui_svg(
                "bytes://b/marker.svg",
                include_bytes!("../assets/icons/marker.svg"),
            ),
            Icon::Text => egui_svg(
                "bytes://b/text.svg",
                include_bytes!("../assets/icons/format-text.svg"),
            ),
            Icon::CircleCount => egui_svg(
                "bytes://b/circlecount.svg",
                include_bytes!("../assets/icons/circlecount-outline.svg"),
            ),
            Icon::Pixelate => egui_svg(
                "bytes://b/pixelate.svg",
                include_bytes!("../assets/icons/pixelate.svg"),
            ),
            Icon::Invert => egui_svg(
                "bytes://b/invert.svg",
                include_bytes!("../assets/icons/invert.svg"),
            ),
            Icon::Move => egui_svg(
                "bytes://b/move.svg",
                include_bytes!("../assets/icons/cursor-move.svg"),
            ),
            Icon::Undo => egui_svg(
                "bytes://b/undo.svg",
                include_bytes!("../assets/icons/undo-variant.svg"),
            ),
            Icon::Redo => egui_svg(
                "bytes://b/redo.svg",
                include_bytes!("../assets/icons/redo-variant.svg"),
            ),
            Icon::Copy => egui_svg(
                "bytes://b/copy.svg",
                include_bytes!("../assets/icons/content-copy.svg"),
            ),
            Icon::Save => egui_svg(
                "bytes://b/save.svg",
                include_bytes!("../assets/icons/content-save.svg"),
            ),
            Icon::Upload => egui_svg(
                "bytes://b/upload.svg",
                include_bytes!("../assets/icons/cloud-upload.svg"),
            ),
            Icon::Pin => egui_svg(
                "bytes://b/pin.svg",
                include_bytes!("../assets/icons/pin.svg"),
            ),
            Icon::Exit => egui_svg(
                "bytes://b/exit.svg",
                include_bytes!("../assets/icons/close.svg"),
            ),
            Icon::Accept => egui_svg(
                "bytes://b/accept.svg",
                include_bytes!("../assets/icons/accept.svg"),
            ),
            Icon::Config => egui_svg(
                "bytes://b/config.svg",
                include_bytes!("../assets/icons/config.svg"),
            ),
            Icon::Graphics => egui_svg(
                "bytes://b/graphics.svg",
                include_bytes!("../assets/icons/graphics.svg"),
            ),
            Icon::NameEdition => egui_svg(
                "bytes://b/name_edition.svg",
                include_bytes!("../assets/icons/name_edition.svg"),
            ),
            Icon::Apps => egui_svg(
                "bytes://b/apps.svg",
                include_bytes!("../assets/icons/apps.svg"),
            ),
            Icon::Colorize => egui_svg(
                "bytes://b/colorize.svg",
                include_bytes!("../assets/icons/colorize.svg"),
            ),
            Icon::Filepath => egui_svg(
                "bytes://b/filepath.svg",
                include_bytes!("../assets/icons/filepath.svg"),
            ),
            Icon::Shortcut => egui_svg(
                "bytes://b/shortcut.svg",
                include_bytes!("../assets/icons/shortcut.svg"),
            ),
            Icon::Close => egui_svg(
                "bytes://b/close.svg",
                include_bytes!("../assets/icons/close.svg"),
            ),
            Icon::SizeIncrease => egui_svg(
                "bytes://b/plus.svg",
                include_bytes!("../assets/icons/plus.svg"),
            ),
            Icon::SizeDecrease => egui_svg(
                "bytes://b/minus.svg",
                include_bytes!("../assets/icons/minus.svg"),
            ),
        }
    }

    /// White Material SVG icon (for dark backgrounds).
    pub fn white_source(self) -> ImageSource<'static> {
        match self {
            Icon::Pencil => egui_svg(
                "bytes://w/pencil.svg",
                include_bytes!("../assets/icons_white/pencil.svg"),
            ),
            Icon::Line => egui_svg(
                "bytes://w/line.svg",
                include_bytes!("../assets/icons_white/line.svg"),
            ),
            Icon::Arrow => egui_svg(
                "bytes://w/arrow.svg",
                include_bytes!("../assets/icons_white/arrow-bottom-left.svg"),
            ),
            Icon::Selection => egui_svg(
                "bytes://w/selection.svg",
                include_bytes!("../assets/icons_white/square-outline.svg"),
            ),
            Icon::Rectangle => egui_svg(
                "bytes://w/rectangle.svg",
                include_bytes!("../assets/icons_white/square.svg"),
            ),
            Icon::Circle => egui_svg(
                "bytes://w/circle.svg",
                include_bytes!("../assets/icons_white/circle-outline.svg"),
            ),
            Icon::Marker => egui_svg(
                "bytes://w/marker.svg",
                include_bytes!("../assets/icons_white/marker.svg"),
            ),
            Icon::Text => egui_svg(
                "bytes://w/text.svg",
                include_bytes!("../assets/icons_white/format-text.svg"),
            ),
            Icon::CircleCount => egui_svg(
                "bytes://w/circlecount.svg",
                include_bytes!("../assets/icons_white/circlecount-outline.svg"),
            ),
            Icon::Pixelate => egui_svg(
                "bytes://w/pixelate.svg",
                include_bytes!("../assets/icons_white/pixelate.svg"),
            ),
            Icon::Invert => egui_svg(
                "bytes://w/invert.svg",
                include_bytes!("../assets/icons_white/invert.svg"),
            ),
            Icon::Move => egui_svg(
                "bytes://w/move.svg",
                include_bytes!("../assets/icons_white/cursor-move.svg"),
            ),
            Icon::Undo => egui_svg(
                "bytes://w/undo.svg",
                include_bytes!("../assets/icons_white/undo-variant.svg"),
            ),
            Icon::Redo => egui_svg(
                "bytes://w/redo.svg",
                include_bytes!("../assets/icons_white/redo-variant.svg"),
            ),
            Icon::Copy => egui_svg(
                "bytes://w/copy.svg",
                include_bytes!("../assets/icons_white/content-copy.svg"),
            ),
            Icon::Save => egui_svg(
                "bytes://w/save.svg",
                include_bytes!("../assets/icons_white/content-save.svg"),
            ),
            Icon::Upload => egui_svg(
                "bytes://w/upload.svg",
                include_bytes!("../assets/icons_white/cloud-upload.svg"),
            ),
            Icon::Pin => egui_svg(
                "bytes://w/pin.svg",
                include_bytes!("../assets/icons_white/pin.svg"),
            ),
            Icon::Exit => egui_svg(
                "bytes://w/exit.svg",
                include_bytes!("../assets/icons_white/close.svg"),
            ),
            Icon::Accept => egui_svg(
                "bytes://w/accept.svg",
                include_bytes!("../assets/icons_white/accept.svg"),
            ),
            Icon::Config => egui_svg(
                "bytes://w/config.svg",
                include_bytes!("../assets/icons_white/config.svg"),
            ),
            Icon::Graphics => egui_svg(
                "bytes://w/graphics.svg",
                include_bytes!("../assets/icons_white/graphics.svg"),
            ),
            Icon::NameEdition => egui_svg(
                "bytes://w/name_edition.svg",
                include_bytes!("../assets/icons_white/name_edition.svg"),
            ),
            Icon::Apps => egui_svg(
                "bytes://w/apps.svg",
                include_bytes!("../assets/icons_white/apps.svg"),
            ),
            Icon::Colorize => egui_svg(
                "bytes://w/colorize.svg",
                include_bytes!("../assets/icons_white/colorize.svg"),
            ),
            Icon::Filepath => egui_svg(
                "bytes://w/filepath.svg",
                include_bytes!("../assets/icons_white/filepath.svg"),
            ),
            Icon::Shortcut => egui_svg(
                "bytes://w/shortcut.svg",
                include_bytes!("../assets/icons_white/shortcut.svg"),
            ),
            Icon::Close => egui_svg(
                "bytes://w/close.svg",
                include_bytes!("../assets/icons_white/close.svg"),
            ),
            Icon::SizeIncrease => egui_svg(
                "bytes://w/plus.svg",
                include_bytes!("../assets/icons_white/plus.svg"),
            ),
            Icon::SizeDecrease => egui_svg(
                "bytes://w/minus.svg",
                include_bytes!("../assets/icons_white/minus.svg"),
            ),
        }
    }

    /// Pick white or black SVG automatically based on background luminance.
    pub fn for_bg(self, bg_rgb: [u8; 3]) -> ImageSource<'static> {
        let luma = 0.299 * bg_rgb[0] as f32 + 0.587 * bg_rgb[1] as f32 + 0.114 * bg_rgb[2] as f32;
        if luma > 140.0 {
            self.source()
        } else {
            self.white_source()
        }
    }
}

fn egui_svg(uri: &'static str, bytes: &'static [u8]) -> ImageSource<'static> {
    ImageSource::Bytes {
        uri: uri.into(),
        bytes: bytes.into(),
    }
}
