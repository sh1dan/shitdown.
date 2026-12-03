use crate::settings::Settings;
use image::{DynamicImage, RgbaImage, codecs::jpeg::JpegEncoder};
use std::{
    fs::File,
    io::{BufWriter, Cursor},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subcommand {
    Tray,
    Gui,
    Full,
    Screen,
    Config,
    Launcher,
    History,
    About,
    Help,
    Version,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CliArgs {
    pub command: Subcommand,
    pub path: Option<PathBuf>,
    pub delay_ms: Option<u64>,
    pub clipboard: bool,
    pub raw: bool,
    pub pin: bool,
    pub upload: bool,
    pub print_geometry: bool,
    pub accept_on_select: bool,
    pub region: Option<[i32; 4]>, // [w, h, x, y]
}

impl Default for CliArgs {
    fn default() -> Self {
        Self {
            command: Subcommand::Tray,
            path: None,
            delay_ms: None,
            clipboard: false,
            raw: false,
            pin: false,
            upload: false,
            print_geometry: false,
            accept_on_select: false,
            region: None,
        }
    }
}

pub fn parse_args<I, S>(args: I) -> Result<CliArgs, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut iter = args.into_iter().map(|s| s.as_ref().to_string());
    let _bin = iter.next();
    let mut out = CliArgs::default();

    let Some(first) = iter.next() else {
        return Ok(out);
    };

    match first.as_str() {
        "gui" => out.command = Subcommand::Gui,
        "full" => out.command = Subcommand::Full,
        "screen" => out.command = Subcommand::Screen,
        "config" => out.command = Subcommand::Config,
        "launcher" => out.command = Subcommand::Launcher,
        "history" => out.command = Subcommand::History,
        "about" => out.command = Subcommand::About,
        "-h" | "--help" | "help" => {
            out.command = Subcommand::Help;
            return Ok(out);
        }
        "-v" | "--version" | "version" => {
            out.command = Subcommand::Version;
            return Ok(out);
        }
        other => return Err(format!("Unknown subcommand: {other}")),
    }

    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-p" | "--path" => {
                let val = iter
                    .next()
                    .ok_or_else(|| "Missing value for --path".to_string())?;
                out.path = Some(PathBuf::from(val));
            }
            "-d" | "--delay" => {
                let val = iter
                    .next()
                    .ok_or_else(|| "Missing value for --delay".to_string())?;
                out.delay_ms = Some(
                    val.parse::<u64>()
                        .map_err(|_| format!("Invalid delay ms: {val}"))?,
                );
            }
            "-c" | "--clipboard" => out.clipboard = true,
            "-r" | "--raw" => out.raw = true,
            "--pin" => out.pin = true,
            "--upload" => out.upload = true,
            "-g" | "--print-geometry" => out.print_geometry = true,
            "-s" | "--accept-on-select" => out.accept_on_select = true,
            "--region" => {
                let val = iter
                    .next()
                    .ok_or_else(|| "Missing value for --region".to_string())?;
                out.region = Some(parse_region(&val)?);
            }
            "-h" | "--help" => {
                out.command = Subcommand::Help;
                return Ok(out);
            }
            other => return Err(format!("Unknown option: {other}")),
        }
    }

    if out.raw && out.print_geometry {
        return Err("--raw and --print-geometry cannot be used together.".into());
    }

    Ok(out)
}

/// Parse geometry string `WxH+x+y` (supports negative x/y offsets).
pub fn parse_region(spec: &str) -> Result<[i32; 4], String> {
    let s = spec.trim();
    let (wh, rest) = s
        .split_once(['+', '-'])
        .ok_or_else(|| format!("Invalid region '{spec}', expected WxH+x+y"))?;
    let sign_x = if s[wh.len()..].starts_with('-') {
        -1
    } else {
        1
    };
    let (w_str, h_str) = wh
        .split_once(['x', 'X'])
        .ok_or_else(|| format!("Invalid region '{spec}', expected WxH+x+y"))?;
    let (x_str, y_str) = rest
        .split_once(['+', '-'])
        .ok_or_else(|| format!("Invalid region '{spec}', expected WxH+x+y"))?;
    let sign_y = if rest[x_str.len()..].starts_with('-') {
        -1
    } else {
        1
    };

    let w: i32 = w_str
        .parse()
        .map_err(|_| format!("Invalid width in '{spec}'"))?;
    let h: i32 = h_str
        .parse()
        .map_err(|_| format!("Invalid height in '{spec}'"))?;
    let x: i32 = x_str
        .parse::<i32>()
        .map_err(|_| format!("Invalid x in '{spec}'"))?
        * sign_x;
    let y: i32 = y_str
        .parse::<i32>()
        .map_err(|_| format!("Invalid y in '{spec}'"))?
        * sign_y;

    if w <= 0 || h <= 0 {
        return Err(format!(
            "Region width and height must be positive: '{spec}'"
        ));
    }
    Ok([w, h, x, y])
}

/// Resolve an output path (directory vs file, extension fallback, `_1`/`_2` collision avoidance):
/// 1. Nonexistent parent directory -> Err
/// 2. Directory path -> append generated strftime filename
/// 3. Missing extension -> append preferred extension (`.png` / `.jpg` / `.bmp`)
/// 4. Existing file -> append `_1`, `_2`, ... to stem so existing files are never overwritten
pub fn resolve_output_path(input: &Path, settings: &Settings) -> Result<PathBuf, String> {
    let base = if input.is_dir() {
        input.join(settings.filename())
    } else {
        let parent = input.parent().filter(|p| !p.as_os_str().is_empty());
        if let Some(p) = parent
            && !p.exists()
        {
            return Err(format!(
                "Invalid save path: directory '{}' does not exist.",
                p.display()
            ));
        }
        if input.extension().is_none() {
            let ext = match settings.preferred_ext.as_str() {
                "jpg" | "jpeg" => "jpg",
                "bmp" => "bmp",
                _ => "png",
            };
            input.with_extension(ext)
        } else {
            input.to_path_buf()
        }
    };

    if !base.exists() {
        return Ok(base);
    }

    let stem = base
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("screenshot");
    let ext = base.extension().and_then(|e| e.to_str()).unwrap_or("png");
    let parent = base.parent().unwrap_or_else(|| Path::new("."));

    for n in 1..=9999 {
        let candidate = parent.join(format!("{stem}_{n}.{ext}"));
        if !candidate.exists() {
            return Ok(candidate);
        }
    }
    Err("Could not find an available unique filename.".into())
}

/// Save an `RgbaImage` respecting extension (`.png`, `.jpg`/`.jpeg`, `.bmp`) and `jpeg_quality`.
pub fn save_image_formatted(img: &RgbaImage, path: &Path, jpeg_quality: u8) -> Result<(), String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_else(|| "png".into());

    match ext.as_str() {
        "jpg" | "jpeg" => {
            let file = File::create(path).map_err(|e| e.to_string())?;
            let writer = BufWriter::new(file);
            let mut encoder = JpegEncoder::new_with_quality(writer, jpeg_quality.clamp(1, 100));
            let rgb = DynamicImage::ImageRgba8(img.clone()).to_rgb8();
            encoder
                .encode_image(&DynamicImage::ImageRgb8(rgb))
                .map_err(|e| e.to_string())
        }
        "bmp" => img
            .save_with_format(path, image::ImageFormat::Bmp)
            .map_err(|e| e.to_string()),
        _ => img
            .save_with_format(path, image::ImageFormat::Png)
            .map_err(|e| e.to_string()),
    }
}

pub fn encode_png(img: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    img.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cli_commands_and_flags() {
        let a = parse_args(["shitdown", "full", "-p", "out.png", "-c", "-d", "500"]).unwrap();
        assert_eq!(a.command, Subcommand::Full);
        assert_eq!(a.path, Some(PathBuf::from("out.png")));
        assert_eq!(a.delay_ms, Some(500));
        assert!(a.clipboard);

        let b = parse_args([
            "shitdown",
            "gui",
            "--region",
            "800x600+100-50",
            "--accept-on-select",
        ])
        .unwrap();
        assert_eq!(b.command, Subcommand::Gui);
        assert_eq!(b.region, Some([800, 600, 100, -50]));
        assert!(b.accept_on_select);

        // --raw and --print-geometry are mutually exclusive (action_options.sh line 120)
        assert!(parse_args(["shitdown", "gui", "--raw", "--print-geometry"]).is_err());
    }

    #[test]
    fn path_option_resolves_directories_and_collisions() {
        let dir = std::env::temp_dir().join(format!("shitdown_path_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let settings = Settings::default();

        // 1. Nonexistent directory -> error
        assert!(resolve_output_path(&dir.join("nonexistent/file.png"), &settings).is_err());

        // 2. Directory path -> generates strftime .png inside directory
        let in_dir = resolve_output_path(&dir, &settings).unwrap();
        assert_eq!(in_dir.parent().unwrap(), dir);
        assert!(in_dir.extension().unwrap() == "png");

        // 3. Missing suffix -> appends .png
        let no_ext = resolve_output_path(&dir.join("without_suffix"), &settings).unwrap();
        assert_eq!(no_ext, dir.join("without_suffix.png"));

        // 4. Custom suffix .jpg preserved
        let jpg = resolve_output_path(&dir.join("photo.jpg"), &settings).unwrap();
        assert_eq!(jpg, dir.join("photo.jpg"));

        // 5. Existing file -> appends _1
        let existing = dir.join("absolute.png");
        std::fs::write(&existing, b"x").unwrap();
        let next = resolve_output_path(&existing, &settings).unwrap();
        assert_eq!(next, dir.join("absolute_1.png"));

        // 6. Save PNG, JPG (with quality), and BMP cleanly
        let img = RgbaImage::from_pixel(16, 16, image::Rgba([202, 255, 64, 255]));
        save_image_formatted(&img, &dir.join("out.png"), 75).unwrap();
        save_image_formatted(&img, &dir.join("out.jpg"), 80).unwrap();
        save_image_formatted(&img, &dir.join("out.bmp"), 75).unwrap();
        assert!(dir.join("out.png").exists());
        assert!(dir.join("out.jpg").exists());
        assert!(dir.join("out.bmp").exists());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
