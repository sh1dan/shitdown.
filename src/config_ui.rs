use crate::{
    capture::{self, WheelDrag},
    desktop::Desktop,
    icons::Icon,
    settings::{self, ALL_BUTTON_IDS, GeometryLocation, Settings},
};
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, Vec2};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ConfigTab {
    General,
    Interface,
    Filename,
    Shortcuts,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum InterfaceSubTab {
    UiColorEditor,
    ColorpickerEditor,
}

pub struct ConfigUiState {
    pub tab: ConfigTab,
    sub_tab: InterfaceSubTab,
    editing_contrast: bool,
    main_hex: String,
    contrast_hex: String,
    selected_preset_idx: usize,
    edit_preset_hex: String,
    add_preset_color: [u8; 3],
    add_preset_hex: String,
    wheel_hsv: [f32; 3],
    wheel_last_rgb: [u8; 3],
    wheel_drag: WheelDrag,
    add_wheel_hsv: [f32; 3],
    add_wheel_drag: WheelDrag,
}

impl ConfigUiState {
    pub fn new(settings: &Settings) -> Self {
        let first = settings
            .user_colors
            .first()
            .copied()
            .unwrap_or(settings::LIME_RGB);
        Self {
            tab: ConfigTab::General,
            sub_tab: InterfaceSubTab::UiColorEditor,
            editing_contrast: false,
            main_hex: settings::rgb_to_hex(settings.ui_color),
            contrast_hex: settings::rgb_to_hex(settings.contrast_color),
            selected_preset_idx: 0,
            edit_preset_hex: settings::rgb_to_hex(first),
            add_preset_color: [255, 0, 23],
            add_preset_hex: "#ff0017".into(),
            wheel_hsv: capture::rgb_to_hsv(settings.ui_color),
            wheel_last_rgb: settings.ui_color,
            wheel_drag: WheelDrag::None,
            add_wheel_hsv: capture::rgb_to_hsv([255, 0, 23]),
            add_wheel_drag: WheelDrag::None,
        }
    }

    /// Returns `true` if user pressed Esc to close the Configuration window.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        settings: &mut Settings,
        desktop: &mut Option<Desktop>,
        status: &mut String,
    ) -> bool {
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            return true;
        }
        let mut changed = false;

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(Color32::from_rgb(44, 44, 48))
                    .inner_margin(10.0),
            )
            .show(ctx, |ui| {
                // Top tab bar with SVG icons
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for (tab, icon, label) in [
                        (ConfigTab::General, Icon::Config, "General"),
                        (ConfigTab::Interface, Icon::Graphics, "Interface"),
                        (ConfigTab::Filename, Icon::NameEdition, "Filename Editor"),
                        (ConfigTab::Shortcuts, Icon::Shortcut, "Shortcuts"),
                    ] {
                        let selected = self.tab == tab;
                        let fill = if selected {
                            Color32::from_rgb(64, 64, 70)
                        } else {
                            Color32::from_rgb(36, 36, 40)
                        };
                        let btn = egui::Button::image_and_text(
                            egui::Image::new(icon.white_source())
                                .fit_to_exact_size(Vec2::splat(14.0)),
                            label,
                        )
                        .fill(fill);
                        if ui.add(btn).clicked() {
                            self.tab = tab;
                        }
                    }
                });
                ui.separator();
                ui.add_space(6.0);

                match self.tab {
                    ConfigTab::General => {
                        changed |= self.show_general(ui, settings, status);
                    }
                    ConfigTab::Interface => {
                        changed |= self.show_interface(ui, settings);
                    }
                    ConfigTab::Filename => {
                        changed |= self.show_filename(ui, settings, status);
                    }
                    ConfigTab::Shortcuts => {
                        self.show_shortcuts(ui, settings, desktop, status);
                    }
                }

                if changed && settings.validate().is_ok() {
                    let _ = settings.save();
                }
            });

        false
    }

    fn show_general(
        &mut self,
        ui: &mut egui::Ui,
        settings: &mut Settings,
        status: &mut String,
    ) -> bool {
        let mut changed = false;

        // Scrollable options list (full width, right-edge scrollbar)
        egui::ScrollArea::vertical()
            .id_salt("general_scroll")
            .auto_shrink([false, false])
            .max_height(260.0)
            .show(ui, |ui| {
                if ui
                    .checkbox(
                        &mut settings.launch_at_startup,
                        "Launch in background at startup",
                    )
                    .changed()
                {
                    changed = true;
                    set_autostart(settings.launch_at_startup);
                }
                changed |= ui
                    .checkbox(
                        &mut settings.auto_unload_memory,
                        "Automatically unload from memory when it is not needed",
                    )
                    .changed();
                changed |= ui
                    .checkbox(&mut settings.show_tray_icon, "Show tray icon")
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut settings.show_desktop_notifications,
                        "Show desktop notifications",
                    )
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut settings.show_abort_notifications,
                        "Show abort notifications",
                    )
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut settings.auto_check_updates,
                        "Automatic check for updates",
                    )
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut settings.show_welcome_on_launch,
                        "Show welcome message on launch",
                    )
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut settings.ask_before_quit_capture,
                        "Ask before quit capture",
                    )
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut settings.allow_multiple_instances,
                        "Allow multiple shitdown GUI instances simultaneously",
                    )
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut settings.use_last_region,
                        "Use last region for GUI mode",
                    )
                    .changed();
                changed |= ui
                    .checkbox(&mut settings.show_help, "Show help message")
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut settings.show_side_panel_button,
                        "Show the side panel button",
                    )
                    .changed();
                changed |= ui
                    .checkbox(&mut settings.copy_on_double_click, "Copy on double click")
                    .changed();
                changed |= ui
                    .checkbox(&mut settings.save_after_copy, "Save image after copy")
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut settings.copy_path_after_save,
                        "Copy file path after save",
                    )
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut settings.anti_alias_pin_zoom,
                        "Anti-aliasing image when zoom the pinned image",
                    )
                    .changed();
                changed |= ui
                    .checkbox(&mut settings.insecure_pixelate, "Insecure Pixelate")
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut settings.capture_active_monitor,
                        "Capture active monitor in X11 and Windows (skip monitor selection)",
                    )
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut settings.use_large_palette,
                        "Use large predefined color palette",
                    )
                    .changed();
                ui.horizontal(|ui| {
                    changed |= ui
                        .add_sized(
                            [150.0, 22.0],
                            egui::DragValue::new(&mut settings.geometry_timeout_ms)
                                .range(0..=30000),
                        )
                        .changed();
                    ui.label("Set geometry display timeout (ms)");
                });
                changed |= ui
                    .checkbox(&mut settings.show_magnifier, "Show magnifier")
                    .changed();
                changed |= ui
                    .checkbox(&mut settings.square_magnifier, "Square shaped magnifier")
                    .changed();
                ui.horizontal(|ui| {
                    changed |= ui
                        .add_sized(
                            [150.0, 22.0],
                            egui::DragValue::new(&mut settings.jpeg_quality).range(1..=100),
                        )
                        .changed();
                    ui.label("JPEG Quality");
                });
                changed |= ui
                    .checkbox(&mut settings.reverse_arrow, "Reverse arrow")
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut settings.counter_outline,
                        "Draw outline around circle counter",
                    )
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut settings.copy_url_after_upload,
                        "Copy URL after upload to shitdown.cc",
                    )
                    .changed();
            });

        ui.add_space(6.0);
        ui.label(egui::RichText::new("Save Path").strong());
        egui::Frame::group(ui.style())
            .fill(Color32::from_rgb(50, 50, 54))
            .inner_margin(8.0)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    let mut dir_str = settings.save_dir.to_string_lossy().to_string();
                    let w = (ui.available_width() - 92.0).max(160.0);
                    if ui
                        .add_sized([w, 24.0], egui::TextEdit::singleline(&mut dir_str))
                        .changed()
                    {
                        settings.save_dir = PathBuf::from(dir_str);
                        changed = true;
                    }
                    if ui
                        .add_sized([84.0, 24.0], egui::Button::new("Change..."))
                        .clicked()
                        && let Some(dir) = rfd::FileDialog::new().pick_folder()
                    {
                        settings.save_dir = dir;
                        changed = true;
                    }
                });
                changed |= ui
                    .checkbox(
                        &mut settings.fixed_path,
                        "Use fixed path for screenshots to save",
                    )
                    .changed();
                ui.horizontal(|ui| {
                    ui.label("Preferred save file extension:");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::ComboBox::from_id_salt("pref_ext")
                            .width(180.0)
                            .selected_text(&settings.preferred_ext)
                            .show_ui(ui, |ui| {
                                for ext in ["png", "jpg", "bmp"] {
                                    if ui
                                        .selectable_value(
                                            &mut settings.preferred_ext,
                                            ext.into(),
                                            ext,
                                        )
                                        .changed()
                                    {
                                        changed = true;
                                    }
                                }
                            });
                    });
                });
            });

        ui.add_space(6.0);
        ui.label(egui::RichText::new("Undo limit").strong());
        egui::Frame::group(ui.style())
            .fill(Color32::from_rgb(50, 50, 54))
            .inner_margin(8.0)
            .show(ui, |ui| {
                let mut ul = settings.undo_limit;
                if ui
                    .add_sized(
                        [ui.available_width(), 24.0],
                        egui::DragValue::new(&mut ul).range(1..=200),
                    )
                    .changed()
                {
                    settings.undo_limit = ul;
                    changed = true;
                }
            });

        ui.add_space(6.0);
        ui.label(egui::RichText::new("Selection Geometry Display").strong());
        egui::Frame::group(ui.style())
            .fill(Color32::from_rgb(50, 50, 54))
            .inner_margin(8.0)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label("Display Location");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::ComboBox::from_id_salt("geom_loc")
                            .width(180.0)
                            .selected_text(settings.geometry_location.label())
                            .show_ui(ui, |ui| {
                                for loc in GeometryLocation::ALL {
                                    if ui
                                        .selectable_value(
                                            &mut settings.geometry_location,
                                            loc,
                                            loc.label(),
                                        )
                                        .changed()
                                    {
                                        changed = true;
                                    }
                                }
                            });
                    });
                });
            });

        ui.add_space(6.0);
        ui.label(egui::RichText::new("Configuration File").strong());
        egui::Frame::group(ui.style())
            .fill(Color32::from_rgb(50, 50, 54))
            .inner_margin(8.0)
            .show(ui, |ui| {
                let third = ((ui.available_width() - 16.0) / 3.0).max(80.0);
                ui.horizontal(|ui| {
                    if ui
                        .add_sized([third, 26.0], egui::Button::new("Export"))
                        .clicked()
                        && let Some(path) = rfd::FileDialog::new()
                            .set_file_name("shitdown-settings.json")
                            .add_filter("JSON", &["json"])
                            .save_file()
                    {
                        match settings.export_to(&path) {
                            Ok(()) => *status = format!("Exported to {}", path.display()),
                            Err(e) => *status = format!("Export failed: {e}"),
                        }
                    }
                    if ui
                        .add_sized([third, 26.0], egui::Button::new("Import"))
                        .clicked()
                        && let Some(path) = rfd::FileDialog::new()
                            .add_filter("JSON", &["json"])
                            .pick_file()
                    {
                        match Settings::import_from(&path) {
                            Ok(s) => {
                                *settings = s;
                                self.main_hex = settings::rgb_to_hex(settings.ui_color);
                                self.contrast_hex = settings::rgb_to_hex(settings.contrast_color);
                                self.wheel_last_rgb = settings.ui_color;
                                self.wheel_hsv = capture::rgb_to_hsv(settings.ui_color);
                                self.selected_preset_idx = 0;
                                self.edit_preset_hex = settings::rgb_to_hex(
                                    settings
                                        .user_colors
                                        .first()
                                        .copied()
                                        .unwrap_or(settings::LIME_RGB),
                                );
                                set_autostart(settings.launch_at_startup);
                                let _ = settings.save();
                                *status = "Configuration imported.".into();
                            }
                            Err(e) => *status = format!("Import failed: {e}"),
                        }
                    }
                    if ui
                        .add_sized([third, 26.0], egui::Button::new("Reset"))
                        .clicked()
                    {
                        *settings = Settings::default();
                        self.main_hex = settings::rgb_to_hex(settings.ui_color);
                        self.contrast_hex = settings::rgb_to_hex(settings.contrast_color);
                        self.wheel_last_rgb = settings.ui_color;
                        self.wheel_hsv = capture::rgb_to_hsv(settings.ui_color);
                        self.selected_preset_idx = 0;
                        self.edit_preset_hex = settings::rgb_to_hex(
                            settings
                                .user_colors
                                .first()
                                .copied()
                                .unwrap_or(settings::LIME_RGB),
                        );
                        set_autostart(settings.launch_at_startup);
                        let _ = settings.save();
                        *status = "Configuration reset to defaults.".into();
                    }
                });
            });

        changed
    }

    fn show_interface(&mut self, ui: &mut egui::Ui, settings: &mut Settings) -> bool {
        let mut changed = false;

        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), 24.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label("UI language");
                egui::ComboBox::from_id_salt("ui_lang")
                    .width(90.0)
                    .selected_text(&settings.ui_language)
                    .show_ui(ui, |ui| {
                        for lang in ["auto", "en", "ru", "de_DE", "es", "fr", "ja", "zh_CN"] {
                            if ui
                                .selectable_value(&mut settings.ui_language, lang.into(), lang)
                                .changed()
                            {
                                changed = true;
                            }
                        }
                    });
            },
        );

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut self.sub_tab,
                InterfaceSubTab::UiColorEditor,
                "UI Color Editor",
            );
            ui.selectable_value(
                &mut self.sub_tab,
                InterfaceSubTab::ColorpickerEditor,
                "Colorpicker Editor",
            );
        });

        egui::Frame::group(ui.style())
            .fill(Color32::from_rgb(52, 52, 57))
            .inner_margin(10.0)
            .show(ui, |ui| {
                ui.set_min_size(Vec2::new(ui.available_width(), 264.0));
                match self.sub_tab {
                    InterfaceSubTab::UiColorEditor => {
                        let current_rgb = if self.editing_contrast {
                            settings.contrast_color
                        } else {
                            settings.ui_color
                        };
                        if self.wheel_last_rgb != current_rgb {
                            self.wheel_hsv = capture::rgb_to_hsv(current_rgb);
                            self.wheel_last_rgb = current_rgb;
                        }
                        ui.add_space(40.0);
                        ui.horizontal(|ui| {
                            ui.add_space(36.0);
                            if capture::draw_color_wheel(
                                ui,
                                156.0,
                                &mut self.wheel_hsv,
                                &mut self.wheel_drag,
                            ) {
                                let rgb = capture::hsv_to_rgb(
                                    self.wheel_hsv[0],
                                    self.wheel_hsv[1],
                                    self.wheel_hsv[2],
                                );
                                if self.editing_contrast {
                                    settings.contrast_color = rgb;
                                } else {
                                    settings.ui_color = rgb;
                                }
                                self.wheel_last_rgb = rgb;
                                self.main_hex = settings::rgb_to_hex(settings.ui_color);
                                self.contrast_hex = settings::rgb_to_hex(settings.contrast_color);
                                changed = true;
                            }
                            ui.add_space(22.0);

                            ui.vertical(|ui| {
                                let label = if self.editing_contrast {
                                    "Hex for Contrast Color"
                                } else {
                                    "Hex for Main Color"
                                };
                                ui.label(label);
                                let hex_buf = if self.editing_contrast {
                                    &mut self.contrast_hex
                                } else {
                                    &mut self.main_hex
                                };
                                if ui
                                    .add_sized([120.0, 24.0], egui::TextEdit::singleline(hex_buf))
                                    .changed()
                                    && let Some(rgb) = settings::hex_to_rgb(hex_buf)
                                {
                                    if self.editing_contrast {
                                        settings.contrast_color = rgb;
                                    } else {
                                        settings.ui_color = rgb;
                                    }
                                    changed = true;
                                }
                                ui.add_space(6.0);
                                ui.label("Select a Button to modify it");
                                ui.horizontal(|ui| {
                                    let mc = Color32::from_rgb(
                                        settings.ui_color[0],
                                        settings.ui_color[1],
                                        settings.ui_color[2],
                                    );
                                    let (r, resp) =
                                        ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
                                    ui.painter().circle_filled(r.center(), 13.0, mc);
                                    if !self.editing_contrast {
                                        ui.painter().circle_stroke(
                                            r.center(),
                                            14.5,
                                            Stroke::new(1.5_f32, Color32::WHITE),
                                        );
                                    }
                                    if resp.clicked() {
                                        self.editing_contrast = false;
                                    }
                                    ui.label("Main Color");
                                });
                                ui.horizontal(|ui| {
                                    let cc = Color32::from_rgb(
                                        settings.contrast_color[0],
                                        settings.contrast_color[1],
                                        settings.contrast_color[2],
                                    );
                                    let (r, resp) =
                                        ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
                                    ui.painter().circle_filled(r.center(), 13.0, cc);
                                    if self.editing_contrast {
                                        ui.painter().circle_stroke(
                                            r.center(),
                                            14.5,
                                            Stroke::new(1.5_f32, Color32::WHITE),
                                        );
                                    }
                                    if resp.clicked() {
                                        self.editing_contrast = true;
                                    }
                                    ui.label("Contrast Color");
                                });
                            });
                        });
                    }
                    InterfaceSubTab::ColorpickerEditor => {
                        if self.selected_preset_idx >= settings.user_colors.len() {
                            self.selected_preset_idx = 0;
                        }
                        ui.horizontal(|ui| {
                            // Left column: circular preset ring on top, Hue+SV wheel below
                            ui.vertical(|ui| {
                                let ring_box = Vec2::splat(124.0);
                                let (rect, _) = ui.allocate_exact_size(ring_box, Sense::hover());
                                let center = rect.center();
                                let count = settings.user_colors.len().max(1);
                                let radius = 44.0_f32;
                                for (idx, rgb) in settings.user_colors.iter().enumerate() {
                                    let angle = (idx as f32 / count as f32) * std::f32::consts::TAU
                                        - std::f32::consts::FRAC_PI_2;
                                    let p = Pos2::new(
                                        center.x + radius * angle.cos(),
                                        center.y + radius * angle.sin(),
                                    );
                                    let hit = Rect::from_center_size(p, Vec2::splat(20.0));
                                    let resp = ui.interact(
                                        hit,
                                        ui.id().with(("cfg_preset", idx)),
                                        Sense::click(),
                                    );
                                    if idx == self.selected_preset_idx {
                                        ui.painter().circle_stroke(
                                            p,
                                            10.5,
                                            Stroke::new(2.0_f32, Color32::WHITE),
                                        );
                                    }
                                    ui.painter().circle_filled(
                                        p,
                                        8.5,
                                        Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
                                    );
                                    if resp.clicked() {
                                        self.selected_preset_idx = idx;
                                        self.edit_preset_hex = settings::rgb_to_hex(*rgb);
                                    }
                                }

                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.add_space(4.0);
                                    if capture::draw_color_wheel(
                                        ui,
                                        116.0,
                                        &mut self.add_wheel_hsv,
                                        &mut self.add_wheel_drag,
                                    ) {
                                        let rgb = capture::hsv_to_rgb(
                                            self.add_wheel_hsv[0],
                                            self.add_wheel_hsv[1],
                                            self.add_wheel_hsv[2],
                                        );
                                        self.add_preset_color = rgb;
                                        self.add_preset_hex = settings::rgb_to_hex(rgb);
                                    }
                                });
                            });

                            ui.add_space(12.0);

                            // Right column: Edit Preset (Hex + Update + Delete) & Add Preset (Hex + Add)
                            ui.vertical(|ui| {
                                let col_w = ui.available_width().max(140.0);
                                ui.add_space(14.0);
                                ui.label("Edit Preset:");
                                ui.add_sized(
                                    [col_w, 24.0],
                                    egui::TextEdit::singleline(&mut self.edit_preset_hex),
                                );
                                if ui
                                    .add_sized([col_w, 26.0], egui::Button::new("Update"))
                                    .clicked()
                                    && let Some(rgb) = settings::hex_to_rgb(&self.edit_preset_hex)
                                    && let Some(slot) =
                                        settings.user_colors.get_mut(self.selected_preset_idx)
                                {
                                    *slot = rgb;
                                    changed = true;
                                }
                                if ui
                                    .add_sized([col_w, 26.0], egui::Button::new("Delete"))
                                    .clicked()
                                    && settings.user_colors.len() > 2
                                {
                                    settings.user_colors.remove(self.selected_preset_idx);
                                    self.selected_preset_idx = self
                                        .selected_preset_idx
                                        .min(settings.user_colors.len() - 1);
                                    self.edit_preset_hex = settings::rgb_to_hex(
                                        settings.user_colors[self.selected_preset_idx],
                                    );
                                    changed = true;
                                }

                                ui.add_space(36.0);
                                ui.label("Add Preset:");
                                if ui
                                    .add_sized(
                                        [col_w, 24.0],
                                        egui::TextEdit::singleline(&mut self.add_preset_hex),
                                    )
                                    .changed()
                                    && let Some(rgb) = settings::hex_to_rgb(&self.add_preset_hex)
                                {
                                    self.add_preset_color = rgb;
                                    self.add_wheel_hsv = capture::rgb_to_hsv(rgb);
                                }
                                if ui
                                    .add_sized([col_w, 26.0], egui::Button::new("Add"))
                                    .clicked()
                                    && settings.user_colors.len() < 16
                                {
                                    settings.user_colors.push(self.add_preset_color);
                                    changed = true;
                                }
                            });
                        });
                    }
                }
            });

        ui.add_space(6.0);
        let pct = ((settings.opacity as f32 / 255.0) * 100.0).round() as u32;
        ui.label(format!("Opacity of area outside selection: {pct}%"));
        ui.horizontal(|ui| {
            ui.label("0%");
            let mut op = settings.opacity as u32;
            ui.spacing_mut().slider_width = (ui.available_width() - 48.0).max(120.0);
            if ui
                .add(egui::Slider::new(&mut op, 0..=255).show_value(false))
                .changed()
            {
                settings.opacity = op as u8;
                changed = true;
            }
            ui.label("100%");
        });

        ui.add_space(6.0);
        ui.label("Button Selection");
        egui::Frame::group(ui.style())
            .fill(Color32::from_rgb(50, 50, 54))
            .inner_margin(8.0)
            .show(ui, |ui| {
                let inner_w = ui.available_width();
                let list_h = (ui.available_height() - 52.0).clamp(96.0, 150.0);
                egui::Frame::NONE
                    .fill(Color32::from_rgb(30, 30, 34))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(66, 66, 72)))
                    .inner_margin(6.0)
                    .show(ui, |ui| {
                        ui.set_min_width((inner_w - 14.0).max(200.0));
                        egui::ScrollArea::vertical()
                            .id_salt("button_selection_scroll")
                            .max_height(list_h)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                for (id, icon, label) in [
                                    ("pencil", Icon::Pencil, "Pencil"),
                                    ("line", Icon::Line, "Line"),
                                    ("arrow", Icon::Arrow, "Arrow"),
                                    ("selection", Icon::Selection, "Rectangular Selection"),
                                    ("rectangle", Icon::Rectangle, "Rectangle"),
                                    ("circle", Icon::Circle, "Circle"),
                                    ("marker", Icon::Marker, "Marker"),
                                    ("text", Icon::Text, "Text"),
                                    ("circlecount", Icon::CircleCount, "Circle Counter"),
                                    ("pixelate", Icon::Pixelate, "Pixelate"),
                                    ("invert", Icon::Invert, "Invert"),
                                    ("move", Icon::Move, "Move"),
                                    ("undo", Icon::Undo, "Undo"),
                                    ("redo", Icon::Redo, "Redo"),
                                    ("copy", Icon::Copy, "Copy"),
                                    ("save", Icon::Save, "Save"),
                                    ("upload", Icon::Upload, "Upload to shitdown.cc"),
                                    ("openwith", Icon::Apps, "Open with App"),
                                    ("exit", Icon::Exit, "Exit"),
                                    ("pin", Icon::Pin, "Pin"),
                                    ("sizeincrease", Icon::SizeIncrease, "Increase Tool Size"),
                                    ("sizedecrease", Icon::SizeDecrease, "Decrease Tool Size"),
                                    ("accept", Icon::Accept, "Accept"),
                                ] {
                                    let mut enabled = settings.is_button_enabled(id);
                                    ui.horizontal(|ui| {
                                        if ui.checkbox(&mut enabled, "").changed() {
                                            settings.set_button_enabled(id, enabled);
                                            changed = true;
                                        }
                                        ui.add(
                                            egui::Image::new(icon.white_source())
                                                .fit_to_exact_size(Vec2::splat(16.0)),
                                        );
                                        ui.label(label);
                                    });
                                }
                            });
                    });

                ui.add_space(6.0);
                let all_selected = settings.enabled_buttons.len() >= ALL_BUTTON_IDS.len();
                let toggle_label = if all_selected {
                    "Deselect All"
                } else {
                    "Select All"
                };
                if ui
                    .add_sized([inner_w, 24.0], egui::Button::new(toggle_label))
                    .clicked()
                {
                    if all_selected {
                        settings.enabled_buttons.clear();
                    } else {
                        settings.enabled_buttons =
                            ALL_BUTTON_IDS.iter().map(|s| (*s).to_string()).collect();
                    }
                    changed = true;
                }
            });

        changed
    }

    fn show_filename(
        &mut self,
        ui: &mut egui::Ui,
        settings: &mut Settings,
        status: &mut String,
    ) -> bool {
        let mut changed = false;

        ui.label("Edit the name of your captures:");
        ui.add_space(6.0);

        // 2-column grid of 15 strftime token buttons
        let col_w = ((ui.available_width() - 8.0) / 2.0).max(120.0);
        let tokens: [(&str, &str); 15] = [
            ("Century (00-99)", "%C"),
            ("Day (001-366)", "%j"),
            ("Day (01-31)", "%d"),
            ("Day of Month (1-31)", "%e"),
            ("Full Date (%Y-%m-%d)", "%F"),
            ("Full Date (%d-%m-%Y)", "%d-%m-%Y"),
            ("Hour (00-23)", "%H"),
            ("Hour (01-12)", "%I"),
            ("Minute (00-59)", "%M"),
            ("Month (01-12)", "%m"),
            ("Second (00-59)", "%S"),
            ("Week (01-53)", "%V"),
            ("Week Day (1-7)", "%u"),
            ("Year (00-99)", "%y"),
            ("Year (2000)", "%Y"),
        ];

        egui::Grid::new("filename_tokens_grid")
            .num_columns(2)
            .spacing([8.0, 6.0])
            .show(ui, |ui| {
                for (i, (label, tok)) in tokens.iter().enumerate() {
                    if ui
                        .add_sized([col_w, 34.0], egui::Button::new(*label))
                        .clicked()
                    {
                        settings.filename.push_str(tok);
                        changed = true;
                    }
                    if i % 2 == 1 {
                        ui.end_row();
                    }
                }
            });

        ui.add_space(10.0);
        ui.label("Edit:");
        if ui
            .add_sized(
                [ui.available_width(), 24.0],
                egui::TextEdit::singleline(&mut settings.filename),
            )
            .changed()
        {
            changed = true;
        }
        ui.add_space(4.0);
        ui.label("Preview:");
        let full_name = settings.filename();
        let mut preview = full_name
            .rsplit_once('.')
            .map(|(stem, _)| stem.to_string())
            .unwrap_or(full_name);
        ui.add_enabled(
            false,
            egui::TextEdit::singleline(&mut preview).desired_width(ui.available_width()),
        );

        ui.add_space(8.0);
        let third = ((ui.available_width() - 16.0) / 3.0).max(80.0);
        ui.horizontal(|ui| {
            if ui
                .add_sized([third, 26.0], egui::Button::new("Save"))
                .clicked()
            {
                match settings.validate().and_then(|()| settings.save()) {
                    Ok(()) => *status = "Filename pattern saved.".into(),
                    Err(e) => *status = format!("Invalid pattern: {e}"),
                }
            }
            if ui
                .add_sized([third, 26.0], egui::Button::new("Restore"))
                .clicked()
            {
                settings.filename = "%F_%H-%M".into();
                changed = true;
            }
            if ui
                .add_sized([third, 26.0], egui::Button::new("Clear"))
                .clicked()
            {
                settings.filename.clear();
                changed = true;
            }
        });

        changed
    }

    fn show_shortcuts(
        &mut self,
        ui: &mut egui::Ui,
        _settings: &mut Settings,
        _desktop: &mut Option<Desktop>,
        _status: &mut String,
    ) {
        let total_w = (ui.available_width() - 16.0).max(320.0);
        let desc_w = (total_w * 0.56).floor();
        let key_w = (total_w - desc_w).max(120.0);
        let table_h = (ui.available_height() - 34.0).max(200.0);

        egui::Frame::group(ui.style())
            .fill(Color32::from_rgb(42, 42, 46))
            .inner_margin(0.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("shortcuts_scroll")
                    .max_height(table_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        egui::Grid::new("shortcuts_table")
                            .striped(true)
                            .num_columns(2)
                            .spacing([0.0, 2.0])
                            .show(ui, |ui| {
                                ui.allocate_ui_with_layout(
                                    Vec2::new(desc_w, 24.0),
                                    egui::Layout::centered_and_justified(
                                        egui::Direction::LeftToRight,
                                    ),
                                    |ui| {
                                        ui.label(egui::RichText::new("Description").strong());
                                    },
                                );
                                ui.allocate_ui_with_layout(
                                    Vec2::new(key_w, 24.0),
                                    egui::Layout::centered_and_justified(
                                        egui::Direction::LeftToRight,
                                    ),
                                    |ui| {
                                        ui.label(egui::RichText::new("Key").strong());
                                    },
                                );
                                ui.end_row();

                                for (desc, key) in [
                                    ("Set the Pencil as the paint tool", "p"),
                                    ("Set the Line as the paint tool", "d"),
                                    ("Set the Arrow as the paint tool", "a"),
                                    ("Set Selection as the paint tool", "s"),
                                    ("Set the Rectangle as the paint tool", "r"),
                                    ("Set the Circle as the paint tool", "c"),
                                    ("Set the Marker as the paint tool", "m"),
                                    ("Add text to your capture", "t"),
                                    ("Add an autoincrementing counter bubble", "n"),
                                    ("Set Pixelate as the paint tool.", "b"),
                                    ("Set Inverter as the paint tool", "i"),
                                    ("Move the selection area", "Ctrl+m"),
                                    ("Undo the last modification", "Ctrl+z"),
                                    ("Redo the next modification", "Ctrl+Shift+z"),
                                    ("Copy selection to clipboard", "Ctrl+c"),
                                    ("Save screenshot to a file", "Ctrl+s"),
                                    ("Upload to shitdown.cc", "Ctrl+u"),
                                    ("Leave the capture screen", "Ctrl+q"),
                                    ("Choose an app to open the capture", "Ctrl+o"),
                                    ("Pin image on the desktop", "Ctrl+p"),
                                    ("Increase the size of the other tools", "+"),
                                    ("Decrease the size of the other tools", "-"),
                                    ("Accept the capture", "Enter"),
                                    ("Toggle side panel", "Space"),
                                    ("Grab a color from the screen", "g"),
                                    ("Resize selection left 1px", "Shift+Left"),
                                    ("Resize selection right 1px", "Shift+Right"),
                                    ("Resize selection up 1px", "Shift+Up"),
                                    ("Resize selection down 1px", "Shift+Down"),
                                    ("Symmetrically decrease width by 2px", "Ctrl+Shift+Left"),
                                    ("Symmetrically increase width by 2px", "Ctrl+Shift+Right"),
                                    ("Symmetrically increase height by 2px", "Ctrl+Shift+Up"),
                                    ("Symmetrically decrease height by 2px", "Ctrl+Shift+Down"),
                                    ("Select entire screen", "Ctrl+a"),
                                    ("Move selection left 1px", "Left"),
                                    ("Move selection right 1px", "Right"),
                                    ("Move selection up 1px", "Up"),
                                    ("Move selection down 1px", "Down"),
                                    ("Commit text in text area", "Ctrl+Enter"),
                                    ("Cancel current selection", "Ctrl+Backspace"),
                                    ("Close Active Pinned Window", "Esc"),
                                    ("Show color picker", "Right Click"),
                                    ("Change the tool's size", "Mouse Wheel"),
                                ] {
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(desc_w, 22.0),
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            ui.add_space(6.0);
                                            ui.label(desc);
                                        },
                                    );
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(key_w, 22.0),
                                        egui::Layout::centered_and_justified(
                                            egui::Direction::LeftToRight,
                                        ),
                                        |ui| {
                                            #[cfg(target_os = "macos")]
                                            let display_key = key.replace("Ctrl+", "Cmd+");
                                            #[cfg(not(target_os = "macos"))]
                                            let display_key = key;
                                            ui.label(display_key);
                                        },
                                    );
                                    ui.end_row();
                                }
                            });
                    });
            });
    }
}

/// Enable or disable OS startup entry (Windows Run key, macOS LaunchAgent, Linux XDG autostart).
pub fn set_autostart(enabled: bool) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        if enabled {
            if let Ok(exe) = std::env::current_exe() {
                let _ = std::process::Command::new("reg")
                    .args([
                        "add",
                        key,
                        "/v",
                        "shitdown",
                        "/t",
                        "REG_SZ",
                        "/d",
                        &format!("\"{}\"", exe.display()),
                        "/f",
                    ])
                    .creation_flags(CREATE_NO_WINDOW)
                    .output();
            }
        } else {
            let _ = std::process::Command::new("reg")
                .args(["delete", key, "/v", "shitdown", "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) {
            let plist = home.join("Library/LaunchAgents/cc.shitdown.app.plist");
            if enabled {
                if let Ok(exe) = std::env::current_exe() {
                    if let Some(parent) = plist.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    let body = format!(
                        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
                         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
                         <plist version=\"1.0\">\n\
                         <dict>\n\
                           <key>Label</key><string>cc.shitdown.app</string>\n\
                           <key>ProgramArguments</key><array><string>{}</string></array>\n\
                           <key>RunAtLoad</key><true/>\n\
                         </dict>\n\
                         </plist>\n",
                        exe.display()
                    );
                    let _ = std::fs::write(&plist, body);
                }
            } else {
                let _ = std::fs::remove_file(&plist);
            }
        }
    }
    #[cfg(target_os = "linux")]
    {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))
            });
        if let Some(cfg_dir) = base {
            let desktop = cfg_dir.join("autostart/shitdown.desktop");
            if enabled {
                if let Ok(exe) = std::env::current_exe() {
                    if let Some(parent) = desktop.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    let body = format!(
                        "[Desktop Entry]\nType=Application\nName=shitdown\nComment=capture. edit. share.\nExec=\"{}\"\nIcon=shitdown\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
                        exe.display()
                    );
                    let _ = std::fs::write(&desktop, body);
                }
            } else {
                let _ = std::fs::remove_file(&desktop);
            }
        }
    }
}
