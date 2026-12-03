use image::{RgbaImage, imageops};

/// Captured screen buffer along with its virtual desktop origin (in physical pixels).
pub struct CapturedDesktop {
    pub image: RgbaImage,
    pub origin_x: i32,
    pub origin_y: i32,
}

/// On macOS, use Apple's native `/usr/sbin/screencapture` (ScreenCaptureKit-backed on macOS 15+)
/// because `CGDisplayCreateImage` in `xcap` is deprecated on Sequoia and frequently returns only
/// the desktop wallpaper even when Screen Recording permission is granted.
#[cfg(target_os = "macos")]
fn capture_display_macos(display_num: usize) -> Option<RgbaImage> {
    let pid = std::process::id();
    let base = std::env::temp_dir().join(format!("shitdown-cap-{pid}-{display_num}"));
    for (ext, fmt) in [("bmp", "bmp"), ("png", "png")] {
        let path = base.with_extension(ext);
        let status = std::process::Command::new("/usr/sbin/screencapture")
            .args([
                "-x",
                "-t",
                fmt,
                "-D",
                &display_num.to_string(),
                path.to_string_lossy().as_ref(),
            ])
            .status()
            .ok()?;
        if status.success() {
            let img = image::open(&path).ok().map(|i| i.to_rgba8());
            let _ = std::fs::remove_file(&path);
            if img.is_some() {
                return img;
            }
        } else {
            let _ = std::fs::remove_file(&path);
        }
    }
    None
}

fn capture_monitor_image(m: &xcap::Monitor, display_num: usize) -> Result<RgbaImage, String> {
    #[cfg(target_os = "macos")]
    {
        if let Some(img) = capture_display_macos(display_num) {
            return Ok(img);
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = display_num;
    m.capture_image().map_err(|e| e.to_string())
}

/// Capture either a single monitor (`single_index = Some(i)`) or the entire multi-monitor
/// virtual desktop stitched into one `RgbaImage`.
pub fn capture_desktop(single_index: Option<usize>) -> Result<CapturedDesktop, String> {
    let monitors = xcap::Monitor::all().map_err(|e| e.to_string())?;
    if monitors.is_empty() {
        return Err("No monitors available.".into());
    }

    if let Some(idx) = single_index {
        let (mon_idx, m) = if idx == 0 {
            monitors
                .iter()
                .enumerate()
                .find(|(_, m)| m.is_primary().unwrap_or(false))
                .or_else(|| monitors.iter().enumerate().next())
        } else {
            monitors
                .get(idx)
                .map(|m| (idx, m))
                .or_else(|| monitors.iter().enumerate().next())
        }
        .ok_or_else(|| "Selected monitor unavailable.".to_string())?;
        let image = capture_monitor_image(m, mon_idx + 1)?;
        let ox = m.x().unwrap_or(0);
        let oy = m.y().unwrap_or(0);
        return Ok(CapturedDesktop {
            image,
            origin_x: ox,
            origin_y: oy,
        });
    }

    if monitors.len() == 1 {
        let m = &monitors[0];
        let image = capture_monitor_image(m, 1)?;
        return Ok(CapturedDesktop {
            image,
            origin_x: m.x().unwrap_or(0),
            origin_y: m.y().unwrap_or(0),
        });
    }

    // Multi-monitor: capture every monitor and stitch into one virtual canvas
    let mut shots = Vec::with_capacity(monitors.len());
    let mut min_x = i32::MAX;
    let mut min_y = i32::MAX;
    let mut max_x = i32::MIN;
    let mut max_y = i32::MIN;

    for (idx, m) in monitors.iter().enumerate() {
        let Ok(img) = capture_monitor_image(m, idx + 1) else {
            continue;
        };
        let x = m.x().unwrap_or(0);
        let y = m.y().unwrap_or(0);
        let r = x + img.width() as i32;
        let b = y + img.height() as i32;
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(r);
        max_y = max_y.max(b);
        shots.push((x, y, img));
    }

    if shots.is_empty() || max_x <= min_x || max_y <= min_y {
        return Err("Failed to capture any monitor.".into());
    }

    let total_w = (max_x - min_x) as u32;
    let total_h = (max_y - min_y) as u32;
    let mut canvas = RgbaImage::new(total_w, total_h);

    for (x, y, img) in shots {
        imageops::overlay(&mut canvas, &img, (x - min_x) as i64, (y - min_y) as i64);
    }

    Ok(CapturedDesktop {
        image: canvas,
        origin_x: min_x,
        origin_y: min_y,
    })
}
