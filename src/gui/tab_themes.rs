use super::{truncate_chars, StreamDeskGui};
use crate::ui_theme::{bankdash_card, bankdash_pill_switch, bankdash_toggle, darken, font_bold, font_semibold, lerp_color, paint_icon, paint_medallion, paint_smooth_gradient_rect, paint_smooth_rect, paint_smooth_shadow, palette_by_id, section_title, status_pill, text_semibold, with_alpha, Icon, MedallionTone, ThemePalette, THEMES};
use eframe::egui;

const DASH_LAYOUTS: [(&str, &str, &str); 3] = [
    ("studio", "Studio 4:3", "Bento + Dock đáy"),
    ("media_focus", "Tập trung Video", "Cinema tràn viền"),
    ("command", "Trạm 8 phím", "Media + 8 phím"),
];

const CLOCK_STYLES: [(&str, &str); 3] = [
    ("24h_sec", "24h + giây"),
    ("24h", "24h gọn"),
    ("12h", "12h AM/PM"),
];


impl StreamDeskGui {
    // =========================================================================
    // TAB 2: TÙY BIẾN IPAD (Minimal BankDash Theme Cards + 4:3 Cinema Preview)
    // =========================================================================

    pub(super) fn render_themes_tab(&mut self, ui: &mut egui::Ui, pal: &ThemePalette, time: f64) {
        let mobile_pal = palette_by_id(&self.cfg.theme);
        let mut ui_changed = false;

        if self.cfg.dashboard.pinned_indices.len() < 4 {
            let defaults = [6usize, 7, 8, 9];
            while self.cfg.dashboard.pinned_indices.len() < 4 {
                self.cfg
                    .dashboard
                    .pinned_indices
                    .push(defaults[self.cfg.dashboard.pinned_indices.len()]);
            }
        }

        let gap = 20.0;
        let avail_w = ui.available_width();
        let avail_h = ui.available_height();
        let left_w = ((avail_w - gap) * 0.49).max(320.0);
        let right_w = (avail_w - gap - left_w).max(320.0);
        let card_h = (avail_h - 32.0).max(300.0);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;

            // ---------------- LEFT COLUMN: Giao diện & Bố cục ----------------
            ui.allocate_ui_with_layout(
                egui::vec2(left_w, avail_h),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_min_width(left_w);
                    ui.set_max_width(left_w);
                    section_title(ui, "Giao diện & Bố cục", pal);
                    ui.add_space(10.0);

                    bankdash_card(
                        ui,
                        "themes_left_v62",
                        pal,
                        card_h,
                        egui::Margin::same(20),
                        |ui| {
                            let inner_w = (left_w - 40.0).max(260.0);
                            ui.set_min_width(inner_w);
                            ui.set_max_width(inner_w);
                            let scroll_h = (card_h - 40.0).max(240.0);
                            egui::ScrollArea::vertical()
                                .id_salt("themes_left_scroll_v62")
                                .max_width(inner_w)
                                .max_height(scroll_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.set_max_width(inner_w);

                                    // 1. Minimal 2x3 Theme Cards with clean 3-dot color triads
                                    ui.label(text_semibold("Bảng màu chủ đề (6 Themes)", 12.6, pal.ink));
                                    ui.add_space(7.0);
                                    let sw_gap = 8.0;
                                    let sw_w = ((inner_w - sw_gap) * 0.5).max(120.0);
                                    for row in 0..3 {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = sw_gap;
                                            for col in 0..2 {
                                                let theme = THEMES[row * 2 + col];
                                                let is_sel = self.cfg.theme == theme.id;
                                                let (rect, resp) = ui.allocate_exact_size(
                                                    egui::vec2(sw_w, 46.0),
                                                    egui::Sense::click(),
                                                );
                                                let id = ui.make_persistent_id(("bd_theme_sw", theme.id));
                                                let h_t = ui.ctx().animate_bool_with_time(id.with("h"), resp.hovered(), 0.13);
                                                let s_t = ui.ctx().animate_bool_with_time(id.with("s"), is_sel, 0.15);
                                                let p = ui.painter();

                                                let fill = if is_sel {
                                                    pal.surface
                                                } else {
                                                    lerp_color(pal.surface_2, pal.nav_pill, h_t * 0.5)
                                                };
                                                let bd = lerp_color(pal.border, pal.accent, s_t.max(h_t * 0.4));
                                                paint_smooth_rect(p, rect, 13.0, fill, Some((1.0 + s_t * 0.6, bd)));

                                                // Clean BankDash 3-dot palette triad
                                                let dy = rect.center().y;
                                                let dots = [
                                                    (rect.min.x + 15.0, theme.bg),
                                                    (rect.min.x + 25.0, theme.surface),
                                                    (rect.min.x + 35.0, theme.accent),
                                                ];
                                                for (dx, dc) in dots {
                                                    p.circle_filled(egui::pos2(dx, dy), 5.8, dc);
                                                    p.circle_stroke(
                                                        egui::pos2(dx, dy),
                                                        5.8,
                                                        egui::Stroke::new(1.0_f32, pal.input_border),
                                                    );
                                                }

                                                p.text(
                                                    egui::pos2(rect.min.x + 48.0, rect.min.y + 16.5),
                                                    egui::Align2::LEFT_CENTER,
                                                    theme.name,
                                                    font_semibold(11.6),
                                                    pal.ink,
                                                );
                                                p.text(
                                                    egui::pos2(rect.min.x + 48.0, rect.min.y + 31.5),
                                                    egui::Align2::LEFT_CENTER,
                                                    if theme.is_light { "Sáng · BankDash" } else { "Tối · Studio" },
                                                    egui::FontId::proportional(9.8),
                                                    pal.ink_2,
                                                );

                                                if is_sel {
                                                    let ck = egui::pos2(rect.max.x - 14.0, rect.center().y);
                                                    p.circle_filled(ck, 7.5, pal.accent);
                                                    paint_icon(p, ck, 8.2, Icon::Check, egui::Color32::WHITE);
                                                }
                                                if resp.hovered() {
                                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                }
                                                if resp.on_hover_text(theme.subtitle).clicked() && self.cfg.theme != theme.id {
                                                    self.cfg.theme = theme.id.to_string();
                                                    ui_changed = true;
                                                    self.show_toast(format!("Đã chọn chủ đề '{}'.", theme.name), false);
                                                }
                                            }
                                        });
                                        ui.add_space(6.0);
                                    }

                                    if bankdash_toggle(
                                        ui,
                                        "bd_sync_pc_theme",
                                        &mut self.cfg.sync_desktop_theme,
                                        "Đồng bộ màu chủ đề iPad lên ứng dụng PC",
                                        None,
                                        pal,
                                    ) {
                                        self.save_cfg();
                                    }

                                    ui.add_space(10.0);
                                    // 2. 3 Clean Miniature 4:3 Layout Wireframe Cards
                                    ui.label(text_semibold("Bố cục màn hình ngang iPad", 12.6, pal.ink));
                                    ui.add_space(7.0);
                                    let l_gap = 8.0;
                                    let l_w = ((inner_w - l_gap * 2.0) / 3.0).max(90.0);
                                    let wf_block = if pal.is_light {
                                        egui::Color32::from_rgb(225, 232, 242)
                                    } else {
                                        pal.surface_2
                                    };
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = l_gap;
                                        for (lid, lname, lsub) in DASH_LAYOUTS {
                                            let sel = self.cfg.dashboard.layout == lid;
                                            let (rect, resp) = ui.allocate_exact_size(
                                                egui::vec2(l_w, 82.0),
                                                egui::Sense::click(),
                                            );
                                            let id = ui.make_persistent_id(("bd_layout", lid));
                                            let h_t = ui.ctx().animate_bool_with_time(id.with("h"), resp.hovered(), 0.13);
                                            let s_t = ui.ctx().animate_bool_with_time(id.with("s"), sel, 0.15);
                                            let p = ui.painter();

                                            let fill = if sel {
                                                pal.surface
                                            } else {
                                                lerp_color(pal.surface_2, pal.nav_pill, h_t * 0.45)
                                            };
                                            let bd = lerp_color(pal.border, pal.accent, s_t.max(h_t * 0.4));
                                            paint_smooth_rect(p, rect, 13.0, fill, Some((1.0 + s_t * 0.6, bd)));

                                            let wf = egui::Rect::from_min_size(
                                                egui::pos2(rect.min.x + 8.0, rect.min.y + 7.0),
                                                egui::vec2(rect.width() - 16.0, 38.0),
                                            );
                                            paint_smooth_rect(p, wf, 6.0, pal.bg, Some((0.8, pal.border)));
                                            let hero_col = if sel { pal.accent } else { darken(wf_block, 0.08) };
                                            match lid {
                                                "media_focus" => {
                                                    paint_smooth_rect(
                                                        p,
                                                        egui::Rect::from_min_size(wf.min + egui::vec2(3.0, 3.0), egui::vec2(wf.width() - 6.0, 22.0)),
                                                        3.5,
                                                        hero_col,
                                                        None,
                                                    );
                                                    paint_smooth_rect(
                                                        p,
                                                        egui::Rect::from_min_size(egui::pos2(wf.min.x + 3.0, wf.min.y + 27.0), egui::vec2(wf.width() - 6.0, 8.0)),
                                                        2.5,
                                                        wf_block,
                                                        None,
                                                    );
                                                }
                                                "command" => {
                                                    let lw = (wf.width() - 8.0) * 0.36;
                                                    paint_smooth_rect(
                                                        p,
                                                        egui::Rect::from_min_size(wf.min + egui::vec2(3.0, 3.0), egui::vec2(lw, 15.0)),
                                                        2.5,
                                                        wf_block,
                                                        None,
                                                    );
                                                    paint_smooth_rect(
                                                        p,
                                                        egui::Rect::from_min_size(egui::pos2(wf.min.x + lw + 5.0, wf.min.y + 3.0), egui::vec2(wf.width() - lw - 8.0, 15.0)),
                                                        2.5,
                                                        hero_col,
                                                        None,
                                                    );
                                                    let kw = (wf.width() - 12.0) / 4.0;
                                                    for r in 0..2 {
                                                        for c in 0..4 {
                                                            paint_smooth_rect(
                                                                p,
                                                                egui::Rect::from_min_size(
                                                                    egui::pos2(wf.min.x + 3.0 + c as f32 * (kw + 2.0), wf.min.y + 20.5 + r as f32 * 8.0),
                                                                    egui::vec2(kw, 6.0),
                                                                ),
                                                                2.0,
                                                                wf_block,
                                                                None,
                                                            );
                                                        }
                                                    }
                                                }
                                                _ => {
                                                    let lw = (wf.width() - 8.0) * 0.40;
                                                    paint_smooth_rect(
                                                        p,
                                                        egui::Rect::from_min_size(wf.min + egui::vec2(3.0, 3.0), egui::vec2(lw, 10.0)),
                                                        2.5,
                                                        wf_block,
                                                        None,
                                                    );
                                                    paint_smooth_rect(
                                                        p,
                                                        egui::Rect::from_min_size(egui::pos2(wf.min.x + 3.0, wf.min.y + 15.0), egui::vec2(lw, 12.0)),
                                                        2.5,
                                                        wf_block,
                                                        None,
                                                    );
                                                    paint_smooth_rect(
                                                        p,
                                                        egui::Rect::from_min_size(egui::pos2(wf.min.x + lw + 5.0, wf.min.y + 3.0), egui::vec2(wf.width() - lw - 8.0, 24.0)),
                                                        3.0,
                                                        hero_col,
                                                        None,
                                                    );
                                                    paint_smooth_rect(
                                                        p,
                                                        egui::Rect::from_min_size(egui::pos2(wf.min.x + 3.0, wf.min.y + 29.0), egui::vec2(wf.width() - 6.0, 6.0)),
                                                        2.0,
                                                        wf_block,
                                                        None,
                                                    );
                                                }
                                            }

                                            p.text(
                                                egui::pos2(rect.center().x, rect.min.y + 56.5),
                                                egui::Align2::CENTER_CENTER,
                                                lname,
                                                font_semibold(11.2),
                                                if sel { pal.ink } else { pal.ink_2 },
                                            );
                                            p.text(
                                                egui::pos2(rect.center().x, rect.min.y + 70.0),
                                                egui::Align2::CENTER_CENTER,
                                                lsub,
                                                egui::FontId::proportional(9.2),
                                                pal.ink_2,
                                            );
                                            if resp.hovered() {
                                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                            }
                                            if resp.clicked() && self.cfg.dashboard.layout != lid {
                                                self.cfg.dashboard.layout = lid.to_string();
                                                ui_changed = true;
                                                self.show_toast(format!("Đã đổi bố cục iPad sang '{}'.", lname), false);
                                            }
                                        }
                                    });

                                    ui.add_space(10.0);
                                    // 3. BankDash Teal Toggles + Clean Clock Pill Bar (ZERO nested dark boxes!)
                                    ui.label(text_semibold("Trình phát Cinema & Đồng hồ", 12.6, pal.ink));
                                    ui.add_space(4.0);
                                    if bankdash_toggle(
                                        ui,
                                        "bd_tgl_media_bg",
                                        &mut self.cfg.dashboard.show_media_backdrop,
                                        "Ảnh nền video tràn viền (Cinema Hero)",
                                        None,
                                        pal,
                                    ) {
                                        ui_changed = true;
                                    }
                                    if bankdash_toggle(
                                        ui,
                                        "bd_tgl_media_tl",
                                        &mut self.cfg.dashboard.show_media_timeline,
                                        "Hiện thanh tiến trình tua chạm & nút ±10s",
                                        None,
                                        pal,
                                    ) {
                                        ui_changed = true;
                                    }
                                    if self.cfg.dashboard.layout != "command"
                                        && bankdash_toggle(
                                            ui,
                                            "bd_tgl_dock",
                                            &mut self.cfg.dashboard.show_quick_dock,
                                            "Hiện thanh Dock âm lượng & 4 phím ghim đáy",
                                            None,
                                            pal,
                                        )
                                    {
                                        ui_changed = true;
                                    }

                                    ui.add_space(6.0);
                                    let mut cur_clk: &str = match self.cfg.dashboard.clock_style.as_str() {
                                        "24h" => "24h",
                                        "12h" => "12h",
                                        _ => "24h_sec",
                                    };
                                    if bankdash_pill_switch(ui, "bd_clock_seg", &CLOCK_STYLES, &mut cur_clk, 32.0, pal) {
                                        self.cfg.dashboard.clock_style = cur_clk.to_string();
                                        ui_changed = true;
                                    }

                                    ui.add_space(10.0);
                                    ui.label(text_semibold("4 phím ghim nhanh trên Dashboard", 12.4, pal.ink));
                                    ui.add_space(6.0);
                                    let combo_w = ((inner_w - 8.0) * 0.5).max(110.0);
                                    for row in 0..2 {
                                        ui.horizontal_top(|ui| {
                                            ui.spacing_mut().item_spacing.x = 8.0;
                                            for col in 0..2 {
                                                let slot = row * 2 + col;
                                                let cur_idx = self.cfg.dashboard.pinned_indices[slot]
                                                    .min(self.cfg.deck_buttons.len().saturating_sub(1));
                                                let cur_lbl = format!(
                                                    "Ô {}: {}",
                                                    slot + 1,
                                                    truncate_chars(&self.cfg.deck_buttons[cur_idx].label, 12)
                                                );
                                                egui::ComboBox::from_id_salt(format!("bd_pin_slot_{}", slot))
                                                    .selected_text(cur_lbl)
                                                    .width(combo_w)
                                                    .show_ui(ui, |ui| {
                                                        for (bi, btn) in self.cfg.deck_buttons.iter().enumerate() {
                                                            let txt = format!("#{} {}", bi + 1, btn.label);
                                                            if ui.selectable_label(cur_idx == bi, txt).clicked() {
                                                                self.cfg.dashboard.pinned_indices[slot] = bi;
                                                                ui_changed = true;
                                                            }
                                                        }
                                                    });
                                            }
                                        });
                                        ui.add_space(5.0);
                                    }
                                });
                        },
                    );
                },
            );

            ui.add_space(gap);

            // ---------------- RIGHT COLUMN: Xem trước iPad 4:3 ----------------
            ui.allocate_ui_with_layout(
                egui::vec2(right_w, avail_h),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_min_width(right_w);
                    ui.set_max_width(right_w);
                    ui.horizontal(|ui| {
                        section_title(ui, "Xem trước iPad 4:3", pal);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.allocate_ui(egui::vec2(174.0, 30.0), |ui| {
                                let pg_items = [(0usize, "Dashboard"), (1usize, "16 Phím")];
                                bankdash_pill_switch(ui, "bd_preview_pg", &pg_items, &mut self.preview_page, 28.0, pal);
                            });
                        });
                    });
                    ui.add_space(8.0);

                    bankdash_card(
                        ui,
                        "themes_right_v62",
                        pal,
                        card_h,
                        egui::Margin::same(20),
                        |ui| {
                            ui.set_width(ui.available_width());
                            let layout_name = DASH_LAYOUTS
                                .iter()
                                .find(|(id, _, _)| *id == self.cfg.dashboard.layout)
                                .map(|(_, n, _)| *n)
                                .unwrap_or("Studio 4:3");

                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(format!("{}  ·  {}", layout_name, mobile_pal.name))
                                        .font(font_semibold(12.2))
                                        .color(pal.ink_2),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(egui::RichText::new("Đồng bộ thời gian thực").size(11.0).color(pal.ink_2));
                                });
                            });

                            ui.add_space(16.0);
                            let tele = self.engine.get_telemetry();
                            let avail_pw = ui.available_width();
                            let max_ph = (card_h - 148.0).max(240.0);
                            let preview_w = avail_pw.min(max_ph * 4.0 / 3.0).max(270.0).min(avail_pw);
                            let preview_h = preview_w * 0.75;

                            let outer_rect = ui
                                .horizontal(|ui| {
                                    let pad_x = ((avail_pw - preview_w) * 0.5).max(0.0);
                                    if pad_x > 0.5 {
                                        ui.add_space(pad_x);
                                    }
                                    let (r, _) = ui.allocate_exact_size(
                                        egui::vec2(preview_w, preview_h),
                                        egui::Sense::hover(),
                                    );
                                    r
                                })
                                .inner;

                            self.paint_ipad_pro_preview(ui, outer_rect, &mobile_pal, &tele, time);

                            ui.add_space(18.0);
                            // Quiet 1-line GSMTC status strip (zero nested box clutter, zero text overlap!)
                            let has_art = self.media_thumb_tex.is_some();
                            let (sep_r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
                            ui.painter().line_segment(
                                [sep_r.min, egui::pos2(sep_r.max.x, sep_r.min.y)],
                                egui::Stroke::new(1.0_f32, pal.grid_line),
                            );
                            ui.add_space(12.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 10.0;
                                let (mr, _) = ui.allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::hover());
                                paint_medallion(
                                    ui.painter(),
                                    mr.center(),
                                    34.0,
                                    Icon::Music,
                                    if has_art { MedallionTone::Mint } else { MedallionTone::Blue },
                                    pal,
                                );
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    ui.label(text_semibold("WinRT GSMTC Cinema Sync", 12.0, pal.ink));
                                    let sub = if has_art {
                                        format!("Đang lấy ảnh nền từ {}", if tele.media.app.is_empty() { "Windows Media" } else { &tele.media.app })
                                    } else {
                                        "Mở YouTube / Spotify trên PC để ảnh nền tự đồng bộ.".to_string()
                                    };
                                    ui.label(egui::RichText::new(sub).size(10.8).color(pal.ink_2));
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    status_pill(
                                        ui,
                                        pal,
                                        if has_art { pal.teal } else { pal.ink_2 },
                                        if has_art { "Live Artwork" } else { "Sẵn sàng" },
                                        has_art,
                                        time,
                                    );
                                });
                            });
                        },
                    );
                },
            );
        });

        if ui_changed {
            self.sync_ui_to_mobile();
        }
    }

    fn paint_ipad_pro_preview(
        &self,
        ui: &egui::Ui,
        outer_rect: egui::Rect,
        mobile_pal: &ThemePalette,
        tele: &crate::telemetry::SystemTelemetry,
        time: f64,
    ) {
        let p = ui.painter();

        // Subtle realistic chassis drop shadow
        paint_smooth_shadow(
            p,
            outer_rect.translate(egui::vec2(0.0, 8.0)),
            20.0,
            16.0,
            if mobile_pal.is_light {
                egui::Color32::from_rgba_unmultiplied(52, 60, 106, 48)
            } else {
                egui::Color32::from_black_alpha(110)
            },
        );

        // Sleek anodized chassis + jet-black glass bezel
        paint_smooth_gradient_rect(
            p,
            outer_rect,
            20.0,
            egui::Color32::from_rgb(44, 48, 58),
            egui::Color32::from_rgb(20, 22, 28),
            None,
            Some((1.0, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 36))),
        );
        let bezel = outer_rect.shrink(2.5);
        paint_smooth_rect(p, bezel, 18.0, egui::Color32::from_rgb(10, 11, 15), None);

        let cam = egui::pos2(bezel.center().x, bezel.min.y + 4.5);
        p.circle_filled(cam, 2.2, egui::Color32::from_rgb(26, 32, 48));
        p.circle_filled(egui::pos2(cam.x - 0.5, cam.y - 0.5), 0.75, egui::Color32::from_rgb(80, 134, 214));

        // Inner 4:3 iPad Screen
        let scr = outer_rect.shrink(11.0);
        paint_smooth_rect(p, scr, 11.0, mobile_pal.bg, None);

        // Top Bar inside iPad preview
        let dot_pulse = (time * 2.2).sin() as f32 * 0.5 + 0.5;
        let dot_c = egui::pos2(scr.min.x + 13.0, scr.min.y + 12.0);
        p.circle_filled(dot_c, 3.0 + dot_pulse * 1.6, with_alpha(mobile_pal.accent, 58));
        p.circle_filled(dot_c, 2.8, mobile_pal.accent);
        p.text(
            egui::pos2(scr.min.x + 21.0, scr.min.y + 12.0),
            egui::Align2::LEFT_CENTER,
            "StreamDesk Studio",
            font_semibold(9.6),
            mobile_pal.ink,
        );
        p.text(
            egui::pos2(scr.max.x - 10.0, scr.min.y + 12.0),
            egui::Align2::RIGHT_CENTER,
            &tele.hostname,
            egui::FontId::monospace(8.4),
            mobile_pal.ink_2,
        );

        let content = egui::Rect::from_min_max(
            egui::pos2(scr.min.x + 8.0, scr.min.y + 24.0),
            egui::pos2(scr.max.x - 8.0, scr.max.y - 14.0),
        );

        let paint_media_hero = |p: &egui::Painter, rect: egui::Rect, compact: bool, wide: bool| {
            let r = 11.0;
            let has_tex = self.cfg.dashboard.show_media_backdrop && self.media_thumb_tex.is_some();

            if let Some(tex) = &self.media_thumb_tex {
                if self.cfg.dashboard.show_media_backdrop {
                    let ts = tex.size_vec2();
                    let tex_ar = (ts.x / ts.y.max(1.0)).max(0.1);
                    let box_ar = (rect.width() / rect.height().max(1.0)).max(0.1);
                    let uv = if tex_ar > box_ar {
                        let keep = box_ar / tex_ar;
                        let m = (1.0 - keep) * 0.5;
                        egui::Rect::from_min_max(egui::pos2(m, 0.0), egui::pos2(1.0 - m, 1.0))
                    } else {
                        let keep = tex_ar / box_ar;
                        let m = (1.0 - keep) * 0.5;
                        egui::Rect::from_min_max(egui::pos2(0.0, m), egui::pos2(1.0, 1.0 - m))
                    };
                    p.image(tex.id(), rect, uv, egui::Color32::WHITE);
                } else {
                    paint_smooth_rect(p, rect, r, mobile_pal.surface, Some((0.8, mobile_pal.border)));
                }
            } else if self.cfg.dashboard.show_media_backdrop {
                paint_smooth_gradient_rect(
                    p,
                    rect,
                    r,
                    lerp_color(egui::Color32::from_rgb(20, 26, 48), mobile_pal.accent, 0.42),
                    egui::Color32::from_rgb(10, 13, 24),
                    Some((
                        egui::pos2(rect.min.x + rect.width() * 0.65, rect.min.y + rect.height() * 0.28),
                        rect.width() * 0.70,
                        mobile_pal.teal,
                        0.32,
                    )),
                    None,
                );
                let cp = p.with_clip_rect(rect.shrink(1.0));
                let ring_c = egui::pos2(rect.max.x - rect.width() * 0.24, rect.min.y + rect.height() * 0.34);
                cp.circle_stroke(ring_c, rect.height() * 0.28, egui::Stroke::new(1.0_f32, with_alpha(egui::Color32::WHITE, 28)));
                cp.circle_stroke(ring_c, rect.height() * 0.44, egui::Stroke::new(1.0_f32, with_alpha(mobile_pal.teal, 42)));
                cp.circle_filled(ring_c, rect.height() * 0.14, with_alpha(mobile_pal.accent, 58));
            } else {
                paint_smooth_rect(p, rect, r, mobile_pal.surface, Some((0.8, mobile_pal.border)));
            }

            let cinema_mode = self.cfg.dashboard.show_media_backdrop;
            if cinema_mode {
                let top_scrim = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), rect.height() * 0.34));
                paint_smooth_gradient_rect(
                    p,
                    top_scrim,
                    0.0,
                    egui::Color32::from_rgba_unmultiplied(6, 9, 16, 128),
                    egui::Color32::from_rgba_unmultiplied(6, 9, 16, 0),
                    None,
                    None,
                );
                let bot_scrim = egui::Rect::from_min_max(
                    egui::pos2(rect.min.x, rect.min.y + rect.height() * 0.34),
                    rect.max,
                );
                paint_smooth_gradient_rect(
                    p,
                    bot_scrim,
                    0.0,
                    egui::Color32::from_rgba_unmultiplied(6, 9, 16, 18),
                    egui::Color32::from_rgba_unmultiplied(6, 9, 16, 238),
                    None,
                    None,
                );
            }
            paint_smooth_rect(
                p,
                rect,
                r,
                egui::Color32::TRANSPARENT,
                Some((
                    1.0,
                    if cinema_mode {
                        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 42)
                    } else {
                        mobile_pal.border
                    },
                )),
            );

            let fg_ink = if cinema_mode { egui::Color32::WHITE } else { mobile_pal.ink };
            let fg_sub = if cinema_mode {
                egui::Color32::from_rgba_unmultiplied(230, 236, 248, 215)
            } else {
                mobile_pal.ink_2
            };
            let pad = 9.0;

            let src_txt = if tele.media.app.is_empty() {
                if has_tex { "YouTube" } else { "Now Playing · Cinema" }
            } else {
                &tele.media.app
            };
            let src_g = ui.fonts(|f| f.layout_no_wrap(src_txt.to_string(), font_semibold(7.8), fg_ink));
            let pill_r = egui::Rect::from_min_size(
                egui::pos2(rect.min.x + pad, rect.min.y + 7.0),
                egui::vec2(src_g.size().x + 16.0, 15.0),
            );
            paint_smooth_rect(
                p,
                pill_r,
                7.5,
                if cinema_mode {
                    egui::Color32::from_rgba_unmultiplied(10, 14, 24, 150)
                } else {
                    mobile_pal.surface_2
                },
                None,
            );
            p.circle_filled(egui::pos2(pill_r.min.x + 7.0, pill_r.center().y), 2.2, mobile_pal.teal);
            p.galley(
                egui::pos2(pill_r.min.x + 12.0, pill_r.center().y - src_g.size().y * 0.5),
                src_g,
                fg_ink,
            );

            let ctrl_h = if compact { 18.0 } else { 22.0 };
            let ctrl_y = rect.max.y - ctrl_h - 7.0;
            let tl_top = if self.cfg.dashboard.show_media_timeline {
                let tl_y = ctrl_y - 8.5;
                let tl_rect = egui::Rect::from_min_size(
                    egui::pos2(rect.min.x + pad, tl_y),
                    egui::vec2(rect.width() - pad * 2.0, 3.2),
                );
                paint_smooth_rect(
                    p,
                    tl_rect,
                    1.6,
                    if cinema_mode { egui::Color32::from_white_alpha(58) } else { mobile_pal.surface_2 },
                    None,
                );
                let frac = if tele.media.dur_secs > 0 {
                    (tele.media.pos_secs as f32 / tele.media.dur_secs as f32).clamp(0.08, 1.0)
                } else {
                    0.44
                };
                paint_smooth_rect(
                    p,
                    egui::Rect::from_min_size(tl_rect.min, egui::vec2(tl_rect.width() * frac, 3.2)),
                    1.6,
                    mobile_pal.teal,
                    None,
                );
                tl_y
            } else {
                ctrl_y
            };

            let max_chars = if wide { 44 } else { 32 };
            let track_title = if tele.media.title.is_empty() {
                "Ảnh nền video tràn viền 4K"
            } else {
                &tele.media.title
            };
            let artist_txt = if tele.media.artist.is_empty() {
                "YouTube · Spotify · Đồng bộ trực tiếp"
            } else {
                &tele.media.artist
            };
            p.text(
                egui::pos2(rect.min.x + pad, tl_top - (if compact { 16.0 } else { 21.0 })),
                egui::Align2::LEFT_CENTER,
                truncate_chars(track_title, max_chars),
                font_bold(if wide { 12.0 } else if compact { 9.5 } else { 10.6 }),
                fg_ink,
            );
            p.text(
                egui::pos2(rect.min.x + pad, tl_top - (if compact { 6.0 } else { 8.5 })),
                egui::Align2::LEFT_CENTER,
                truncate_chars(artist_txt, max_chars + 6),
                egui::FontId::proportional(if wide { 8.5 } else { 7.8 }),
                fg_sub,
            );

            let bw = (rect.width() - pad * 2.0 - 16.0) / 5.0;
            let btns = ["|◀", "-10", if tele.media.status == "playing" { "❚❚" } else { "▶" }, "+10", "▶|"];
            for (bi, bl) in btns.iter().enumerate() {
                let br = egui::Rect::from_min_size(
                    egui::pos2(rect.min.x + pad + bi as f32 * (bw + 4.0), ctrl_y),
                    egui::vec2(bw, ctrl_h),
                );
                let is_mid = bi == 2;
                let fill = if is_mid {
                    mobile_pal.accent
                } else if cinema_mode {
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 32)
                } else {
                    mobile_pal.surface_2
                };
                paint_smooth_rect(p, br, 6.0, fill, None);
                p.text(
                    br.center(),
                    egui::Align2::CENTER_CENTER,
                    *bl,
                    font_semibold(8.2),
                    if is_mid { mobile_pal.accent_ink } else { fg_ink },
                );
            }
        };

        if self.preview_page == 0 {
            let gap = 6.0;
            let layout = self.cfg.dashboard.layout.as_str();
            let metrics = [
                ("CPU", format!("{}%", tele.cpu_percent.max(28)), (tele.cpu_percent.max(28)) as f32 / 100.0, mobile_pal.accent),
                ("RAM", format!("{}%", tele.ram_percent.max(58)), (tele.ram_percent.max(58)) as f32 / 100.0, mobile_pal.teal),
                ("GPU", format!("{}%", tele.gpu_percent.max(18)), (tele.gpu_percent.max(18)) as f32 / 100.0, mobile_pal.warn),
                (
                    "PIN",
                    tele.battery_percent.map(|b| format!("{}%", b)).unwrap_or_else(|| "AC".to_string()),
                    tele.battery_percent.unwrap_or(100) as f32 / 100.0,
                    mobile_pal.teal,
                ),
            ];

            if layout == "media_focus" {
                let dock_h = if self.cfg.dashboard.show_quick_dock { 26.0 } else { 0.0 };
                let tele_h = 44.0;
                let media_h = content.height() - tele_h - dock_h - gap * (if dock_h > 0.0 { 2.0 } else { 1.0 });
                let media_rect = egui::Rect::from_min_size(content.min, egui::vec2(content.width(), media_h.max(96.0)));
                paint_media_hero(p, media_rect, false, true);

                let tele_rect = egui::Rect::from_min_size(
                    egui::pos2(content.min.x, media_rect.max.y + gap),
                    egui::vec2(content.width(), tele_h),
                );
                paint_smooth_rect(p, tele_rect, 9.0, mobile_pal.surface, Some((0.8, mobile_pal.border)));
                let tw = (tele_rect.width() - 25.0) / 4.0;
                for (mi, (ml, mv, mf, mc)) in metrics.iter().enumerate() {
                    let tr = egui::Rect::from_min_size(
                        egui::pos2(tele_rect.min.x + 5.0 + mi as f32 * (tw + 5.0), tele_rect.min.y + 5.0),
                        egui::vec2(tw, tele_h - 10.0),
                    );
                    paint_smooth_rect(p, tr, 6.0, mobile_pal.surface_2, None);
                    p.text(egui::pos2(tr.min.x + 5.0, tr.min.y + 4.0), egui::Align2::LEFT_TOP, *ml, egui::FontId::proportional(7.3), mobile_pal.ink_2);
                    p.text(egui::pos2(tr.min.x + 5.0, tr.min.y + 13.0), egui::Align2::LEFT_TOP, mv, font_bold(9.8), mobile_pal.ink);
                    paint_smooth_rect(
                        p,
                        egui::Rect::from_min_size(egui::pos2(tr.min.x + 5.0, tr.max.y - 5.5), egui::vec2((tr.width() - 10.0) * mf.clamp(0.12, 1.0), 2.8)),
                        1.4,
                        *mc,
                        None,
                    );
                }
                if dock_h > 0.0 {
                    self.paint_ipad_dock(p, egui::Rect::from_min_max(egui::pos2(content.min.x, tele_rect.max.y + gap), content.max), mobile_pal);
                }
            } else if layout == "command" {
                let top_h = (content.height() - gap) * 0.50;
                let left_w = (content.width() - gap) * 0.37;
                let clock_rect = egui::Rect::from_min_size(content.min, egui::vec2(left_w, top_h));
                let media_rect = egui::Rect::from_min_size(
                    egui::pos2(content.min.x + left_w + gap, content.min.y),
                    egui::vec2(content.width() - left_w - gap, top_h),
                );
                self.paint_ipad_clock_card(p, clock_rect, mobile_pal);
                paint_media_hero(p, media_rect, true, false);

                let grid_rect = egui::Rect::from_min_max(egui::pos2(content.min.x, content.min.y + top_h + gap), content.max);
                paint_smooth_rect(p, grid_rect, 9.0, mobile_pal.surface, Some((0.8, mobile_pal.border)));
                let inner = grid_rect.shrink(5.0);
                let kw = (inner.width() - 12.0) / 4.0;
                let kh = (inner.height() - 4.0) / 2.0;
                for r in 0..2 {
                    for c in 0..4 {
                        let idx = r * 4 + c;
                        let btn = &self.cfg.deck_buttons[idx.min(self.cfg.deck_buttons.len().saturating_sub(1))];
                        let kr = egui::Rect::from_min_size(
                            egui::pos2(inner.min.x + c as f32 * (kw + 4.0), inner.min.y + r as f32 * (kh + 4.0)),
                            egui::vec2(kw, kh),
                        );
                        paint_smooth_rect(p, kr, 7.0, mobile_pal.surface_2, None);
                        let tone = MedallionTone::from_accent(&btn.accent);
                        let (mbg, mfg) = tone.colors(mobile_pal);
                        p.circle_filled(egui::pos2(kr.center().x, kr.min.y + 11.0), 5.0, mbg);
                        p.circle_filled(egui::pos2(kr.center().x, kr.min.y + 11.0), 2.3, mfg);
                        p.text(egui::pos2(kr.center().x, kr.max.y - 9.0), egui::Align2::CENTER_CENTER, truncate_chars(&btn.label, 8), font_semibold(7.8), mobile_pal.ink);
                    }
                }
            } else {
                let dock_h = if self.cfg.dashboard.show_quick_dock { 26.0 } else { 0.0 };
                let main_h = content.height() - dock_h - if dock_h > 0.0 { gap } else { 0.0 };
                let left_w = (content.width() - gap) * 0.40;
                let clock_h = main_h * 0.42;

                let clock_rect = egui::Rect::from_min_size(content.min, egui::vec2(left_w, clock_h));
                let tele_rect = egui::Rect::from_min_size(
                    egui::pos2(content.min.x, content.min.y + clock_h + gap),
                    egui::vec2(left_w, main_h - clock_h - gap),
                );
                let media_rect = egui::Rect::from_min_size(
                    egui::pos2(content.min.x + left_w + gap, content.min.y),
                    egui::vec2(content.width() - left_w - gap, main_h),
                );

                self.paint_ipad_clock_card(p, clock_rect, mobile_pal);
                paint_smooth_rect(p, tele_rect, 10.0, mobile_pal.surface, Some((0.8, mobile_pal.border)));
                let ti = tele_rect.shrink(5.0);
                let tw = (ti.width() - 4.0) * 0.5;
                let th = (ti.height() - 4.0) * 0.5;
                for (mi, (ml, mv, mf, mc)) in metrics.iter().enumerate() {
                    let r = mi / 2;
                    let c = mi % 2;
                    let cell = egui::Rect::from_min_size(
                        egui::pos2(ti.min.x + c as f32 * (tw + 4.0), ti.min.y + r as f32 * (th + 4.0)),
                        egui::vec2(tw, th),
                    );
                    paint_smooth_rect(p, cell, 6.0, mobile_pal.surface_2, None);
                    p.text(egui::pos2(cell.min.x + 5.0, cell.min.y + 4.0), egui::Align2::LEFT_TOP, *ml, egui::FontId::proportional(7.2), mobile_pal.ink_2);
                    p.text(egui::pos2(cell.min.x + 5.0, cell.min.y + 14.0), egui::Align2::LEFT_TOP, mv, font_bold(10.0), mobile_pal.ink);
                    paint_smooth_rect(
                        p,
                        egui::Rect::from_min_size(egui::pos2(cell.min.x + 5.0, cell.max.y - 5.5), egui::vec2((cell.width() - 10.0) * mf.clamp(0.12, 1.0), 2.8)),
                        1.4,
                        *mc,
                        None,
                    );
                }

                paint_media_hero(p, media_rect, false, false);
                if dock_h > 0.0 {
                    self.paint_ipad_dock(
                        p,
                        egui::Rect::from_min_max(egui::pos2(content.min.x, content.min.y + main_h + gap), content.max),
                        mobile_pal,
                    );
                }
            }
        } else {
            paint_smooth_rect(p, content, 10.0, mobile_pal.surface, Some((0.8, mobile_pal.border)));
            let inner = content.shrink(6.0);
            let cell_w = (inner.width() - 15.0) / 4.0;
            let cell_h = (inner.height() - 15.0) / 4.0;
            for r in 0..4 {
                for c in 0..4 {
                    let idx = r * 4 + c;
                    let btn = &self.cfg.deck_buttons[idx.min(self.cfg.deck_buttons.len().saturating_sub(1))];
                    let cr = egui::Rect::from_min_size(
                        egui::pos2(inner.min.x + c as f32 * (cell_w + 5.0), inner.min.y + r as f32 * (cell_h + 5.0)),
                        egui::vec2(cell_w, cell_h),
                    );
                    paint_smooth_rect(p, cr, 8.0, mobile_pal.surface_2, None);
                    let tone = MedallionTone::from_accent(&btn.accent);
                    let (mbg, mfg) = tone.colors(mobile_pal);
                    p.circle_filled(egui::pos2(cr.center().x, cr.min.y + 14.0), 7.5, mbg);
                    p.circle_filled(egui::pos2(cr.center().x, cr.min.y + 14.0), 3.0, mfg);
                    p.text(
                        egui::pos2(cr.center().x, cr.max.y - 10.0),
                        egui::Align2::CENTER_CENTER,
                        truncate_chars(&btn.label, 9),
                        font_semibold(8.0),
                        mobile_pal.ink,
                    );
                }
            }
        }

        let dot_y = scr.max.y - 7.0;
        let cx = scr.center().x;
        paint_smooth_rect(
            p,
            egui::Rect::from_center_size(
                egui::pos2(cx - 10.0, dot_y),
                egui::vec2(if self.preview_page == 0 { 16.0 } else { 5.0 }, 3.2),
            ),
            1.6,
            if self.preview_page == 0 { mobile_pal.accent } else { mobile_pal.border },
            None,
        );
        paint_smooth_rect(
            p,
            egui::Rect::from_center_size(
                egui::pos2(cx + 10.0, dot_y),
                egui::vec2(if self.preview_page == 1 { 16.0 } else { 5.0 }, 3.2),
            ),
            1.6,
            if self.preview_page == 1 { mobile_pal.accent } else { mobile_pal.border },
            None,
        );

        if !mobile_pal.is_light {
            let sheen_r = egui::Rect::from_min_size(scr.min, egui::vec2(scr.width(), scr.height() * 0.14));
            p.with_clip_rect(scr).add(egui::Shape::mesh(crate::ui_theme::smooth_rounded_mesh(
                sheen_r,
                11.0,
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 10),
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 0),
                None,
                None,
                p.pixels_per_point(),
            )));
        }
    }

    fn paint_ipad_clock_card(&self, p: &egui::Painter, rect: egui::Rect, mobile_pal: &ThemePalette) {
        paint_smooth_rect(p, rect, 10.0, mobile_pal.surface, Some((0.8, mobile_pal.border)));
        let clk_str = match self.cfg.dashboard.clock_style.as_str() {
            "24h" => "21:48",
            "12h" => "09:48 PM",
            _ => "21:48:32",
        };
        p.text(
            egui::pos2(rect.min.x + 9.0, rect.center().y - 6.0),
            egui::Align2::LEFT_CENTER,
            clk_str,
            font_bold(if self.cfg.dashboard.clock_style == "24h" { 16.5 } else { 14.0 }),
            mobile_pal.ink,
        );
        p.text(
            egui::pos2(rect.min.x + 9.0, rect.center().y + 11.0),
            egui::Align2::LEFT_CENTER,
            "Thứ Sáu · Studio Ready",
            egui::FontId::proportional(7.6),
            mobile_pal.ink_2,
        );
    }

    fn paint_ipad_dock(&self, p: &egui::Painter, rect: egui::Rect, mobile_pal: &ThemePalette) {
        paint_smooth_rect(p, rect, 8.0, mobile_pal.surface, Some((0.8, mobile_pal.border)));
        let pin_labels: Vec<String> = self
            .cfg
            .dashboard
            .pinned_indices
            .iter()
            .take(4)
            .map(|&i| truncate_chars(&self.cfg.deck_buttons[i.min(15)].label, 8))
            .collect();
        p.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            format!("Âm lượng  ·  {}", pin_labels.join("  ·  ")),
            font_semibold(8.0),
            mobile_pal.ink_2,
        );
    }

}
