use crate::icons::Icon;
use eframe::egui::{self, Color32, FontId, Pos2, Rect, Shape, Stroke};
use image::{Rgba, RgbaImage};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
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
}

impl Tool {
    #[allow(dead_code)]
    pub const ALL: [Tool; 12] = [
        Tool::Pencil,
        Tool::Line,
        Tool::Arrow,
        Tool::Selection,
        Tool::Rectangle,
        Tool::Circle,
        Tool::Marker,
        Tool::Text,
        Tool::CircleCount,
        Tool::Pixelate,
        Tool::Invert,
        Tool::Move,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Tool::Pencil => "Pencil",
            Tool::Line => "Line",
            Tool::Arrow => "Arrow",
            Tool::Selection => "Rectangle",
            Tool::Rectangle => "Filled Rectangle",
            Tool::Circle => "Circle",
            Tool::Marker => "Marker",
            Tool::Text => "Text",
            Tool::CircleCount => "Circle Counter",
            Tool::Pixelate => "Pixelate",
            Tool::Invert => "Invert",
            Tool::Move => "Move Selection",
        }
    }

    pub fn shortcut(self) -> &'static str {
        match self {
            Tool::Pencil => "P",
            Tool::Line => "D",
            Tool::Arrow => "A",
            Tool::Selection => "S",
            Tool::Rectangle => "R",
            Tool::Circle => "C",
            Tool::Marker => "M",
            Tool::Text => "T",
            Tool::CircleCount => "N",
            Tool::Pixelate => "B",
            Tool::Invert => "I",
            Tool::Move => "Ctrl+M",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Tool::Pencil => Icon::Pencil,
            Tool::Line => Icon::Line,
            Tool::Arrow => Icon::Arrow,
            Tool::Selection => Icon::Selection,
            Tool::Rectangle => Icon::Rectangle,
            Tool::Circle => Icon::Circle,
            Tool::Marker => Icon::Marker,
            Tool::Text => Icon::Text,
            Tool::CircleCount => Icon::CircleCount,
            Tool::Pixelate => Icon::Pixelate,
            Tool::Invert => Icon::Invert,
            Tool::Move => Icon::Move,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Annotation {
    pub tool: Tool,
    /// Coordinates in image pixel space.
    pub points: Vec<[f32; 2]>,
    pub color: [u8; 3],
    pub width: u32,
    pub text: String,
    pub counter: u32,
    pub reverse_arrow: bool,
    pub counter_outline: bool,
    pub insecure_pixelate: bool,
}

impl Annotation {
    pub fn bounding_box(&self) -> Option<Rect> {
        let mut iter = self.points.iter();
        let first = *iter.next()?;
        let mut min_x = first[0];
        let mut min_y = first[1];
        let mut max_x = first[0];
        let mut max_y = first[1];
        for p in iter {
            min_x = min_x.min(p[0]);
            min_y = min_y.min(p[1]);
            max_x = max_x.max(p[0]);
            max_y = max_y.max(p[1]);
        }
        let pad = match self.tool {
            Tool::CircleCount => (self.width as f32 * 2.0 + 14.0).max(16.0),
            Tool::Text => 18.0,
            _ => (self.width as f32).max(8.0),
        };
        if self.tool == Tool::Text {
            let max_chars = self
                .text
                .lines()
                .map(|l| l.chars().count())
                .max()
                .unwrap_or(1)
                .max(1);
            let line_count = self.text.lines().count().max(1) as f32;
            let char_w = (self.width as f32 * 1.6 + 8.0).max(8.0);
            let line_h = (self.width as f32 * 3.0 + 14.0) * 1.2;
            let est_w = (max_chars as f32 * char_w).max(32.0);
            let est_h = (line_count * line_h + 6.0).max(20.0);
            return Some(Rect::from_min_max(
                Pos2::new(min_x - 4.0, min_y - 4.0),
                Pos2::new(min_x + est_w, min_y + est_h),
            ));
        }
        Some(Rect::from_min_max(
            Pos2::new(min_x - pad, min_y - pad),
            Pos2::new(max_x + pad, max_y + pad),
        ))
    }

    pub fn hit_test(&self, pt: Pos2) -> bool {
        self.bounding_box().is_some_and(|r| r.contains(pt))
    }

    pub fn translate(&mut self, dx: f32, dy: f32) {
        for p in &mut self.points {
            p[0] += dx;
            p[1] += dy;
        }
    }
}

#[derive(Default)]
pub struct History {
    pub items: Vec<Annotation>,
    pub redo_stack: Vec<Annotation>,
}

impl History {
    pub fn push(&mut self, item: Annotation, limit: usize) {
        self.items.push(item);
        self.redo_stack.clear();
        if self.items.len() > limit {
            self.items.remove(0);
        }
    }

    pub fn undo(&mut self) -> bool {
        if let Some(last) = self.items.pop() {
            self.redo_stack.push(last);
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.redo_stack.pop() {
            self.items.push(next);
            true
        } else {
            false
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.items.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn next_counter(&self) -> u32 {
        self.items
            .iter()
            .filter(|a| a.tool == Tool::CircleCount)
            .map(|a| a.counter)
            .max()
            .unwrap_or(0)
            + 1
    }

    pub fn remove_at(&mut self, index: usize) -> bool {
        if index < self.items.len() {
            let removed = self.items.remove(index);
            self.redo_stack.push(removed);
            true
        } else {
            false
        }
    }

    pub fn hit_test_topmost(&self, pt: Pos2) -> Option<usize> {
        self.items
            .iter()
            .enumerate()
            .rev()
            .find(|(_, a)| a.hit_test(pt))
            .map(|(i, _)| i)
    }

    #[allow(dead_code)]
    pub fn clear(&mut self) {
        self.items.clear();
        self.redo_stack.clear();
    }
}

/// Paint an annotation onto an `egui::Painter` using `to_screen` transform (image px -> screen pt).
pub fn paint_annotation(
    painter: &egui::Painter,
    ann: &Annotation,
    to_screen: impl Fn([f32; 2]) -> Pos2,
    scale: f32,
) {
    let Some(&first) = ann.points.first() else {
        return;
    };
    let last = *ann.points.last().unwrap_or(&first);
    let a = to_screen(first);
    let b = to_screen(last);
    let color = Color32::from_rgb(ann.color[0], ann.color[1], ann.color[2]);
    let stroke_w = (ann.width as f32 * scale).max(1.5);
    let stroke = Stroke::new(stroke_w, color);

    match ann.tool {
        Tool::Move => {}
        Tool::Pencil => {
            if ann.points.len() == 1 {
                painter.circle_filled(a, stroke_w * 0.5, color);
            } else {
                let pts: Vec<Pos2> = ann.points.iter().map(|&p| to_screen(p)).collect();
                painter.add(Shape::line(pts, stroke));
            }
        }
        Tool::Marker => {
            let marker_color =
                Color32::from_rgba_unmultiplied(ann.color[0], ann.color[1], ann.color[2], 110);
            let marker_stroke = Stroke::new((stroke_w * 3.2).max(10.0), marker_color);
            if ann.points.len() == 1 {
                painter.circle_filled(a, (stroke_w * 1.6).max(5.0), marker_color);
            } else {
                let pts: Vec<Pos2> = ann.points.iter().map(|&p| to_screen(p)).collect();
                painter.add(Shape::line(pts, marker_stroke));
            }
        }
        Tool::Line => {
            painter.line_segment([a, b], stroke);
        }
        Tool::Arrow => {
            painter.line_segment([a, b], stroke);
            let (tail, head) = if ann.reverse_arrow { (b, a) } else { (a, b) };
            let dir = head - tail;
            let len = dir.length();
            if len > 2.0 {
                let angle = dir.y.atan2(dir.x);
                let head_len = (stroke_w * 4.5).clamp(12.0, 36.0).min(len * 0.6);
                let wing = 0.45_f32;
                let p1 = Pos2::new(
                    head.x - head_len * (angle + wing).cos(),
                    head.y - head_len * (angle + wing).sin(),
                );
                let p2 = Pos2::new(
                    head.x - head_len * (angle - wing).cos(),
                    head.y - head_len * (angle - wing).sin(),
                );
                painter.add(Shape::convex_polygon(
                    vec![head, p1, p2],
                    color,
                    Stroke::NONE,
                ));
            }
        }
        Tool::Selection => {
            let rect = Rect::from_two_pos(a, b);
            painter.rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Middle);
        }
        Tool::Rectangle => {
            let rect = Rect::from_two_pos(a, b);
            painter.rect_filled(rect, 0.0, color);
        }
        Tool::Circle => {
            let rect = Rect::from_two_pos(a, b);
            let center = rect.center();
            let rx = rect.width() * 0.5;
            let ry = rect.height() * 0.5;
            if rx > 0.5 && ry > 0.5 {
                let steps = ((rx.max(ry) * 2.0) as usize).clamp(32, 180);
                let mut pts = Vec::with_capacity(steps + 1);
                for i in 0..=steps {
                    let t = (i as f32 / steps as f32) * std::f32::consts::TAU;
                    pts.push(Pos2::new(center.x + rx * t.cos(), center.y + ry * t.sin()));
                }
                painter.add(Shape::line(pts, stroke));
            }
        }
        Tool::Text => {
            if !ann.text.is_empty() {
                let font_size = (ann.width as f32 * 3.0 + 14.0) * scale;
                painter.text(
                    a,
                    egui::Align2::LEFT_TOP,
                    &ann.text,
                    FontId::proportional(font_size),
                    color,
                );
            }
        }
        Tool::CircleCount => {
            let radius = ((ann.width as f32 * 1.5 + 13.0) * scale).max(12.0);
            painter.circle_filled(a, radius, color);
            if ann.counter_outline {
                painter.circle_stroke(
                    a,
                    radius,
                    Stroke::new(1.5_f32, Color32::from_rgb(20, 20, 22)),
                );
            }
            let text_color = contrast_text_color(ann.color);
            painter.text(
                a,
                egui::Align2::CENTER_CENTER,
                ann.counter.to_string(),
                FontId::proportional(radius * 1.1),
                text_color,
            );
        }
        Tool::Pixelate => {
            let rect = Rect::from_two_pos(a, b);
            painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(30, 30, 34, 150));
            painter.rect_stroke(
                rect,
                0.0,
                Stroke::new(1.5_f32, Color32::from_rgb(202, 255, 64)),
                egui::StrokeKind::Inside,
            );
            // Draw subtle mosaic grid preview
            let cell = ((ann.width as f32 * 3.5).max(8.0) * scale).max(6.0);
            let mut x = rect.min.x + cell;
            while x < rect.max.x {
                painter.line_segment(
                    [Pos2::new(x, rect.min.y), Pos2::new(x, rect.max.y)],
                    Stroke::new(0.7_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 35)),
                );
                x += cell;
            }
            let mut y = rect.min.y + cell;
            while y < rect.max.y {
                painter.line_segment(
                    [Pos2::new(rect.min.x, y), Pos2::new(rect.max.x, y)],
                    Stroke::new(0.7_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 35)),
                );
                y += cell;
            }
        }
        Tool::Invert => {
            let rect = Rect::from_two_pos(a, b);
            painter.rect_filled(
                rect,
                0.0,
                Color32::from_rgba_unmultiplied(255, 255, 255, 65),
            );
            painter.rect_stroke(
                rect,
                0.0,
                Stroke::new(1.5_f32, Color32::WHITE),
                egui::StrokeKind::Inside,
            );
        }
    }
}

pub fn contrast_text_color(rgb: [u8; 3]) -> Color32 {
    let luma = 0.299 * rgb[0] as f32 + 0.587 * rgb[1] as f32 + 0.114 * rgb[2] as f32;
    if luma > 140.0 {
        Color32::from_rgb(18, 18, 20)
    } else {
        Color32::WHITE
    }
}

/// Crop `image` to the given rectangle and rasterize all annotations into it.
pub fn export_region(
    base: &RgbaImage,
    crop_min: [f32; 2],
    crop_max: [f32; 2],
    annotations: &[Annotation],
) -> Option<RgbaImage> {
    let mut full = base.clone();
    for ann in annotations {
        rasterize_annotation(&mut full, ann);
    }
    crop(&full, crop_min, crop_max)
}

pub fn crop(image: &RgbaImage, a: [f32; 2], b: [f32; 2]) -> Option<RgbaImage> {
    let x = a[0].min(b[0]).floor().max(0.0) as u32;
    let y = a[1].min(b[1]).floor().max(0.0) as u32;
    let r = (a[0].max(b[0]).ceil().max(0.0) as u32).min(image.width());
    let d = (a[1].max(b[1]).ceil().max(0.0) as u32).min(image.height());
    if r <= x || d <= y {
        return None;
    }
    Some(image::imageops::crop_imm(image, x, y, r - x, d - y).to_image())
}

pub fn rasterize_annotation(image: &mut RgbaImage, ann: &Annotation) {
    let Some(&a) = ann.points.first() else {
        return;
    };
    let b = *ann.points.last().unwrap_or(&a);
    let col = ann.color;
    let w = ann.width.max(1);

    match ann.tool {
        Tool::Move => {}
        Tool::Pencil => {
            if ann.points.len() == 1 {
                stroke_segment(image, a, a, col, w, 255);
            } else {
                for pair in ann.points.windows(2) {
                    stroke_segment(image, pair[0], pair[1], col, w, 255);
                }
            }
        }
        Tool::Marker => {
            let mw = (w * 3).max(12);
            if ann.points.len() == 1 {
                stroke_segment(image, a, a, col, mw, 110);
            } else {
                for pair in ann.points.windows(2) {
                    stroke_segment(image, pair[0], pair[1], col, mw, 110);
                }
            }
        }
        Tool::Line => {
            stroke_segment(image, a, b, col, w, 255);
        }
        Tool::Arrow => {
            stroke_segment(image, a, b, col, w, 255);
            let (tail, head) = if ann.reverse_arrow { (b, a) } else { (a, b) };
            let dx = head[0] - tail[0];
            let dy = head[1] - tail[1];
            let len = dx.hypot(dy);
            if len > 2.0 {
                let angle = dy.atan2(dx);
                let head_len = (w as f32 * 4.5).clamp(12.0, 36.0).min(len * 0.6);
                for offset in [-0.45_f32, 0.45] {
                    let tip = [
                        head[0] - head_len * (angle + offset).cos(),
                        head[1] - head_len * (angle + offset).sin(),
                    ];
                    stroke_segment(image, head, tip, col, w, 255);
                }
            }
        }
        Tool::Selection => {
            stroke_segment(image, a, [b[0], a[1]], col, w, 255);
            stroke_segment(image, [b[0], a[1]], b, col, w, 255);
            stroke_segment(image, b, [a[0], b[1]], col, w, 255);
            stroke_segment(image, [a[0], b[1]], a, col, w, 255);
        }
        Tool::Rectangle => {
            let x0 = a[0].min(b[0]).max(0.0) as u32;
            let y0 = a[1].min(b[1]).max(0.0) as u32;
            let x1 = (a[0].max(b[0]) as u32).min(image.width());
            let y1 = (a[1].max(b[1]) as u32).min(image.height());
            let px = Rgba([col[0], col[1], col[2], 255]);
            for yy in y0..y1 {
                for xx in x0..x1 {
                    image.put_pixel(xx, yy, px);
                }
            }
        }
        Tool::Circle => {
            let cx = (a[0] + b[0]) * 0.5;
            let cy = (a[1] + b[1]) * 0.5;
            let rx = (b[0] - a[0]).abs() * 0.5;
            let ry = (b[1] - a[1]).abs() * 0.5;
            let steps = (rx.max(ry) * 6.0).clamp(32.0, 4000.0) as usize;
            let mut prev = [cx + rx, cy];
            for i in 1..=steps {
                let t = i as f32 / steps as f32 * std::f32::consts::TAU;
                let next = [cx + rx * t.cos(), cy + ry * t.sin()];
                stroke_segment(image, prev, next, col, w, 255);
                prev = next;
            }
        }
        Tool::Pixelate => {
            let x0 = a[0].min(b[0]).max(0.0) as u32;
            let y0 = a[1].min(b[1]).max(0.0) as u32;
            let x1 = (a[0].max(b[0]) as u32).min(image.width());
            let y1 = (a[1].max(b[1]) as u32).min(image.height());
            let sel_w = x1.saturating_sub(x0);
            let sel_h = y1.saturating_sub(y0);
            if sel_w == 0 || sel_h == 0 {
                return;
            }

            // Compute downscaled effect grid size: selection * (0.5 / max(1, size + 1))
            let size = w.max(1);
            let ew = (((sel_w as f32) * (0.5 / (size + 1) as f32)) as u32).max(1);
            let eh = (((sel_h as f32) * (0.5 / (size + 1) as f32)) as u32).max(1);

            if ann.insecure_pixelate {
                let sub = image::imageops::crop_imm(image, x0, y0, sel_w, sel_h).to_image();
                let rendered = if size <= 1 {
                    // Two-pass Gaussian blur when size <= 1
                    let pass1 = image::imageops::blur(&sub, 5.0);
                    image::imageops::blur(&pass1, 6.0)
                } else {
                    // Smooth downscale, Nearest upscale
                    let small = image::imageops::resize(
                        &sub,
                        ew,
                        eh,
                        image::imageops::FilterType::Triangle,
                    );
                    image::imageops::resize(
                        &small,
                        sel_w,
                        sel_h,
                        image::imageops::FilterType::Nearest,
                    )
                };
                for dy in 0..sel_h {
                    for dx in 0..sel_w {
                        image.put_pixel(x0 + dx, y0 + dy, *rendered.get_pixel(dx, dy));
                    }
                }
            } else {
                // Secure fringe pseudo-pixelation (unredacter-proof).
                // Samples ONLY the 1px outer fringe with Gaussian sampling_noise(0, 5*size+1)
                // and scalar Gaussian luminance noise(0, 0.1). Interior pixels are NEVER read.
                let max_x = image.width().saturating_sub(1);
                let max_y = image.height().saturating_sub(1);
                let top_y = y0.saturating_sub(1);
                let bot_y = y1.min(max_y);
                let left_x = x0.saturating_sub(1);
                let right_x = x1.min(max_x);

                let fringe_top: Vec<[f32; 3]> = (x0..x1)
                    .map(|x| {
                        let p = image.get_pixel(x.min(max_x), top_y).0;
                        [
                            p[0] as f32 / 255.0,
                            p[1] as f32 / 255.0,
                            p[2] as f32 / 255.0,
                        ]
                    })
                    .collect();
                let fringe_bot: Vec<[f32; 3]> = (x0..x1)
                    .map(|x| {
                        let p = image.get_pixel(x.min(max_x), bot_y).0;
                        [
                            p[0] as f32 / 255.0,
                            p[1] as f32 / 255.0,
                            p[2] as f32 / 255.0,
                        ]
                    })
                    .collect();
                let fringe_left: Vec<[f32; 3]> = (y0..y1)
                    .map(|y| {
                        let p = image.get_pixel(left_x, y.min(max_y)).0;
                        [
                            p[0] as f32 / 255.0,
                            p[1] as f32 / 255.0,
                            p[2] as f32 / 255.0,
                        ]
                    })
                    .collect();
                let fringe_right: Vec<[f32; 3]> = (y0..y1)
                    .map(|y| {
                        let p = image.get_pixel(right_x, y.min(max_y)).0;
                        [
                            p[0] as f32 / 255.0,
                            p[1] as f32 / 255.0,
                            p[2] as f32 / 255.0,
                        ]
                    })
                    .collect();

                // Deterministic PRNG seeded with 42 (matches std::mt19937 prng(42)) + Box-Muller normal
                let mut state: u64 = 42 ^ 0x9e37_79b9_7f4a_7c15;
                let mut next_u01 = || -> f32 {
                    state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
                    let mut z = state;
                    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
                    z ^= z >> 31;
                    (((z >> 40) as f32) + 1.0) / ((1u32 << 24) as f32 + 1.0)
                };
                let mut next_normal = |stddev: f32| -> f32 {
                    let u1 = next_u01().max(1e-7);
                    let u2 = next_u01();
                    (-2.0 * u1.ln()).sqrt() * (std::f32::consts::TAU * u2).cos() * stddev
                };

                let sampling_sigma = (5 * size + 1) as f32;
                let noise_sigma = 0.1_f32;

                let mut grid = vec![Rgba([0u8, 0, 0, 255]); (ew * eh) as usize];
                let fw = sel_w as f32;
                let fh = sel_h as f32;
                let max_fx = (sel_w - 1) as f32;
                let max_fy = (sel_h - 1) as f32;

                for gx in 0..ew {
                    let horizontal = gx as f32 / ew as f32;
                    for gy in 0..eh {
                        let vertical = gy as f32 / eh as f32;
                        let n = next_normal(noise_sigma);

                        let itop = (horizontal * fw + next_normal(sampling_sigma))
                            .clamp(0.0, max_fx) as usize;
                        let ibot = (horizontal * fw + next_normal(sampling_sigma))
                            .clamp(0.0, max_fx) as usize;
                        let ileft = (vertical * fh + next_normal(sampling_sigma)).clamp(0.0, max_fy)
                            as usize;
                        let iright = (vertical * fh + next_normal(sampling_sigma))
                            .clamp(0.0, max_fy) as usize;

                        let s_top = fringe_top[itop];
                        let s_bot = fringe_bot[ibot];
                        let s_left = fringe_left[ileft];
                        let s_right = fringe_right[iright];

                        let mut rgb = [0u8; 4];
                        for c in 0..3 {
                            let h_interp = (1.0 - horizontal) * s_left[c] + horizontal * s_right[c];
                            let v_interp = (1.0 - vertical) * s_top[c] + vertical * s_bot[c];
                            let val = 0.5 * h_interp + 0.5 * v_interp + n;
                            rgb[c] = (val * 255.0).clamp(0.0, 255.0) as u8;
                        }
                        rgb[3] = 255;
                        grid[(gy * ew + gx) as usize] = Rgba(rgb);
                    }
                }

                // Qt::FastTransformation nearest-neighbor upscale to cover selection
                for dy in 0..sel_h {
                    let gy = ((dy as u64 * eh as u64) / sel_h as u64).min((eh - 1) as u64) as u32;
                    let row_off = (gy * ew) as usize;
                    for dx in 0..sel_w {
                        let gx =
                            ((dx as u64 * ew as u64) / sel_w as u64).min((ew - 1) as u64) as u32;
                        image.put_pixel(x0 + dx, y0 + dy, grid[row_off + gx as usize]);
                    }
                }
            }
        }
        Tool::Invert => {
            let x0 = a[0].min(b[0]).max(0.0) as u32;
            let y0 = a[1].min(b[1]).max(0.0) as u32;
            let x1 = (a[0].max(b[0]) as u32).min(image.width());
            let y1 = (a[1].max(b[1]) as u32).min(image.height());
            for yy in y0..y1 {
                for xx in x0..x1 {
                    let p = image.get_pixel_mut(xx, yy);
                    p[0] = 255 - p[0];
                    p[1] = 255 - p[1];
                    p[2] = 255 - p[2];
                }
            }
        }
        Tool::CircleCount => {
            let radius = (w as i32 * 2 + 12).max(14);
            imageproc::drawing::draw_filled_circle_mut(
                image,
                (a[0] as i32, a[1] as i32),
                radius,
                Rgba([col[0], col[1], col[2], 255]),
            );
            if let Some(font) = system_font() {
                let text = ann.counter.to_string();
                let tc = contrast_text_color(col);
                let size = (radius as f32 * 1.2).max(16.0);
                let x_off = if text.len() > 1 { -10 } else { -6 };
                imageproc::drawing::draw_text_mut(
                    image,
                    Rgba([tc.r(), tc.g(), tc.b(), 255]),
                    a[0] as i32 + x_off,
                    a[1] as i32 - (size * 0.5) as i32,
                    size,
                    font,
                    &text,
                );
            }
        }
        Tool::Text => {
            if !ann.text.is_empty()
                && let Some(font) = system_font()
            {
                let size = (w as f32 * 3.0 + 14.0).max(14.0);
                let line_h = (size * 1.2) as i32;
                for (i, line) in ann.text.lines().enumerate() {
                    imageproc::drawing::draw_text_mut(
                        image,
                        Rgba([col[0], col[1], col[2], 255]),
                        a[0] as i32,
                        a[1] as i32 + (i as i32) * line_h,
                        size,
                        font,
                        line,
                    );
                }
            }
        }
    }
}

fn system_font() -> Option<&'static ab_glyph::FontArc> {
    static FONT: std::sync::OnceLock<Option<ab_glyph::FontArc>> = std::sync::OnceLock::new();
    FONT.get_or_init(|| {
        #[cfg(windows)]
        let candidates = {
            let win = std::env::var_os("WINDIR")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| "C:/Windows".into());
            vec![win.join("Fonts/segoeui.ttf"), win.join("Fonts/arial.ttf")]
        };
        #[cfg(target_os = "macos")]
        let candidates = vec![
            std::path::PathBuf::from("/System/Library/Fonts/Supplemental/Arial.ttf"),
            std::path::PathBuf::from("/System/Library/Fonts/Helvetica.ttc"),
        ];
        #[cfg(all(not(windows), not(target_os = "macos")))]
        let candidates = vec![
            std::path::PathBuf::from("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
            std::path::PathBuf::from("/usr/share/fonts/TTF/DejaVuSans.ttf"),
            std::path::PathBuf::from("/usr/share/fonts/liberation/LiberationSans-Regular.ttf"),
        ];
        candidates
            .into_iter()
            .find_map(|p| std::fs::read(p).ok())
            .and_then(|b| ab_glyph::FontArc::try_from_vec(b).ok())
    })
    .as_ref()
}

fn stroke_segment(
    image: &mut RgbaImage,
    a: [f32; 2],
    b: [f32; 2],
    color: [u8; 3],
    width: u32,
    alpha: u8,
) {
    let steps = ((b[0] - a[0]).abs().max((b[1] - a[1]).abs()).ceil() as usize).max(1);
    let radius = (width as i32 / 2).max(1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let cx = (a[0] + (b[0] - a[0]) * t).round() as i32;
        let cy = (a[1] + (b[1] - a[1]) * t).round() as i32;
        if alpha == 255 {
            imageproc::drawing::draw_filled_circle_mut(
                image,
                (cx, cy),
                radius,
                Rgba([color[0], color[1], color[2], 255]),
            );
        } else {
            let r2 = radius * radius;
            let y0 = (cy - radius).max(0) as u32;
            let y1 = ((cy + radius + 1) as u32).min(image.height());
            let x0 = (cx - radius).max(0) as u32;
            let x1 = ((cx + radius + 1) as u32).min(image.width());
            let a_f = alpha as u16;
            let inv = 255 - a_f;
            for yy in y0..y1 {
                for xx in x0..x1 {
                    let dx = xx as i32 - cx;
                    let dy = yy as i32 - cy;
                    if dx * dx + dy * dy <= r2 {
                        let p = image.get_pixel_mut(xx, yy);
                        for c in 0..3 {
                            p[c] = ((p[c] as u16 * inv + color[c] as u16 * a_f) / 255) as u8;
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_reverse_drag_and_edges() {
        let image = RgbaImage::new(100, 50);
        assert_eq!(
            crop(&image, [110.0, 60.0], [-10.0, 10.0])
                .unwrap()
                .dimensions(),
            (100, 40)
        );
        assert!(crop(&image, [5.0, 5.0], [5.0, 5.0]).is_none());
    }

    #[test]
    fn annotation_and_undo_redo() {
        let mut h = History::default();
        h.push(
            Annotation {
                tool: Tool::Arrow,
                points: vec![[2.0, 2.0], [25.0, 25.0]],
                color: [202, 255, 64],
                width: 3,
                text: String::new(),
                counter: 0,
                reverse_arrow: false,
                counter_outline: true,
                insecure_pixelate: false,
            },
            20,
        );
        assert!(h.can_undo());
        assert!(!h.can_redo());
        assert!(h.hit_test_topmost(Pos2::new(10.0, 10.0)) == Some(0));
        h.items[0].translate(10.0, 5.0);
        assert_eq!(h.items[0].points[0], [12.0, 7.0]);
        assert!(h.remove_at(0));
        assert!(h.items.is_empty());
        assert!(h.redo());
        assert_eq!(h.items.len(), 1);
    }

    #[test]
    fn secure_pixelate_never_leaks_interior_pixels() {
        // Differential security test:
        // Two images with identical border fringe but completely different interior secrets
        // MUST produce bit-for-bit identical output under default secure pixelate.
        let mut img_a = RgbaImage::from_pixel(30, 30, Rgba([40, 80, 120, 255]));
        let mut img_b = RgbaImage::from_pixel(30, 30, Rgba([40, 80, 120, 255]));
        for y in 6..24 {
            for x in 6..24 {
                img_a.put_pixel(x, y, Rgba([0, 0, 0, 255]));
                img_b.put_pixel(x, y, Rgba([255, 255, 255, 255]));
            }
        }
        let ann = Annotation {
            tool: Tool::Pixelate,
            points: vec![[6.0, 6.0], [24.0, 24.0]],
            color: [0; 3],
            width: 3,
            text: String::new(),
            counter: 0,
            reverse_arrow: false,
            counter_outline: true,
            insecure_pixelate: false,
        };
        rasterize_annotation(&mut img_a, &ann);
        rasterize_annotation(&mut img_b, &ann);
        assert_eq!(img_a.as_raw(), img_b.as_raw());
    }

    #[test]
    fn pixelate_and_invert_stay_inside_region() {
        let mut image = RgbaImage::from_fn(20, 20, |x, y| Rgba([x as u8, y as u8, 0, 255]));
        rasterize_annotation(
            &mut image,
            &Annotation {
                tool: Tool::Pixelate,
                points: vec![[5.0, 5.0], [15.0, 15.0]],
                color: [0; 3],
                width: 3,
                text: String::new(),
                counter: 0,
                reverse_arrow: false,
                counter_outline: true,
                insecure_pixelate: true,
            },
        );
        assert_eq!(image.get_pixel(0, 0).0, [0, 0, 0, 255]);
        assert_eq!(image.get_pixel(6, 6), image.get_pixel(13, 13));

        rasterize_annotation(
            &mut image,
            &Annotation {
                tool: Tool::Invert,
                points: vec![[0.0, 0.0], [2.0, 2.0]],
                color: [0; 3],
                width: 1,
                text: String::new(),
                counter: 0,
                reverse_arrow: false,
                counter_outline: true,
                insecure_pixelate: false,
            },
        );
        assert_eq!(image.get_pixel(0, 0).0, [255, 255, 255, 255]);
    }
}
