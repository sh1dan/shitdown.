use crate::{
    editor::{self, Annotation, History, Tool},
    icons::Icon,
    settings::{GeometryLocation, Settings},
};
use eframe::egui::{self, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use image::RgbaImage;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq)]
enum DragMode {
    None,
    CreatingSelection,
    MovingSelection,
    MovingAnnotation(usize),
    Resizing(Handle),
    Drawing,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Handle {
    TopLeft,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
}

pub enum CaptureCommand {
    Copy(RgbaImage),
    Save(RgbaImage),
    Upload(RgbaImage),
    Accept(RgbaImage),
    Pin(RgbaImage),
    OpenWith(RgbaImage),
    Cancel,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum WheelDrag {
    None,
    HueRing,
    SvTriangle,
}

pub struct CaptureSession {
    pub base: RgbaImage,
    pub texture: egui::TextureHandle,
    /// Selection rect in image pixel coordinates.
    pub selection: Option<Rect>,
    pub active_tool: Option<Tool>,
    pub history: History,
    selected_ann: Option<usize>,
    drag_mode: DragMode,
    drag_origin: Pos2,
    drag_start_sel: Rect,
    current_ann: Option<Annotation>,
    /// Inline text editing state: (image_pos, buffer)
    text_input: Option<(Pos2, String)>,
    /// Right-click floating color picker position (screen coords)
    color_picker_pos: Option<Pos2>,
    /// Screen eyedropper mode (`G` key)
    eyedropper_active: bool,
    /// Left side panel open state (`Space` key)
    pub side_panel_open: bool,
    /// Display alignment grid in capture view
    display_grid: bool,
    grid_size: u32,
    /// Side-panel color wheel HSV state + hex editor buffer
    hsv: [f32; 3],
    last_rgb: [u8; 3],
    hex_buf: String,
    wheel_drag: WheelDrag,
    /// Timestamp of last mouse-wheel thickness change for HUD toast
    thickness_toast_at: Option<Instant>,
    /// Tracks selection changes for `settings.geometry_timeout_ms`
    last_selection_rect: Option<Rect>,
    selection_changed_at: Instant,
    /// Inline confirmation prompt when `settings.ask_before_quit_capture` is enabled
    confirm_quit: bool,
    /// CLI `--accept-on-select` mode: accept immediately on selection release
    pub accept_on_select: bool,
    /// Tracks whether `self.texture` needs recompositing for live Pixelate/Invert preview
    texture_dirty: bool,
    /// Lazily allocated composited buffer + previous live draft rect for fast `set_partial` GPU uploads
    work_buf: Option<RgbaImage>,
    last_live_rect: Option<[u32; 4]>,
    full_refresh_needed: bool,
}

impl CaptureSession {
    pub fn new(ctx: &egui::Context, base: RgbaImage) -> Self {
        let color_image = egui::ColorImage::from_rgba_unmultiplied(
            [base.width() as usize, base.height() as usize],
            base.as_raw(),
        );
        // Use NEAREST sampling for razor-sharp 1:1 physical pixel rendering (no bilinear blur!)
        let texture = ctx.load_texture(
            "shitdown_capture",
            color_image,
            egui::TextureOptions::NEAREST,
        );
        Self {
            base,
            texture,
            selection: None,
            active_tool: None,
            history: History::default(),
            selected_ann: None,
            drag_mode: DragMode::None,
            drag_origin: Pos2::ZERO,
            drag_start_sel: Rect::NOTHING,
            current_ann: None,
            text_input: None,
            color_picker_pos: None,
            eyedropper_active: false,
            side_panel_open: false,
            display_grid: false,
            grid_size: 10,
            hsv: [0.0, 1.0, 1.0],
            last_rgb: [255, 0, 0],
            hex_buf: "#ff0000".into(),
            wheel_drag: WheelDrag::None,
            thickness_toast_at: None,
            last_selection_rect: None,
            selection_changed_at: Instant::now(),
            confirm_quit: false,
            accept_on_select: false,
            texture_dirty: false,
            work_buf: None,
            last_live_rect: None,
            full_refresh_needed: false,
        }
    }

    /// Re-composite Pixelate/Invert annotations into `self.texture`.
    /// During live dragging, uses `set_partial` to upload ONLY the dirty rectangle instead of the
    /// entire multi-monitor/4K desktop texture (up to 250x less GPU bandwidth & zero full-frame clones).
    fn refresh_live_pixel_effects(&mut self) {
        let img_w = self.base.width();
        let img_h = self.base.height();
        let work_buf = self.work_buf.get_or_insert_with(|| self.base.clone());

        let draft_rect = self.current_ann.as_ref().and_then(|ann| {
            if !matches!(ann.tool, Tool::Pixelate | Tool::Invert) {
                return None;
            }
            let a = *ann.points.first()?;
            let b = *ann.points.last()?;
            let x0 = (a[0].min(b[0]).max(0.0) as u32).min(img_w);
            let y0 = (a[1].min(b[1]).max(0.0) as u32).min(img_h);
            let x1 = (a[0].max(b[0]).ceil().max(0.0) as u32).min(img_w);
            let y1 = (a[1].max(b[1]).ceil().max(0.0) as u32).min(img_h);
            Some([x0, y0, x1, y1])
        });

        if !self.full_refresh_needed
            && let Some(cur) = draft_rect
        {
            // Fast path: union previous draft rect and current draft rect, restore ONLY that region
            // from `base`, re-apply committed pixel effects + current draft, and upload via `set_partial`.
            let [ux0, uy0, ux1, uy1] = match self.last_live_rect {
                Some([px0, py0, px1, py1]) => [
                    px0.min(cur[0]),
                    py0.min(cur[1]),
                    px1.max(cur[2]),
                    py1.max(cur[3]),
                ],
                None => cur,
            };
            self.last_live_rect = Some(cur);

            if ux1 > ux0 && uy1 > uy0 {
                let row_bytes = ((ux1 - ux0) as usize) * 4;
                let stride = (img_w as usize) * 4;
                let base_raw = self.base.as_raw();
                let work_raw = work_buf.as_mut();
                for y in uy0..uy1 {
                    let off = (y as usize) * stride + (ux0 as usize) * 4;
                    work_raw[off..off + row_bytes].copy_from_slice(&base_raw[off..off + row_bytes]);
                }

                for ann in &self.history.items {
                    if matches!(ann.tool, Tool::Pixelate | Tool::Invert) {
                        editor::rasterize_annotation(work_buf, ann);
                    }
                }
                if let Some(ann) = &self.current_ann {
                    editor::rasterize_annotation(work_buf, ann);
                }

                let pw = (ux1 - ux0) as usize;
                let ph = (uy1 - uy0) as usize;
                let mut sub_rgba = Vec::with_capacity(pw * ph * 4);
                let work_raw = work_buf.as_raw();
                for y in uy0..uy1 {
                    let off = (y as usize) * stride + (ux0 as usize) * 4;
                    sub_rgba.extend_from_slice(&work_raw[off..off + row_bytes]);
                }
                let partial = egui::ColorImage::from_rgba_unmultiplied([pw, ph], &sub_rgba);
                self.texture.set_partial(
                    [ux0 as usize, uy0 as usize],
                    partial,
                    egui::TextureOptions::NEAREST,
                );
            }
            self.texture_dirty = false;
            return;
        }

        // Full refresh path (on undo/redo/delete/move/reorder/commit)
        work_buf.as_mut().copy_from_slice(self.base.as_raw());
        for ann in &self.history.items {
            if matches!(ann.tool, Tool::Pixelate | Tool::Invert) {
                editor::rasterize_annotation(work_buf, ann);
            }
        }
        if let Some(ann) = &self.current_ann
            && matches!(ann.tool, Tool::Pixelate | Tool::Invert)
        {
            editor::rasterize_annotation(work_buf, ann);
        }
        let color_image = egui::ColorImage::from_rgba_unmultiplied(
            [img_w as usize, img_h as usize],
            work_buf.as_raw(),
        );
        self.texture.set(color_image, egui::TextureOptions::NEAREST);
        self.last_live_rect = draft_rect;
        self.full_refresh_needed = false;
        self.texture_dirty = false;
    }

    fn try_cancel(&mut self, settings: &Settings) -> Option<CaptureCommand> {
        if settings.ask_before_quit_capture
            && (!self.history.items.is_empty() || self.selection.is_some())
        {
            self.confirm_quit = true;
            None
        } else {
            Some(CaptureCommand::Cancel)
        }
    }

    fn export_current(&self) -> Option<RgbaImage> {
        let sel = self.selection.unwrap_or_else(|| {
            Rect::from_min_max(
                Pos2::ZERO,
                Pos2::new(self.base.width() as f32, self.base.height() as f32),
            )
        });
        editor::export_region(
            &self.base,
            [sel.min.x, sel.min.y],
            [sel.max.x, sel.max.y],
            &self.history.items,
        )
    }

    pub fn ui(&mut self, ctx: &egui::Context, settings: &mut Settings) -> Option<CaptureCommand> {
        let mut command = None;
        let screen = ctx.content_rect();
        let img_w = self.base.width() as f32;
        let img_h = self.base.height() as f32;

        // Exact 1:1 physical pixel mapping from top-left (no subpixel 0.5px centering shift!)
        let ppp = ctx.pixels_per_point().max(1.0);
        let scale = 1.0 / ppp;
        let drawn_size = Vec2::new(img_w * scale, img_h * scale);
        let img_origin = screen.min;
        let img_rect = Rect::from_min_size(img_origin, drawn_size);

        let to_screen = |p: [f32; 2]| -> Pos2 {
            Pos2::new(img_origin.x + p[0] * scale, img_origin.y + p[1] * scale)
        };
        let to_image = |p: Pos2| -> Pos2 {
            Pos2::new(
                ((p.x - img_origin.x) / scale).clamp(0.0, img_w),
                ((p.y - img_origin.y) / scale).clamp(0.0, img_h),
            )
        };

        // Track selection changes for `settings.geometry_timeout_ms`
        if self.selection != self.last_selection_rect {
            self.last_selection_rect = self.selection;
            self.selection_changed_at = Instant::now();
        }

        // 1. Keyboard shortcuts (when not typing in text input or confirming quit)
        if self.text_input.is_none()
            && !self.confirm_quit
            && let Some(cmd) = self.handle_shortcuts(ctx, settings)
        {
            return Some(cmd);
        }

        // 2. Mouse wheel thickness adjustment (anywhere on screen)
        let scroll_y = ctx.input(|i| i.raw_scroll_delta.y);
        if scroll_y.abs() > 1.0 && !self.side_panel_open {
            let delta = if scroll_y > 0.0 { 1_i32 } else { -1_i32 };
            settings.thickness = (settings.thickness as i32 + delta).clamp(1, 60) as u32;
            self.thickness_toast_at = Some(Instant::now());
        }

        if self.texture_dirty {
            self.refresh_live_pixel_effects();
        }

        // 3. Fullscreen central panel with transparent clear color (prevents black flash)
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT))
            .show(ctx, |ui| {
                let response = ui.allocate_rect(screen, Sense::click_and_drag());
                let painter = ui.painter_at(screen);

                // Background screenshot
                painter.image(
                    self.texture.id(),
                    img_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );

                // Dimmed backdrop outside selection
                let dim = Color32::from_rgba_unmultiplied(0, 0, 0, settings.opacity);
                let sel_screen = self.selection.map(|s| {
                    Rect::from_two_pos(to_screen([s.min.x, s.min.y]), to_screen([s.max.x, s.max.y]))
                });

                if let Some(sr) = sel_screen {
                    // 4 dimmed rectangles around selection
                    painter.rect_filled(
                        Rect::from_min_max(screen.min, Pos2::new(screen.max.x, sr.min.y)),
                        0.0,
                        dim,
                    );
                    painter.rect_filled(
                        Rect::from_min_max(Pos2::new(screen.min.x, sr.max.y), screen.max),
                        0.0,
                        dim,
                    );
                    painter.rect_filled(
                        Rect::from_min_max(
                            Pos2::new(screen.min.x, sr.min.y),
                            Pos2::new(sr.min.x, sr.max.y),
                        ),
                        0.0,
                        dim,
                    );
                    painter.rect_filled(
                        Rect::from_min_max(
                            Pos2::new(sr.max.x, sr.min.y),
                            Pos2::new(screen.max.x, sr.max.y),
                        ),
                        0.0,
                        dim,
                    );
                } else {
                    painter.rect_filled(screen, 0.0, dim);
                }

                // Optional alignment grid overlay (Side Panel -> Display grid)
                if self.display_grid {
                    let step_px = (self.grid_size.max(2) as f32) * scale;
                    if step_px >= 2.0 {
                        let bounds = sel_screen.unwrap_or(screen);
                        let grid_col = Color32::from_rgba_unmultiplied(180, 180, 185, 70);
                        let mut x = bounds.min.x + step_px;
                        while x < bounds.max.x {
                            painter.line_segment(
                                [Pos2::new(x, bounds.min.y), Pos2::new(x, bounds.max.y)],
                                Stroke::new(1.0_f32, grid_col),
                            );
                            x += step_px;
                        }
                        let mut y = bounds.min.y + step_px;
                        while y < bounds.max.y {
                            painter.line_segment(
                                [Pos2::new(bounds.min.x, y), Pos2::new(bounds.max.x, y)],
                                Stroke::new(1.0_f32, grid_col),
                            );
                            y += step_px;
                        }
                    }
                }

                // Draw committed annotations + selection highlight + live in-progress annotation
                let accent = Color32::from_rgb(
                    settings.ui_color[0],
                    settings.ui_color[1],
                    settings.ui_color[2],
                );
                for (idx, ann) in self.history.items.iter().enumerate() {
                    // Committed Pixelate/Invert are already live-rendered into self.texture!
                    if !matches!(ann.tool, Tool::Pixelate | Tool::Invert) {
                        editor::paint_annotation(&painter, ann, to_screen, scale);
                    }
                    if self.selected_ann == Some(idx)
                        && let Some(bb) = ann.bounding_box()
                    {
                        let sbb = Rect::from_two_pos(
                            to_screen([bb.min.x, bb.min.y]),
                            to_screen([bb.max.x, bb.max.y]),
                        );
                        painter.rect_stroke(
                            sbb,
                            2.0,
                            Stroke::new(1.5_f32, accent),
                            egui::StrokeKind::Outside,
                        );
                    }
                }
                if let Some(ann) = &self.current_ann
                    && !matches!(ann.tool, Tool::Pixelate | Tool::Invert)
                {
                    editor::paint_annotation(&painter, ann, to_screen, scale);
                }

                // Selection border, 8 handles, and WxH size indicator
                if let Some(sr) = sel_screen {
                    painter.rect_stroke(
                        sr,
                        0.0,
                        Stroke::new(2.0_f32, accent),
                        egui::StrokeKind::Outside,
                    );
                    for (_, hpos) in selection_handles(sr) {
                        painter.circle_filled(hpos, 5.5, accent);
                        painter.circle_stroke(
                            hpos,
                            5.5,
                            Stroke::new(1.5_f32, Color32::from_rgb(16, 16, 18)),
                        );
                    }

                    // Size indicator badge (respects settings.geometry_location & geometry_timeout_ms)
                    let show_geom = if settings.geometry_timeout_ms == 0 {
                        true
                    } else {
                        let elapsed = self.selection_changed_at.elapsed().as_millis();
                        let limit = settings.geometry_timeout_ms as u128;
                        if elapsed < limit {
                            ctx.request_repaint_after(Duration::from_millis(
                                (limit - elapsed).min(500) as u64,
                            ));
                            true
                        } else {
                            false
                        }
                    };
                    if show_geom
                        && settings.geometry_location != GeometryLocation::Off
                        && let Some(sel_img) = self.selection
                    {
                        let label = format!(
                            "{} × {}",
                            sel_img.width().round() as u32,
                            sel_img.height().round() as u32
                        );
                        let galley = painter.layout_no_wrap(
                            label,
                            FontId::proportional(12.5),
                            Color32::WHITE,
                        );
                        let sz = galley.size() + Vec2::new(12.0, 6.0);
                        let badge_pos = match settings.geometry_location {
                            GeometryLocation::TopLeft => {
                                Pos2::new(sr.min.x, (sr.min.y - sz.y - 6.0).max(screen.min.y + 6.0))
                            }
                            GeometryLocation::TopRight => Pos2::new(
                                (sr.max.x - sz.x).max(screen.min.x + 6.0),
                                (sr.min.y - sz.y - 6.0).max(screen.min.y + 6.0),
                            ),
                            GeometryLocation::BottomLeft => {
                                Pos2::new(sr.min.x, (sr.max.y + 6.0).min(screen.max.y - sz.y - 6.0))
                            }
                            GeometryLocation::BottomRight => Pos2::new(
                                (sr.max.x - sz.x).max(screen.min.x + 6.0),
                                (sr.max.y + 6.0).min(screen.max.y - sz.y - 6.0),
                            ),
                            GeometryLocation::Center => sr.center() - sz * 0.5,
                            GeometryLocation::Off => Pos2::ZERO,
                        };
                        let badge_rect = Rect::from_min_size(badge_pos, sz);
                        painter.rect_filled(
                            badge_rect,
                            4.0,
                            Color32::from_rgba_unmultiplied(18, 18, 20, 215),
                        );
                        painter.rect_stroke(
                            badge_rect,
                            4.0,
                            Stroke::new(1.0_f32, accent.linear_multiply(0.7)),
                            egui::StrokeKind::Inside,
                        );
                        painter.galley(
                            badge_rect.min + Vec2::new(6.0, 3.0),
                            galley,
                            Color32::WHITE,
                        );
                    }
                } else if settings.show_help {
                    // Centered help box
                    paint_help_box(&painter, screen, accent);
                }

                let pointer_over_overlay_ui = ctx.is_pointer_over_area() && !response.hovered();
                let had_text_input = self.text_input.is_some();
                // Real screen Eyedropper mode (`G` key — grabs exact pixel RGB from screenshot)
                if self.eyedropper_active {
                    if let Some(cursor) = ctx.pointer_hover_pos() {
                        let ip = to_image(cursor);
                        let px = self.base.get_pixel(
                            (ip.x as u32).min(self.base.width().saturating_sub(1)),
                            (ip.y as u32).min(self.base.height().saturating_sub(1)),
                        );
                        let rgb = [px[0], px[1], px[2]];
                        let hex = crate::settings::rgb_to_hex(rgb);
                        let badge = Rect::from_min_size(
                            cursor + Vec2::new(16.0, 16.0),
                            Vec2::new(108.0, 28.0),
                        );
                        painter.rect_filled(
                            badge,
                            6.0,
                            Color32::from_rgba_unmultiplied(18, 18, 22, 235),
                        );
                        painter.rect_stroke(
                            badge,
                            6.0,
                            Stroke::new(1.5_f32, accent),
                            egui::StrokeKind::Inside,
                        );
                        painter.circle_filled(
                            Pos2::new(badge.min.x + 14.0, badge.center().y),
                            7.0,
                            Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
                        );
                        painter.text(
                            Pos2::new(badge.min.x + 28.0, badge.center().y),
                            egui::Align2::LEFT_CENTER,
                            hex,
                            FontId::monospace(12.5),
                            Color32::WHITE,
                        );
                        if response.clicked_by(egui::PointerButton::Primary) {
                            settings.draw_color = rgb;
                            self.eyedropper_active = false;
                        }
                    }
                } else if !pointer_over_overlay_ui
                    && !self.confirm_quit
                    && let Some(cmd) =
                        self.handle_canvas_pointer(ctx, &response, sel_screen, to_image, settings)
                {
                    command = Some(cmd);
                }

                // Right-click opens floating radial color wheel
                if response.secondary_clicked()
                    && let Some(pos) = ctx.pointer_interact_pos()
                {
                    self.color_picker_pos = if self.color_picker_pos.is_some() {
                        None
                    } else {
                        Some(pos)
                    };
                }

                // Double-click inside selection copies to clipboard
                if settings.copy_on_double_click
                    && response.double_clicked_by(egui::PointerButton::Primary)
                    && let (Some(sr), Some(pos)) = (sel_screen, ctx.pointer_interact_pos())
                    && sr.contains(pos)
                    && self.active_tool.is_none()
                    && let Some(img) = self.export_current()
                {
                    command = Some(CaptureCommand::Copy(img));
                }

                // Live 3x Magnifier loupe near cursor (respects settings.show_magnifier / square_magnifier)
                if settings.show_magnifier
                    && let Some(cursor) = ctx.pointer_hover_pos()
                {
                    let ip = to_image(cursor);
                    let loupe_size = 110.0_f32;
                    let offset = Vec2::new(22.0, 22.0);
                    let mut lpos = cursor + offset;
                    if lpos.x + loupe_size > screen.max.x {
                        lpos.x = cursor.x - loupe_size - 16.0;
                    }
                    if lpos.y + loupe_size > screen.max.y {
                        lpos.y = cursor.y - loupe_size - 16.0;
                    }
                    let lrect = Rect::from_min_size(lpos, Vec2::splat(loupe_size));
                    let half_src = 18.0_f32;
                    let uv = Rect::from_min_max(
                        Pos2::new(
                            ((ip.x - half_src) / img_w).clamp(0.0, 1.0),
                            ((ip.y - half_src) / img_h).clamp(0.0, 1.0),
                        ),
                        Pos2::new(
                            ((ip.x + half_src) / img_w).clamp(0.0, 1.0),
                            ((ip.y + half_src) / img_h).clamp(0.0, 1.0),
                        ),
                    );
                    if settings.square_magnifier {
                        painter.image(self.texture.id(), lrect, uv, Color32::WHITE);
                        painter.rect_stroke(
                            lrect,
                            4.0,
                            Stroke::new(2.0_f32, accent),
                            egui::StrokeKind::Outside,
                        );
                    } else {
                        // True circular textured triangle-fan mesh (no square corners sticking out)
                        let segs = 36_u32;
                        let r = loupe_size * 0.5;
                        let c = lrect.center();
                        let uv_c = uv.center();
                        let uv_rx = uv.width() * 0.5;
                        let uv_ry = uv.height() * 0.5;
                        let mut mesh = egui::Mesh::with_texture(self.texture.id());
                        mesh.vertices.push(egui::epaint::Vertex {
                            pos: c,
                            uv: uv_c,
                            color: Color32::WHITE,
                        });
                        for s in 0..=segs {
                            let a = (s as f32 / segs as f32) * std::f32::consts::TAU;
                            let (ca, sa) = (a.cos(), a.sin());
                            mesh.vertices.push(egui::epaint::Vertex {
                                pos: Pos2::new(c.x + r * ca, c.y + r * sa),
                                uv: Pos2::new(uv_c.x + uv_rx * ca, uv_c.y + uv_ry * sa),
                                color: Color32::WHITE,
                            });
                            if s > 0 {
                                mesh.add_triangle(0, s, s + 1);
                            }
                        }
                        painter.add(egui::Shape::mesh(mesh));
                        painter.circle_stroke(c, r, Stroke::new(2.0_f32, accent));
                    }
                    painter.line_segment(
                        [
                            Pos2::new(lrect.center().x, lrect.min.y),
                            Pos2::new(lrect.center().x, lrect.max.y),
                        ],
                        Stroke::new(1.0_f32, accent),
                    );
                    painter.line_segment(
                        [
                            Pos2::new(lrect.min.x, lrect.center().y),
                            Pos2::new(lrect.max.x, lrect.center().y),
                        ],
                        Stroke::new(1.0_f32, accent),
                    );
                }

                // Inline Text input overlay (transparent, frameless, draw-colored)
                if let Some((img_pos, mut buf)) = self.text_input.take() {
                    let spos = to_screen([img_pos.x, img_pos.y]);
                    let draw_col = Color32::from_rgb(
                        settings.draw_color[0],
                        settings.draw_color[1],
                        settings.draw_color[2],
                    );
                    let font_size = (settings.thickness as f32 * 3.0 + 14.0) * scale;
                    let mut keep = true;
                    let mut commit = false;
                    egui::Area::new(egui::Id::new("inline_text_editor"))
                        .fixed_pos(spos)
                        .order(egui::Order::Foreground)
                        .show(ctx, |ui| {
                            let visuals = ui.visuals_mut();
                            visuals.extreme_bg_color = Color32::TRANSPARENT;
                            visuals.widgets.inactive.bg_fill = Color32::TRANSPARENT;
                            visuals.widgets.hovered.bg_fill = Color32::TRANSPARENT;
                            visuals.widgets.active.bg_fill = Color32::TRANSPARENT;
                            visuals.widgets.inactive.bg_stroke = Stroke::NONE;
                            visuals.widgets.hovered.bg_stroke = Stroke::NONE;
                            visuals.widgets.active.bg_stroke = Stroke::NONE;
                            visuals.selection.stroke = Stroke::NONE;
                            visuals.text_cursor.stroke = Stroke::new(1.5_f32, draw_col);

                            let max_line_chars =
                                buf.lines().map(|l| l.chars().count()).max().unwrap_or(0);
                            let desired_w = ((max_line_chars as f32 + 2.0) * font_size * 0.65)
                                .max(font_size * 6.0);

                            let te = ui.add(
                                egui::TextEdit::multiline(&mut buf)
                                    .frame(false)
                                    .background_color(Color32::TRANSPARENT)
                                    .text_color(draw_col)
                                    .font(FontId::proportional(font_size))
                                    .desired_rows(1)
                                    .desired_width(desired_w),
                            );
                            te.request_focus();

                            let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
                            let ctrl_enter = ui.input(|i| {
                                (i.modifiers.ctrl || i.modifiers.command)
                                    && i.key_pressed(egui::Key::Enter)
                            });
                            if esc || ctrl_enter || (had_text_input && te.clicked_elsewhere()) {
                                commit = true;
                                keep = false;
                            }
                        });
                    if commit && !buf.trim().is_empty() {
                        self.history.push(
                            Annotation {
                                tool: Tool::Text,
                                points: vec![[img_pos.x, img_pos.y]],
                                color: settings.draw_color,
                                width: settings.thickness,
                                text: buf,
                                counter: 0,
                                reverse_arrow: settings.reverse_arrow,
                                counter_outline: settings.counter_outline,
                                insecure_pixelate: settings.insecure_pixelate,
                            },
                            settings.undo_limit,
                        );
                    } else if keep {
                        self.text_input = Some((img_pos, buf));
                    }
                }

                // 4. Perimeter Toolbar (around selection box)
                if let Some(sr) = sel_screen
                    && self.drag_mode != DragMode::CreatingSelection
                    && let Some(cmd) = self.paint_perimeter_toolbar(ctx, screen, sr, settings)
                {
                    command = Some(cmd);
                }

                // 5. Left-edge Side Panel toggle tab
                if settings.show_side_panel_button && !self.side_panel_open {
                    let tab_rect = Rect::from_min_size(
                        Pos2::new(screen.min.x, screen.center().y - 46.0),
                        Vec2::new(24.0, 92.0),
                    );
                    egui::Area::new(egui::Id::new("side_panel_tab"))
                        .fixed_pos(tab_rect.min)
                        .order(egui::Order::Foreground)
                        .show(ctx, |ui| {
                            let (rect, resp) =
                                ui.allocate_exact_size(tab_rect.size(), Sense::click());
                            let bg = if resp.hovered() {
                                accent.linear_multiply(1.1)
                            } else {
                                accent
                            };
                            let fg = editor::contrast_text_color(settings.ui_color);
                            ui.painter().rect_filled(
                                rect,
                                egui::CornerRadius {
                                    nw: 0,
                                    sw: 0,
                                    ne: 6,
                                    se: 6,
                                },
                                bg,
                            );
                            ui.painter().text(
                                rect.center(),
                                egui::Align2::CENTER_CENTER,
                                "⚙",
                                FontId::proportional(15.0),
                                fg,
                            );
                            if resp.on_hover_text("Tool Settings (Space)").clicked() {
                                self.side_panel_open = true;
                            }
                        });
                }

                // 6. Floating thickness toast on mouse wheel
                if let Some(t) = self.thickness_toast_at
                    && t.elapsed() < Duration::from_millis(1200)
                {
                    let center = Pos2::new(screen.center().x, screen.min.y + 42.0);
                    let badge = Rect::from_center_size(center, Vec2::new(130.0, 32.0));
                    painter.rect_filled(
                        badge,
                        16.0,
                        Color32::from_rgba_unmultiplied(18, 18, 20, 220),
                    );
                    painter.rect_stroke(
                        badge,
                        16.0,
                        Stroke::new(1.0_f32, accent),
                        egui::StrokeKind::Inside,
                    );
                    painter.text(
                        center,
                        egui::Align2::CENTER_CENTER,
                        format!("Size: {} px", settings.thickness),
                        FontId::proportional(13.0),
                        Color32::WHITE,
                    );
                    ctx.request_repaint();
                }
            });

        // 7. Right-click floating RADIAL color wheel (respects user_colors + use_large_palette)
        if let Some(center) = self.color_picker_pos {
            let mut close = false;
            let accent = Color32::from_rgb(
                settings.ui_color[0],
                settings.ui_color[1],
                settings.ui_color[2],
            );
            let mut palette = settings.user_colors.clone();
            if settings.use_large_palette {
                for extra in [
                    [255, 45, 85],
                    [100, 210, 255],
                    [191, 90, 242],
                    [255, 214, 10],
                    [48, 209, 88],
                    [142, 142, 147],
                ] {
                    if !palette.contains(&extra) {
                        palette.push(extra);
                    }
                }
            }
            let count = palette.len().max(1);
            let ring_radius = if settings.use_large_palette {
                64.0_f32
            } else {
                48.0_f32
            };
            let dot_radius = 11.0_f32;
            let wheel_box = Rect::from_center_size(
                center,
                Vec2::splat((ring_radius + dot_radius + 10.0) * 2.0),
            );

            egui::Area::new(egui::Id::new("shitdown_radial_color_picker"))
                .fixed_pos(wheel_box.min)
                .order(egui::Order::Tooltip)
                .show(ctx, |ui| {
                    let (area_rect, _) = ui.allocate_exact_size(wheel_box.size(), Sense::hover());
                    let c = area_rect.center();

                    for (idx, rgb) in palette.iter().enumerate() {
                        let angle = (idx as f32 / count as f32) * std::f32::consts::TAU
                            - std::f32::consts::FRAC_PI_2;
                        let pos = Pos2::new(
                            c.x + ring_radius * angle.cos(),
                            c.y + ring_radius * angle.sin(),
                        );
                        let dot_rect =
                            Rect::from_center_size(pos, Vec2::splat(dot_radius * 2.0 + 6.0));
                        let resp = ui.interact(
                            dot_rect,
                            ui.id().with(("radial_col", idx)),
                            Sense::click(),
                        );
                        let selected = settings.draw_color == *rgb;

                        if selected || resp.hovered() {
                            ui.painter().circle_filled(
                                pos,
                                dot_radius + 3.5,
                                Color32::from_rgba_unmultiplied(
                                    accent.r(),
                                    accent.g(),
                                    accent.b(),
                                    175,
                                ),
                            );
                        }
                        let col = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                        ui.painter().circle_filled(pos, dot_radius, col);
                        ui.painter().circle_stroke(
                            pos,
                            dot_radius,
                            Stroke::new(1.0_f32, Color32::BLACK),
                        );

                        if resp.clicked() {
                            settings.draw_color = *rgb;
                            close = true;
                        }
                    }
                });
            if ctx.input(|i| i.pointer.primary_clicked())
                && let Some(p) = ctx.pointer_interact_pos()
                && !wheel_box.contains(p)
            {
                close = true;
            }
            if close {
                self.color_picker_pos = None;
            }
        }

        // 7b. Inline quit confirmation modal (when `settings.ask_before_quit_capture` is enabled)
        if self.confirm_quit {
            let accent = Color32::from_rgb(
                settings.ui_color[0],
                settings.ui_color[1],
                settings.ui_color[2],
            );
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.confirm_quit = false;
            } else if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                self.confirm_quit = false;
                return Some(CaptureCommand::Cancel);
            }
            let modal_sz = Vec2::new(280.0, 96.0);
            let modal_pos = screen.center() - modal_sz * 0.5;
            egui::Area::new(egui::Id::new("shitdown_confirm_quit"))
                .fixed_pos(modal_pos)
                .order(egui::Order::Tooltip)
                .show(ctx, |ui| {
                    egui::Frame::NONE
                        .fill(Color32::from_rgba_unmultiplied(24, 24, 28, 245))
                        .stroke(Stroke::new(1.5_f32, accent))
                        .corner_radius(8.0)
                        .inner_margin(14.0)
                        .show(ui, |ui| {
                            ui.set_min_size(modal_sz - Vec2::splat(28.0));
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    egui::RichText::new("Discard current capture?")
                                        .strong()
                                        .color(Color32::WHITE),
                                );
                                ui.add_space(10.0);
                                ui.horizontal(|ui| {
                                    if ui
                                        .add_sized([116.0, 26.0], egui::Button::new("Quit (Enter)"))
                                        .clicked()
                                    {
                                        self.confirm_quit = false;
                                        command = Some(CaptureCommand::Cancel);
                                    }
                                    if ui
                                        .add_sized(
                                            [116.0, 26.0],
                                            egui::Button::new("Continue (Esc)"),
                                        )
                                        .clicked()
                                    {
                                        self.confirm_quit = false;
                                    }
                                });
                            });
                        });
                });
        }

        // 8. Left Side Panel (`Space` key)
        if self.side_panel_open {
            if self.last_rgb != settings.draw_color {
                self.hsv = rgb_to_hsv(settings.draw_color);
                self.last_rgb = settings.draw_color;
                self.hex_buf = crate::settings::rgb_to_hex(settings.draw_color);
            }
            egui::SidePanel::left("shitdown_side_panel")
                .resizable(false)
                .exact_width(232.0)
                .frame(
                    egui::Frame::NONE
                        .fill(Color32::from_rgba_unmultiplied(36, 36, 38, 250))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(56, 56, 60)))
                        .inner_margin(10.0),
                )
                .show(ctx, |ui| {
                    let panel_w = ui.available_width();

                    // 1. Active tool size + spinbox + full-width slider
                    ui.horizontal(|ui| {
                        ui.label("Active tool size:");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add_sized(
                                [48.0, 22.0],
                                egui::DragValue::new(&mut settings.thickness).range(1..=60),
                            );
                        });
                    });
                    ui.add_space(2.0);
                    ui.spacing_mut().slider_width = panel_w;
                    ui.add(egui::Slider::new(&mut settings.thickness, 1..=60).show_value(false));

                    ui.add_space(6.0);

                    // 2. Active Color bar
                    ui.horizontal(|ui| {
                        ui.label("Active Color:");
                        let bar_w = ui.available_width().max(40.0);
                        let (bar_rect, _) =
                            ui.allocate_exact_size(Vec2::new(bar_w, 18.0), Sense::hover());
                        let col = Color32::from_rgb(
                            settings.draw_color[0],
                            settings.draw_color[1],
                            settings.draw_color[2],
                        );
                        ui.painter().rect_filled(bar_rect, 2.0, col);
                        ui.painter().rect_stroke(
                            bar_rect,
                            2.0,
                            Stroke::new(1.0_f32, Color32::from_rgb(75, 75, 80)),
                            egui::StrokeKind::Inside,
                        );
                    });

                    ui.add_space(4.0);

                    // 3. Full-width Grab Color button
                    if ui
                        .add_sized([panel_w, 26.0], egui::Button::new("💉 Grab Color"))
                        .clicked()
                    {
                        self.eyedropper_active = true;
                        self.side_panel_open = false;
                    }

                    ui.add_space(8.0);

                    // 4. Circular Hue Ring + SV Triangle Color Wheel (1:1 QtColorWidgets::ColorWheel)
                    let wheel_size = 148.0_f32;
                    ui.horizontal(|ui| {
                        let pad = ((panel_w - wheel_size) * 0.5).max(0.0);
                        ui.add_space(pad);
                        if draw_color_wheel(ui, wheel_size, &mut self.hsv, &mut self.wheel_drag) {
                            let rgb = hsv_to_rgb(self.hsv[0], self.hsv[1], self.hsv[2]);
                            settings.draw_color = rgb;
                            self.last_rgb = rgb;
                            self.hex_buf = crate::settings::rgb_to_hex(rgb);
                        }
                    });

                    ui.add_space(6.0);

                    // 5. Full-width centered hex input (#ff0017)
                    let hex_resp = ui.add_sized(
                        [panel_w, 24.0],
                        egui::TextEdit::singleline(&mut self.hex_buf)
                            .horizontal_align(egui::Align::Center),
                    );
                    if hex_resp.changed()
                        && let Some(rgb) = crate::settings::hex_to_rgb(&self.hex_buf)
                    {
                        settings.draw_color = rgb;
                        self.last_rgb = rgb;
                        self.hsv = rgb_to_hsv(rgb);
                    }

                    ui.add_space(8.0);

                    // 6. Display grid checkbox + grid size spinbox
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.display_grid, "Display grid");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add_sized(
                                [48.0, 22.0],
                                egui::DragValue::new(&mut self.grid_size).range(2..=200),
                            );
                        });
                    });

                    ui.add_space(8.0);

                    // 7. Layer manager toolbar (Delete, Move Up, Move Down)
                    let has_sel = self
                        .selected_ann
                        .is_some_and(|i| i < self.history.items.len());
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if ui
                            .add_enabled(
                                has_sel,
                                egui::Button::new("🗑").min_size(Vec2::new(28.0, 24.0)),
                            )
                            .on_hover_text("Delete selected")
                            .clicked()
                            && let Some(idx) = self.selected_ann.take()
                            && self.history.remove_at(idx)
                        {
                            self.full_refresh_needed = true;
                            self.texture_dirty = true;
                        }
                        let can_up = self.selected_ann.is_some_and(|i| i > 0);
                        if ui
                            .add_enabled(
                                can_up,
                                egui::Button::new("↑").min_size(Vec2::new(28.0, 24.0)),
                            )
                            .on_hover_text("Move up")
                            .clicked()
                            && let Some(idx) = self.selected_ann
                        {
                            self.history.items.swap(idx, idx - 1);
                            self.selected_ann = Some(idx - 1);
                            self.full_refresh_needed = true;
                            self.texture_dirty = true;
                        }
                        let can_down = self
                            .selected_ann
                            .is_some_and(|i| i + 1 < self.history.items.len());
                        if ui
                            .add_enabled(
                                can_down,
                                egui::Button::new("↓").min_size(Vec2::new(28.0, 24.0)),
                            )
                            .on_hover_text("Move down")
                            .clicked()
                            && let Some(idx) = self.selected_ann
                        {
                            self.history.items.swap(idx, idx + 1);
                            self.selected_ann = Some(idx + 1);
                            self.full_refresh_needed = true;
                            self.texture_dirty = true;
                        }
                    });

                    ui.add_space(4.0);

                    // 8. Scrollable annotation layer list filling remaining height above Close button
                    let list_h = (ui.available_height() - 36.0).max(80.0);
                    egui::Frame::NONE
                        .fill(Color32::from_rgb(28, 28, 30))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(56, 56, 60)))
                        .inner_margin(6.0)
                        .show(ui, |ui| {
                            ui.set_min_size(Vec2::new(panel_w - 14.0, list_h));
                            egui::ScrollArea::vertical()
                                .id_salt("side_panel_layer_list")
                                .max_height(list_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    if self.history.items.is_empty() {
                                        ui.label(
                                            egui::RichText::new("<Empty>")
                                                .color(Color32::from_rgb(150, 150, 156)),
                                        );
                                    } else {
                                        for (idx, ann) in self.history.items.iter().enumerate() {
                                            let name = match ann.tool {
                                                Tool::Text => {
                                                    let snippet: String =
                                                        ann.text.chars().take(16).collect();
                                                    format!("Text ({snippet})")
                                                }
                                                Tool::CircleCount => {
                                                    format!("Circle Counter ({})", ann.counter)
                                                }
                                                other => other.name().to_string(),
                                            };
                                            let selected = self.selected_ann == Some(idx);
                                            if ui.selectable_label(selected, name).clicked() {
                                                self.selected_ann = Some(idx);
                                            }
                                        }
                                    }
                                });
                        });

                    ui.add_space(6.0);

                    // 9. Full-width Close button pinned at bottom
                    if ui
                        .add_sized([panel_w, 26.0], egui::Button::new("Close"))
                        .clicked()
                    {
                        self.side_panel_open = false;
                    }
                });
        }

        command
    }

    fn handle_shortcuts(
        &mut self,
        ctx: &egui::Context,
        settings: &mut Settings,
    ) -> Option<CaptureCommand> {
        let mut cmd = None;
        ctx.input(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.command;
            let shift = i.modifiers.shift;

            if i.key_pressed(egui::Key::Escape) || (ctrl && i.key_pressed(egui::Key::Q)) {
                if self.eyedropper_active {
                    self.eyedropper_active = false;
                } else if self.color_picker_pos.is_some() {
                    self.color_picker_pos = None;
                } else if self.side_panel_open {
                    self.side_panel_open = false;
                } else {
                    cmd = self.try_cancel(settings);
                }
                return;
            }
            // Note: on Windows, egui-winit intercepts Ctrl+C as egui::Event::Copy!
            let copy_event = i.events.iter().any(|e| matches!(e, egui::Event::Copy));
            if copy_event || (ctrl && i.key_pressed(egui::Key::C)) {
                if let Some(img) = self.export_current() {
                    cmd = Some(CaptureCommand::Copy(img));
                }
                return;
            }
            if i.key_pressed(egui::Key::Space) {
                self.side_panel_open = !self.side_panel_open;
                return;
            }
            if i.key_pressed(egui::Key::Enter) {
                if self.selection.is_none() {
                    self.selection = Some(Rect::from_min_max(
                        Pos2::ZERO,
                        Pos2::new(self.base.width() as f32, self.base.height() as f32),
                    ));
                } else if let Some(img) = self.export_current() {
                    cmd = Some(CaptureCommand::Accept(img));
                }
                return;
            }

            // Arrow keys: 1px move, Shift+Arrow 1px resize, Ctrl+Shift+Arrow symmetric 2px resize
            if let Some(sel) = &mut self.selection {
                let mut dx = 0.0_f32;
                let mut dy = 0.0_f32;
                if i.key_pressed(egui::Key::ArrowLeft) {
                    dx = -1.0;
                } else if i.key_pressed(egui::Key::ArrowRight) {
                    dx = 1.0;
                } else if i.key_pressed(egui::Key::ArrowUp) {
                    dy = -1.0;
                } else if i.key_pressed(egui::Key::ArrowDown) {
                    dy = 1.0;
                }

                if dx != 0.0 || dy != 0.0 {
                    let max_w = self.base.width() as f32;
                    let max_h = self.base.height() as f32;
                    if ctrl && shift {
                        let max_min_x = (sel.max.x - 2.0).max(0.0);
                        let min_max_x = (sel.min.x + 2.0).min(max_w);
                        let max_min_y = (sel.max.y - 2.0).max(0.0);
                        let min_max_y = (sel.min.y + 2.0).min(max_h);
                        sel.min.x = (sel.min.x - dx).clamp(0.0, max_min_x);
                        sel.max.x = (sel.max.x + dx).clamp(min_max_x, max_w);
                        sel.min.y = (sel.min.y - dy).clamp(0.0, max_min_y);
                        sel.max.y = (sel.max.y + dy).clamp(min_max_y, max_h);
                    } else if shift {
                        let min_max_x = (sel.min.x + 2.0).min(max_w);
                        let min_max_y = (sel.min.y + 2.0).min(max_h);
                        sel.max.x = (sel.max.x + dx).clamp(min_max_x, max_w);
                        sel.max.y = (sel.max.y + dy).clamp(min_max_y, max_h);
                    } else {
                        let w = sel.width();
                        let h = sel.height();
                        let nx = (sel.min.x + dx).clamp(0.0, (max_w - w).max(0.0));
                        let ny = (sel.min.y + dy).clamp(0.0, (max_h - h).max(0.0));
                        *sel = Rect::from_min_size(Pos2::new(nx, ny), Vec2::new(w, h));
                    }
                    return;
                }
            }

            if ctrl {
                if i.key_pressed(egui::Key::Z) {
                    if shift {
                        if self.history.redo() {
                            self.full_refresh_needed = true;
                            self.texture_dirty = true;
                        }
                    } else if self.history.undo() {
                        self.full_refresh_needed = true;
                        self.texture_dirty = true;
                    }
                    if self
                        .selected_ann
                        .is_some_and(|idx| idx >= self.history.items.len())
                    {
                        self.selected_ann = None;
                    }
                } else if i.key_pressed(egui::Key::Y) {
                    if self.history.redo() {
                        self.full_refresh_needed = true;
                        self.texture_dirty = true;
                    }
                } else if i.key_pressed(egui::Key::A) {
                    self.selection = Some(Rect::from_min_max(
                        Pos2::ZERO,
                        Pos2::new(self.base.width() as f32, self.base.height() as f32),
                    ));
                } else if i.key_pressed(egui::Key::Backspace) {
                    self.selection = None;
                } else if i.key_pressed(egui::Key::M) {
                    self.active_tool = Some(Tool::Move);
                } else if i.key_pressed(egui::Key::C) {
                    if let Some(img) = self.export_current() {
                        cmd = Some(CaptureCommand::Copy(img));
                    }
                } else if i.key_pressed(egui::Key::S) {
                    if let Some(img) = self.export_current() {
                        cmd = Some(CaptureCommand::Save(img));
                    }
                } else if i.key_pressed(egui::Key::U) {
                    if let Some(img) = self.export_current() {
                        cmd = Some(CaptureCommand::Upload(img));
                    }
                } else if i.key_pressed(egui::Key::O) {
                    if let Some(img) = self.export_current() {
                        cmd = Some(CaptureCommand::OpenWith(img));
                    }
                } else if i.key_pressed(egui::Key::P)
                    && let Some(img) = self.export_current()
                {
                    cmd = Some(CaptureCommand::Pin(img));
                }
                return;
            }

            // Single-key tool shortcuts
            if i.key_pressed(egui::Key::P) {
                self.active_tool = Some(Tool::Pencil);
            } else if i.key_pressed(egui::Key::D) {
                self.active_tool = Some(Tool::Line);
            } else if i.key_pressed(egui::Key::A) {
                self.active_tool = Some(Tool::Arrow);
            } else if i.key_pressed(egui::Key::S) {
                self.active_tool = Some(Tool::Selection);
            } else if i.key_pressed(egui::Key::R) {
                self.active_tool = Some(Tool::Rectangle);
            } else if i.key_pressed(egui::Key::C) {
                self.active_tool = Some(Tool::Circle);
            } else if i.key_pressed(egui::Key::M) {
                self.active_tool = Some(Tool::Marker);
            } else if i.key_pressed(egui::Key::T) {
                self.active_tool = Some(Tool::Text);
            } else if i.key_pressed(egui::Key::N) {
                self.active_tool = Some(Tool::CircleCount);
            } else if i.key_pressed(egui::Key::B) {
                self.active_tool = Some(Tool::Pixelate);
            } else if i.key_pressed(egui::Key::I) {
                self.active_tool = Some(Tool::Invert);
            } else if i.key_pressed(egui::Key::V) {
                self.active_tool = Some(Tool::Move);
            } else if i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace) {
                if let Some(idx) = self.selected_ann.take() {
                    if self.history.remove_at(idx) {
                        self.full_refresh_needed = true;
                        self.texture_dirty = true;
                    }
                } else if self.history.undo() {
                    self.full_refresh_needed = true;
                    self.texture_dirty = true;
                }
                if self
                    .selected_ann
                    .is_some_and(|idx| idx >= self.history.items.len())
                {
                    self.selected_ann = None;
                }
            } else if i.key_pressed(egui::Key::G) {
                self.eyedropper_active = !self.eyedropper_active;
            } else if i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals) {
                settings.thickness = (settings.thickness + 1).min(60);
                self.thickness_toast_at = Some(Instant::now());
            } else if i.key_pressed(egui::Key::Minus) {
                settings.thickness = settings.thickness.saturating_sub(1).max(1);
                self.thickness_toast_at = Some(Instant::now());
            }
        });
        cmd
    }

    fn handle_canvas_pointer(
        &mut self,
        ctx: &egui::Context,
        response: &egui::Response,
        sel_screen: Option<Rect>,
        to_image: impl Fn(Pos2) -> Pos2,
        settings: &Settings,
    ) -> Option<CaptureCommand> {
        // Native OS cursor feedback for handles, tools, and moving selection/annotations
        if let Some(hover) = ctx.pointer_hover_pos() {
            let cursor = if self.eyedropper_active {
                egui::CursorIcon::Crosshair
            } else if let Some(sr) = sel_screen
                && let Some((handle, _)) = selection_handles(sr)
                    .into_iter()
                    .find(|(_, hp)| hp.distance(hover) <= 10.0)
            {
                match handle {
                    Handle::TopLeft | Handle::BottomRight => egui::CursorIcon::ResizeNwSe,
                    Handle::TopRight | Handle::BottomLeft => egui::CursorIcon::ResizeNeSw,
                    Handle::Left | Handle::Right => egui::CursorIcon::ResizeHorizontal,
                    Handle::Top | Handle::Bottom => egui::CursorIcon::ResizeVertical,
                }
            } else if matches!(
                self.drag_mode,
                DragMode::MovingSelection | DragMode::MovingAnnotation(_)
            ) {
                egui::CursorIcon::Grabbing
            } else {
                match self.active_tool {
                    Some(Tool::Text) => egui::CursorIcon::Text,
                    Some(Tool::Move) | None => {
                        let ip = to_image(hover);
                        if self.history.hit_test_topmost(ip).is_some() {
                            egui::CursorIcon::PointingHand
                        } else if sel_screen.is_some_and(|sr| sr.contains(hover)) {
                            egui::CursorIcon::Grab
                        } else {
                            egui::CursorIcon::Crosshair
                        }
                    }
                    Some(_) => egui::CursorIcon::Crosshair,
                }
            };
            ctx.set_cursor_icon(cursor);
        }

        let pos = ctx.pointer_interact_pos()?;

        if response.drag_started_by(egui::PointerButton::Primary) {
            self.color_picker_pos = None;
            let img_pos = to_image(pos);

            // 1. Check resize handles first
            if let Some(sr) = sel_screen
                && let Some((handle, _)) = selection_handles(sr)
                    .into_iter()
                    .find(|(_, hp)| hp.distance(pos) <= 10.0)
            {
                self.drag_mode = DragMode::Resizing(handle);
                self.drag_origin = img_pos;
                self.drag_start_sel = self.selection.unwrap();
                return None;
            }

            // 2. If no selection yet, start creating selection
            if self.selection.is_none() {
                self.drag_mode = DragMode::CreatingSelection;
                self.drag_origin = img_pos;
                self.selection = Some(Rect::from_two_pos(img_pos, img_pos));
                return None;
            }

            // 3. If a drawing tool is active (and not Move), start drawing
            match self.active_tool {
                Some(Tool::Move) | None => {
                    // Check if user clicked an existing drawn annotation to select/move it
                    if let Some(idx) = self.history.hit_test_topmost(img_pos) {
                        self.selected_ann = Some(idx);
                        self.drag_mode = DragMode::MovingAnnotation(idx);
                        self.drag_origin = img_pos;
                        return None;
                    }
                    self.selected_ann = None;
                    if let Some(sr) = sel_screen {
                        if sr.contains(pos) {
                            self.drag_mode = DragMode::MovingSelection;
                            self.drag_origin = img_pos;
                            self.drag_start_sel = self.selection.unwrap();
                        } else {
                            // Dragging outside starts a fresh selection
                            self.drag_mode = DragMode::CreatingSelection;
                            self.drag_origin = img_pos;
                            self.selection = Some(Rect::from_two_pos(img_pos, img_pos));
                        }
                    }
                }
                // Text and CircleCount are click-placed (handled in clicked_by below)
                // so slight mouse jitter during a click never double-places them.
                Some(Tool::Text | Tool::CircleCount) => {}
                Some(tool) => {
                    self.drag_mode = DragMode::Drawing;
                    self.current_ann = Some(Annotation {
                        tool,
                        points: vec![[img_pos.x, img_pos.y]],
                        color: settings.draw_color,
                        width: settings.thickness,
                        text: String::new(),
                        counter: 0,
                        reverse_arrow: settings.reverse_arrow,
                        counter_outline: settings.counter_outline,
                        insecure_pixelate: settings.insecure_pixelate,
                    });
                }
            }
        }

        // Single click for Text / CircleCount / selecting existing annotation
        if response.clicked_by(egui::PointerButton::Primary) && self.selection.is_some() {
            let img_pos = to_image(pos);
            match self.active_tool {
                Some(Tool::Move) | None => {
                    self.selected_ann = self.history.hit_test_topmost(img_pos);
                }
                Some(Tool::Text) => {
                    // Commit previous inline text before opening a new one
                    if let Some((prev_pos, prev_buf)) = self.text_input.take()
                        && !prev_buf.trim().is_empty()
                    {
                        self.history.push(
                            Annotation {
                                tool: Tool::Text,
                                points: vec![[prev_pos.x, prev_pos.y]],
                                color: settings.draw_color,
                                width: settings.thickness,
                                text: prev_buf,
                                counter: 0,
                                reverse_arrow: settings.reverse_arrow,
                                counter_outline: settings.counter_outline,
                                insecure_pixelate: settings.insecure_pixelate,
                            },
                            settings.undo_limit,
                        );
                    } else {
                        self.text_input = Some((img_pos, String::new()));
                    }
                }
                Some(Tool::CircleCount) => {
                    let next = self.history.next_counter();
                    self.history.push(
                        Annotation {
                            tool: Tool::CircleCount,
                            points: vec![[img_pos.x, img_pos.y]],
                            color: settings.draw_color,
                            width: settings.thickness,
                            text: String::new(),
                            counter: next,
                            reverse_arrow: settings.reverse_arrow,
                            counter_outline: settings.counter_outline,
                            insecure_pixelate: settings.insecure_pixelate,
                        },
                        settings.undo_limit,
                    );
                }
                _ => {}
            }
        }

        if response.dragged_by(egui::PointerButton::Primary) {
            let img_pos = to_image(pos);
            let (ctrl, shift) =
                ctx.input(|i| (i.modifiers.ctrl || i.modifiers.command, i.modifiers.shift));
            match self.drag_mode {
                DragMode::CreatingSelection => {
                    self.selection = Some(Rect::from_two_pos(self.drag_origin, img_pos));
                }
                DragMode::MovingSelection => {
                    let delta = img_pos - self.drag_origin;
                    let w = self.drag_start_sel.width();
                    let h = self.drag_start_sel.height();
                    let max_x = (self.base.width() as f32 - w).max(0.0);
                    let max_y = (self.base.height() as f32 - h).max(0.0);
                    let nx = (self.drag_start_sel.min.x + delta.x).clamp(0.0, max_x);
                    let ny = (self.drag_start_sel.min.y + delta.y).clamp(0.0, max_y);
                    self.selection = Some(Rect::from_min_size(Pos2::new(nx, ny), Vec2::new(w, h)));
                }
                DragMode::MovingAnnotation(idx) => {
                    let delta = img_pos - self.drag_origin;
                    self.drag_origin = img_pos;
                    if let Some(ann) = self.history.items.get_mut(idx) {
                        ann.translate(delta.x, delta.y);
                        if matches!(ann.tool, Tool::Pixelate | Tool::Invert) {
                            self.full_refresh_needed = true;
                            self.texture_dirty = true;
                        }
                    }
                }
                DragMode::Resizing(handle) => {
                    let mut r = self.drag_start_sel;
                    let d = img_pos - self.drag_origin;
                    match handle {
                        Handle::TopLeft => {
                            r.min.x = img_pos.x;
                            r.min.y = img_pos.y;
                            if shift {
                                r.max.x -= d.x;
                                r.max.y -= d.y;
                            }
                        }
                        Handle::Top => {
                            r.min.y = img_pos.y;
                            if shift {
                                r.max.y -= d.y;
                            }
                        }
                        Handle::TopRight => {
                            r.max.x = img_pos.x;
                            r.min.y = img_pos.y;
                            if shift {
                                r.min.x -= d.x;
                                r.max.y -= d.y;
                            }
                        }
                        Handle::Right => {
                            r.max.x = img_pos.x;
                            if shift {
                                r.min.x -= d.x;
                            }
                        }
                        Handle::BottomRight => {
                            r.max.x = img_pos.x;
                            r.max.y = img_pos.y;
                            if shift {
                                r.min.x -= d.x;
                                r.min.y -= d.y;
                            }
                        }
                        Handle::Bottom => {
                            r.max.y = img_pos.y;
                            if shift {
                                r.min.y -= d.y;
                            }
                        }
                        Handle::BottomLeft => {
                            r.min.x = img_pos.x;
                            r.max.y = img_pos.y;
                            if shift {
                                r.max.x -= d.x;
                                r.min.y -= d.y;
                            }
                        }
                        Handle::Left => {
                            r.min.x = img_pos.x;
                            if shift {
                                r.max.x -= d.x;
                            }
                        }
                    }
                    let max_w = self.base.width() as f32;
                    let max_h = self.base.height() as f32;
                    let clamped_min =
                        Pos2::new(r.min.x.clamp(0.0, max_w), r.min.y.clamp(0.0, max_h));
                    let clamped_max =
                        Pos2::new(r.max.x.clamp(0.0, max_w), r.max.y.clamp(0.0, max_h));
                    self.selection = Some(Rect::from_two_pos(clamped_min, clamped_max));
                }
                DragMode::Drawing => {
                    if let Some(ann) = &mut self.current_ann {
                        match ann.tool {
                            Tool::Pencil | Tool::Marker => {
                                ann.points.push([img_pos.x, img_pos.y]);
                            }
                            _ => {
                                let mut target = [img_pos.x, img_pos.y];
                                if ctrl && let Some(&start) = ann.points.first() {
                                    let dx = target[0] - start[0];
                                    let dy = target[1] - start[1];
                                    match ann.tool {
                                        Tool::Line | Tool::Arrow => {
                                            // Snap to nearest 45° increment (Ctrl+draw)
                                            let len = dx.hypot(dy);
                                            let angle = (dy.atan2(dx)
                                                / std::f32::consts::FRAC_PI_4)
                                                .round()
                                                * std::f32::consts::FRAC_PI_4;
                                            target = [
                                                start[0] + len * angle.cos(),
                                                start[1] + len * angle.sin(),
                                            ];
                                        }
                                        Tool::Selection | Tool::Rectangle | Tool::Circle => {
                                            // Keep 1:1 square/circle aspect ratio (Ctrl+draw)
                                            let side = dx.abs().max(dy.abs());
                                            target = [
                                                start[0] + side * dx.signum(),
                                                start[1] + side * dy.signum(),
                                            ];
                                        }
                                        _ => {}
                                    }
                                }
                                let mut changed = false;
                                if ann.points.len() == 1 {
                                    ann.points.push(target);
                                    changed = true;
                                } else if let Some(last) = ann.points.last_mut()
                                    && *last != target
                                {
                                    *last = target;
                                    changed = true;
                                }
                                if changed && matches!(ann.tool, Tool::Pixelate | Tool::Invert) {
                                    self.texture_dirty = true;
                                    ctx.request_repaint();
                                }
                            }
                        }
                    }
                }
                DragMode::None => {}
            }
        }

        let mut out_cmd = None;
        if response.drag_stopped() {
            if self.drag_mode == DragMode::Drawing {
                if let Some(ann) = self.current_ann.take() {
                    let keep = match ann.tool {
                        Tool::Pencil | Tool::Marker => !ann.points.is_empty(),
                        _ => {
                            if let (Some(a), Some(b)) = (ann.points.first(), ann.points.last()) {
                                ann.points.len() >= 2 && (b[0] - a[0]).hypot(b[1] - a[1]) >= 2.0
                            } else {
                                false
                            }
                        }
                    };
                    if matches!(ann.tool, Tool::Pixelate | Tool::Invert) {
                        self.full_refresh_needed = true;
                        self.texture_dirty = true;
                    }
                    if keep {
                        self.history.push(ann, settings.undo_limit);
                    }
                }
            } else if self.drag_mode == DragMode::CreatingSelection
                && let Some(s) = self.selection
            {
                if s.width() < 4.0 || s.height() < 4.0 {
                    self.selection = None;
                } else if self.accept_on_select
                    && let Some(img) = self.export_current()
                {
                    out_cmd = Some(CaptureCommand::Accept(img));
                }
            }
            self.drag_mode = DragMode::None;
        }
        out_cmd
    }

    /// Perimeter circular toolbar wrapping Bottom -> Right -> Top -> Left.
    fn paint_perimeter_toolbar(
        &mut self,
        ctx: &egui::Context,
        screen: Rect,
        sel: Rect,
        settings: &mut Settings,
    ) -> Option<CaptureCommand> {
        #[derive(Clone, Copy)]
        enum Btn {
            Tool(Tool),
            Undo,
            Redo,
            Copy,
            Save,
            Upload,
            OpenWith,
            Exit,
            Pin,
            SizeIncrease,
            SizeDecrease,
            Accept,
        }

        // Perimeter button order (all 23 buttons) filtered by settings.enabled_buttons
        let all_buttons: [(&str, Btn); 23] = [
            ("pencil", Btn::Tool(Tool::Pencil)),
            ("line", Btn::Tool(Tool::Line)),
            ("arrow", Btn::Tool(Tool::Arrow)),
            ("selection", Btn::Tool(Tool::Selection)),
            ("rectangle", Btn::Tool(Tool::Rectangle)),
            ("circle", Btn::Tool(Tool::Circle)),
            ("marker", Btn::Tool(Tool::Marker)),
            ("text", Btn::Tool(Tool::Text)),
            ("pixelate", Btn::Tool(Tool::Pixelate)),
            ("invert", Btn::Tool(Tool::Invert)),
            ("circlecount", Btn::Tool(Tool::CircleCount)),
            ("move", Btn::Tool(Tool::Move)),
            ("undo", Btn::Undo),
            ("redo", Btn::Redo),
            ("copy", Btn::Copy),
            ("save", Btn::Save),
            ("upload", Btn::Upload),
            ("openwith", Btn::OpenWith),
            ("exit", Btn::Exit),
            ("pin", Btn::Pin),
            ("sizeincrease", Btn::SizeIncrease),
            ("sizedecrease", Btn::SizeDecrease),
            ("accept", Btn::Accept),
        ];
        let buttons: Vec<Btn> = all_buttons
            .into_iter()
            .filter(|(id, _)| settings.is_button_enabled(id))
            .map(|(_, b)| b)
            .collect();

        let btn_size = 34.0_f32;
        let gap = 6.0_f32;
        let step = btn_size + gap;
        let margin = 10.0_f32;

        let positions =
            layout_perimeter_buttons(buttons.len(), sel, screen, btn_size, step, margin);
        let accent = Color32::from_rgb(
            settings.ui_color[0],
            settings.ui_color[1],
            settings.ui_color[2],
        );

        let mut command = None;

        let mod_key = if cfg!(target_os = "macos") {
            "Cmd"
        } else {
            "Ctrl"
        };

        for (idx, (btn, center)) in buttons.into_iter().zip(positions).enumerate() {
            let (icon, tooltip, active, enabled) = match btn {
                Btn::Tool(t) => (
                    t.icon(),
                    format!("{} ({})", t.name(), t.shortcut().replace("Ctrl", mod_key)),
                    self.active_tool == Some(t),
                    true,
                ),
                Btn::Undo => (
                    Icon::Undo,
                    format!("Undo ({mod_key}+Z)"),
                    false,
                    self.history.can_undo(),
                ),
                Btn::Redo => (
                    Icon::Redo,
                    format!("Redo ({mod_key}+Shift+Z)"),
                    false,
                    self.history.can_redo(),
                ),
                Btn::Copy => (
                    Icon::Copy,
                    format!("Copy to Clipboard ({mod_key}+C)"),
                    false,
                    true,
                ),
                Btn::Save => (Icon::Save, format!("Save ({mod_key}+S)"), false, true),
                Btn::Upload => (
                    Icon::Upload,
                    format!("Upload to shitdown.cc ({mod_key}+U)"),
                    false,
                    true,
                ),
                Btn::OpenWith => (
                    Icon::Apps,
                    format!("Choose an app to open the capture ({mod_key}+O)"),
                    false,
                    true,
                ),
                Btn::Pin => (
                    Icon::Pin,
                    format!("Pin to Screen ({mod_key}+P)"),
                    false,
                    true,
                ),
                Btn::Exit => (Icon::Exit, "Exit Capture (Esc)".into(), false, true),
                Btn::SizeIncrease => (
                    Icon::SizeIncrease,
                    "Increase tool size (+)".into(),
                    false,
                    true,
                ),
                Btn::SizeDecrease => (
                    Icon::SizeDecrease,
                    "Decrease tool size (-)".into(),
                    false,
                    true,
                ),
                Btn::Accept => (Icon::Accept, "Accept capture (Enter)".into(), false, true),
            };

            let rect = Rect::from_center_size(center, Vec2::splat(btn_size));
            egui::Area::new(egui::Id::new(("shitdown_btn", idx)))
                .fixed_pos(rect.min)
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(btn_size), Sense::click());
                    let bg = if !enabled {
                        accent.linear_multiply(0.35)
                    } else if active {
                        Color32::WHITE
                    } else if resp.hovered() {
                        accent.linear_multiply(1.15)
                    } else {
                        accent
                    };

                    // Subtle drop shadow + crisp circular toolbar button
                    ui.painter().circle_filled(
                        r.center() + Vec2::new(0.0, 2.0),
                        btn_size * 0.5,
                        Color32::from_rgba_unmultiplied(0, 0, 0, 95),
                    );
                    ui.painter().circle_filled(r.center(), btn_size * 0.5, bg);
                    if active {
                        ui.painter().circle_stroke(
                            r.center(),
                            btn_size * 0.5,
                            Stroke::new(2.0_f32, accent),
                        );
                    }

                    // Render Material SVG icon centered to exact pixel center
                    let icon_size = Vec2::splat(18.0);
                    let icon_rect = Rect::from_center_size(r.center(), icon_size);
                    let img_src = if active {
                        icon.source()
                    } else {
                        icon.for_bg(settings.ui_color)
                    };
                    egui::Image::new(img_src)
                        .fit_to_exact_size(icon_size)
                        .paint_at(ui, icon_rect);

                    let resp = resp.on_hover_text(tooltip);
                    if enabled && resp.clicked() {
                        match btn {
                            Btn::Tool(t) => {
                                self.active_tool = if self.active_tool == Some(t) {
                                    None
                                } else {
                                    Some(t)
                                };
                            }
                            Btn::Undo => {
                                if self.history.undo() {
                                    self.full_refresh_needed = true;
                                    self.texture_dirty = true;
                                    if self
                                        .selected_ann
                                        .is_some_and(|idx| idx >= self.history.items.len())
                                    {
                                        self.selected_ann = None;
                                    }
                                }
                            }
                            Btn::Redo => {
                                if self.history.redo() {
                                    self.full_refresh_needed = true;
                                    self.texture_dirty = true;
                                }
                            }
                            Btn::Copy => {
                                if let Some(img) = self.export_current() {
                                    command = Some(CaptureCommand::Copy(img));
                                }
                            }
                            Btn::Save => {
                                if let Some(img) = self.export_current() {
                                    command = Some(CaptureCommand::Save(img));
                                }
                            }
                            Btn::Upload => {
                                if let Some(img) = self.export_current() {
                                    command = Some(CaptureCommand::Upload(img));
                                }
                            }
                            Btn::OpenWith => {
                                if let Some(img) = self.export_current() {
                                    command = Some(CaptureCommand::OpenWith(img));
                                }
                            }
                            Btn::Pin => {
                                if let Some(img) = self.export_current() {
                                    command = Some(CaptureCommand::Pin(img));
                                }
                            }
                            Btn::Exit => {
                                command = self.try_cancel(settings);
                            }
                            Btn::SizeIncrease => {
                                settings.thickness = (settings.thickness + 1).min(60);
                                self.thickness_toast_at = Some(Instant::now());
                            }
                            Btn::SizeDecrease => {
                                settings.thickness = settings.thickness.saturating_sub(1).max(1);
                                self.thickness_toast_at = Some(Instant::now());
                            }
                            Btn::Accept => {
                                if let Some(img) = self.export_current() {
                                    command = Some(CaptureCommand::Accept(img));
                                }
                            }
                        }
                    }
                });
        }

        command
    }
}

fn selection_handles(r: Rect) -> [(Handle, Pos2); 8] {
    [
        (Handle::TopLeft, r.left_top()),
        (Handle::Top, Pos2::new(r.center().x, r.top())),
        (Handle::TopRight, r.right_top()),
        (Handle::Right, Pos2::new(r.right(), r.center().y)),
        (Handle::BottomRight, r.right_bottom()),
        (Handle::Bottom, Pos2::new(r.center().x, r.bottom())),
        (Handle::BottomLeft, r.left_bottom()),
        (Handle::Left, Pos2::new(r.left(), r.center().y)),
    ]
}

/// Arrange `count` circular buttons around Bottom -> Right -> Top -> Left edges of `sel`,
/// staying inside `screen` bounds.
fn layout_perimeter_buttons(
    count: usize,
    sel: Rect,
    screen: Rect,
    btn_size: f32,
    step: f32,
    margin: f32,
) -> Vec<Pos2> {
    let half = btn_size * 0.5;
    let pad = half + 6.0;
    let clamp = |p: Pos2| {
        let min_x = screen.min.x + pad;
        let max_x = (screen.max.x - pad).max(min_x);
        let min_y = screen.min.y + pad;
        let max_y = (screen.max.y - pad).max(min_y);
        Pos2::new(p.x.clamp(min_x, max_x), p.y.clamp(min_y, max_y))
    };

    let mut out = Vec::with_capacity(count);
    let bottom_y = if sel.max.y + margin + btn_size <= screen.max.y {
        sel.max.y + margin + half
    } else {
        sel.max.y - margin - half
    };
    let right_x = if sel.max.x + margin + btn_size <= screen.max.x {
        sel.max.x + margin + half
    } else {
        sel.max.x - margin - half
    };
    let top_y = if sel.min.y - margin - btn_size >= screen.min.y {
        sel.min.y - margin - half
    } else {
        sel.min.y + margin + half
    };

    // Fit up to max horizontal buttons on bottom, then overflow to right, then top
    let max_horiz = ((sel.width().max(260.0) / step).floor() as usize).clamp(6, 12);
    let bottom_n = count.min(max_horiz);
    let start_x = sel.center().x - ((bottom_n as f32 - 1.0) * step) * 0.5;
    for i in 0..bottom_n {
        out.push(clamp(Pos2::new(start_x + i as f32 * step, bottom_y)));
    }

    let rem = count - bottom_n;
    if rem == 0 {
        return out;
    }

    let max_vert = ((sel.height().max(180.0) / step).floor() as usize).clamp(4, 10);
    let right_n = rem.min(max_vert);
    let start_y = sel.max.y - half - ((right_n as f32 - 1.0) * step).min(sel.height());
    for i in 0..right_n {
        out.push(clamp(Pos2::new(right_x, start_y + i as f32 * step)));
    }

    let rem2 = rem - right_n;
    if rem2 > 0 {
        let top_start_x = sel.center().x - ((rem2 as f32 - 1.0) * step) * 0.5;
        for i in 0..rem2 {
            out.push(clamp(Pos2::new(top_start_x + i as f32 * step, top_y)));
        }
    }

    out
}

fn paint_help_box(painter: &egui::Painter, screen: Rect, accent: Color32) {
    // 2-column centered help box (filled with UI color + crisp border)
    #[cfg(target_os = "macos")]
    let rows: [(&str, &str); 7] = [
        ("Mouse", "Select screenshot area"),
        ("Cmd+s", "Save screenshot to a file"),
        ("Cmd+c", "Copy selection to clipboard"),
        ("Mouse Wheel", "Change tool size"),
        ("Right Click", "Show color picker"),
        ("Space", "Open side panel"),
        ("Esc", "Exit"),
    ];
    #[cfg(not(target_os = "macos"))]
    let rows: [(&str, &str); 7] = [
        ("Mouse", "Select screenshot area"),
        ("Ctrl+s", "Save screenshot to a file"),
        ("Ctrl+c", "Copy selection to clipboard"),
        ("Mouse Wheel", "Change tool size"),
        ("Right Click", "Show color picker"),
        ("Space", "Open side panel"),
        ("Esc", "Exit"),
    ];
    let row_h = 20.0_f32;
    let pad_x = 16.0_f32;
    let pad_y = 12.0_f32;
    let key_col_w = 96.0_f32;
    let desc_col_w = 195.0_f32;
    let total_w = pad_x * 2.0 + key_col_w + 14.0 + desc_col_w;
    let total_h = pad_y * 2.0 + rows.len() as f32 * row_h;
    let rect = Rect::from_center_size(screen.center(), Vec2::new(total_w, total_h));

    let bg = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 215);
    let fg = editor::contrast_text_color([accent.r(), accent.g(), accent.b()]);
    painter.rect_filled(rect, 6.0, bg);
    painter.rect_stroke(
        rect,
        6.0,
        Stroke::new(1.5_f32, fg),
        egui::StrokeKind::Inside,
    );

    for (idx, (key, desc)) in rows.iter().enumerate() {
        let y = rect.min.y + pad_y + idx as f32 * row_h + row_h * 0.5;
        painter.text(
            Pos2::new(rect.min.x + pad_x + key_col_w, y),
            egui::Align2::RIGHT_CENTER,
            *key,
            FontId::proportional(13.0),
            fg,
        );
        painter.text(
            Pos2::new(rect.min.x + pad_x + key_col_w + 14.0, y),
            egui::Align2::LEFT_CENTER,
            *desc,
            FontId::proportional(13.0),
            fg,
        );
    }
}

pub(crate) fn rgb_to_hsv(rgb: [u8; 3]) -> [f32; 3] {
    let r = rgb[0] as f32 / 255.0;
    let g = rgb[1] as f32 / 255.0;
    let b = rgb[2] as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d < 1e-6 {
        0.0
    } else if (max - r).abs() < 1e-6 {
        (((g - b) / d) % 6.0 + 6.0) % 6.0 / 6.0
    } else if (max - g).abs() < 1e-6 {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    let s = if max < 1e-6 { 0.0 } else { d / max };
    [h, s, max]
}

pub(crate) fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [u8; 3] {
    let h6 = (h.rem_euclid(1.0)) * 6.0;
    let i = h6.floor() as i32;
    let f = h6 - i as f32;
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    let (r, g, b) = match i.rem_euclid(6) {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    [
        (r * 255.0).round().clamp(0.0, 255.0) as u8,
        (g * 255.0).round().clamp(0.0, 255.0) as u8,
        (b * 255.0).round().clamp(0.0, 255.0) as u8,
    ]
}

/// Interactive circular Hue ring + rotated SV triangle color wheel.
pub(crate) fn draw_color_wheel(
    ui: &mut egui::Ui,
    size: f32,
    hsv: &mut [f32; 3],
    drag: &mut WheelDrag,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click_and_drag());
    let center = rect.center();
    let r_outer = size * 0.48;
    let ring_w = size * 0.14;
    let r_inner = r_outer - ring_w;
    let painter = ui.painter();

    // 1. Hue ring mesh (72 smooth segments)
    let segs = 72_usize;
    let mut ring_mesh = egui::Mesh::default();
    for i in 0..segs {
        let h0 = i as f32 / segs as f32;
        let h1 = (i + 1) as f32 / segs as f32;
        let a0 = h0 * std::f32::consts::TAU;
        let a1 = h1 * std::f32::consts::TAU;
        let c0 = hsv_to_rgb(h0, 1.0, 1.0);
        let c1 = hsv_to_rgb(h1, 1.0, 1.0);
        let col0 = Color32::from_rgb(c0[0], c0[1], c0[2]);
        let col1 = Color32::from_rgb(c1[0], c1[1], c1[2]);

        let p0_in = Pos2::new(center.x + r_inner * a0.cos(), center.y + r_inner * a0.sin());
        let p0_out = Pos2::new(center.x + r_outer * a0.cos(), center.y + r_outer * a0.sin());
        let p1_in = Pos2::new(center.x + r_inner * a1.cos(), center.y + r_inner * a1.sin());
        let p1_out = Pos2::new(center.x + r_outer * a1.cos(), center.y + r_outer * a1.sin());

        let base = ring_mesh.vertices.len() as u32;
        ring_mesh.colored_vertex(p0_in, col0);
        ring_mesh.colored_vertex(p0_out, col0);
        ring_mesh.colored_vertex(p1_out, col1);
        ring_mesh.colored_vertex(p1_in, col1);
        ring_mesh.add_triangle(base, base + 1, base + 2);
        ring_mesh.add_triangle(base, base + 2, base + 3);
    }
    painter.add(egui::Shape::mesh(ring_mesh));

    // 2. Inner SV triangle (vertices: pure Hue, White, Black)
    let hue_angle = hsv[0] * std::f32::consts::TAU;
    let a_hue = hue_angle;
    let a_white = hue_angle + std::f32::consts::TAU / 3.0;
    let a_black = hue_angle + 2.0 * std::f32::consts::TAU / 3.0;
    let tri_r = r_inner - 2.0;
    let v_hue = Pos2::new(
        center.x + tri_r * a_hue.cos(),
        center.y + tri_r * a_hue.sin(),
    );
    let v_white = Pos2::new(
        center.x + tri_r * a_white.cos(),
        center.y + tri_r * a_white.sin(),
    );
    let v_black = Pos2::new(
        center.x + tri_r * a_black.cos(),
        center.y + tri_r * a_black.sin(),
    );

    let pure = hsv_to_rgb(hsv[0], 1.0, 1.0);
    let mut tri_mesh = egui::Mesh::default();
    tri_mesh.colored_vertex(v_hue, Color32::from_rgb(pure[0], pure[1], pure[2]));
    tri_mesh.colored_vertex(v_white, Color32::WHITE);
    tri_mesh.colored_vertex(v_black, Color32::BLACK);
    tri_mesh.add_triangle(0, 1, 2);
    painter.add(egui::Shape::mesh(tri_mesh));

    // 3. Pointer interaction
    let mut changed = false;
    if let Some(pos) = resp.interact_pointer_pos() {
        let d = pos - center;
        let dist = d.length();
        if resp.drag_started() || resp.clicked() {
            *drag = if dist >= r_inner - 2.0 && dist <= r_outer + 6.0 {
                WheelDrag::HueRing
            } else if dist < r_inner {
                WheelDrag::SvTriangle
            } else {
                WheelDrag::None
            };
        }
        match *drag {
            WheelDrag::HueRing => {
                hsv[0] = (d.y.atan2(d.x) / std::f32::consts::TAU).rem_euclid(1.0);
                changed = true;
            }
            WheelDrag::SvTriangle => {
                // Barycentric coordinates inside (v_hue, v_white, v_black)
                let det = (v_white.y - v_black.y) * (v_hue.x - v_black.x)
                    + (v_black.x - v_white.x) * (v_hue.y - v_black.y);
                if det.abs() > 1e-5 {
                    let mut w_h = ((v_white.y - v_black.y) * (pos.x - v_black.x)
                        + (v_black.x - v_white.x) * (pos.y - v_black.y))
                        / det;
                    let mut w_w = ((v_black.y - v_hue.y) * (pos.x - v_black.x)
                        + (v_hue.x - v_black.x) * (pos.y - v_black.y))
                        / det;
                    let mut w_b = 1.0 - w_h - w_w;
                    w_h = w_h.max(0.0);
                    w_w = w_w.max(0.0);
                    w_b = w_b.max(0.0);
                    let sum = (w_h + w_w + w_b).max(1e-6);
                    w_h /= sum;
                    w_w /= sum;
                    let v = (w_h + w_w).clamp(0.0, 1.0);
                    let s = if v > 1e-5 {
                        (w_h / v).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    hsv[1] = s;
                    hsv[2] = v;
                    changed = true;
                }
            }
            WheelDrag::None => {}
        }
    }
    if resp.drag_stopped() {
        *drag = WheelDrag::None;
    }

    // 4. Indicator markers on Hue ring and SV triangle
    let ring_mid = (r_inner + r_outer) * 0.5;
    let hue_dot = Pos2::new(
        center.x + ring_mid * hue_angle.cos(),
        center.y + ring_mid * hue_angle.sin(),
    );
    painter.circle_stroke(hue_dot, 5.0, Stroke::new(2.0_f32, Color32::WHITE));
    painter.circle_stroke(hue_dot, 6.2, Stroke::new(1.0_f32, Color32::BLACK));

    let w_h = hsv[1] * hsv[2];
    let w_w = (1.0 - hsv[1]) * hsv[2];
    let w_b = 1.0 - hsv[2];
    let sv_dot = Pos2::new(
        v_hue.x * w_h + v_white.x * w_w + v_black.x * w_b,
        v_hue.y * w_h + v_white.y * w_w + v_black.y * w_b,
    );
    painter.circle_stroke(sv_dot, 5.0, Stroke::new(2.0_f32, Color32::WHITE));
    painter.circle_stroke(sv_dot, 6.2, Stroke::new(1.0_f32, Color32::BLACK));

    changed
}
