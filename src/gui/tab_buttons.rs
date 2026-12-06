use super::{truncate_chars, StreamDeskGui};
use crate::config::{default_deck_buttons, default_macro_page_buttons, DeckPage, SavedWebsite};
use crate::ui_theme::{accent_color, bankdash_btn, bankdash_card, bankdash_underline_tabs, font_semibold, lerp_color, paint_icon, paint_medallion, paint_smooth_rect, paint_smooth_shadow, section_title, text_semibold, BtnKind, Icon, MedallionTone, ThemePalette};
use eframe::egui;

const ACTION_PRESETS: [(&str, &str); 23] = [
    ("vol_mute", "Tắt / Mở tiếng (Mute)"),
    ("mic_mute", "Tắt / Mở Micro"),
    ("vol_down", "Giảm âm lượng"),
    ("vol_up", "Tăng âm lượng"),
    ("play_pause", "Phát / Tạm dừng nhạc"),
    ("prev_track", "Quay lại bài trước"),
    ("next_track", "Chuyển bài tiếp theo"),
    ("screenshot", "Chụp vùng màn hình (Win+Shift+S)"),
    ("task_view", "Xem đa nhiệm (Win+Tab)"),
    ("show_desktop", "Hiện Desktop (Win+D)"),
    ("alt_tab", "Đổi cửa sổ (Alt+Tab)"),
    ("desk_left", "Desktop ảo bên trái"),
    ("desk_right", "Desktop ảo bên phải"),
    ("copy", "Sao chép (Ctrl+C)"),
    ("paste", "Dán (Ctrl+V)"),
    ("undo", "Hoàn tác (Ctrl+Z)"),
    ("redo", "Làm lại (Ctrl+Y)"),
    ("save", "Lưu nhanh (Ctrl+S)"),
    ("select_all", "Chọn tất cả (Ctrl+A)"),
    ("vdd:toggle", "Bật / Tắt Màn 3 ảo (VDD)"),
    ("lock_pc", "Khóa máy tính (Win+L)"),
    ("open_taskmgr", "Mở Task Manager"),
    ("switch_monitor_tab", "Chuyển iPad về Màn hình phụ"),
];

const ICON_OPTIONS: [(&str, &str); 30] = [
    ("browser", "Web / Trình duyệt"),
    ("youtube", "YouTube / Video"),
    ("sparkle", "AI / ChatGPT / Gemini"),
    ("code", "Code / GitHub"),
    ("mail", "Email / Gmail"),
    ("chat", "Nhắn tin / Zalo"),
    ("music", "Âm nhạc / Spotify"),
    ("book", "Ghi chú / Notion"),
    ("mute", "Tắt loa"),
    ("mic_mute", "Tắt Micro"),
    ("vol_down", "Loa nhỏ"),
    ("vol_up", "Loa lớn"),
    ("play", "Phát nhạc"),
    ("prev", "Bài trước"),
    ("next", "Bài tiếp"),
    ("camera", "Máy ảnh"),
    ("grid", "Lưới ứng dụng"),
    ("monitor", "Màn hình"),
    ("switch", "Đổi cửa sổ"),
    ("arrow_left", "Mũi tên trái"),
    ("arrow_right", "Mũi tên phải"),
    ("copy", "Sao chép"),
    ("paste", "Dán"),
    ("undo", "Hoàn tác"),
    ("redo", "Làm lại"),
    ("save", "Lưu tệp"),
    ("folder", "Thư mục / Drive"),
    ("terminal", "Dòng lệnh"),
    ("lock", "Khóa máy"),
    ("star", "Ngôi sao"),
];

const APP_PRESETS: [(&str, &str, &str, &str); 9] = [
    ("Chrome", "chrome.exe", "browser", "media"),
    ("Edge", "msedge.exe", "browser", "media"),
    ("VS Code", "code", "code", "sys"),
    ("Spotify", "spotify:", "music", "audio"),
    ("Explorer", "explorer.exe", "folder", "edit"),
    ("Notepad", "notepad.exe", "book", "neutral"),
    ("Calculator", "calc.exe", "grid", "neutral"),
    ("Terminal", "wt.exe", "terminal", "neutral"),
    ("Cài đặt", "ms-settings:", "star", "sys"),
];

const ACCENT_OPTIONS: [(&str, &str); 6] = [
    ("audio", "Ngọc"),
    ("media", "Xanh dương"),
    ("sys", "Tím"),
    ("edit", "Vàng cam"),
    ("rose", "Hồng"),
    ("neutral", "Chủ đề"),
];


impl StreamDeskGui {
    // =========================================================================
    // TAB 3: BÀN PHÍM DECK (Airy Pastel Medallion 4x4 Grid + Clean Inspector)
    // =========================================================================

    pub(super) fn render_buttons_tab(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        let mut changed = false;
        self.cfg.normalize_deck_pages();
        let page_idx = self
            .selected_deck_page
            .min(self.cfg.deck_pages.len().saturating_sub(1));
        self.selected_deck_page = page_idx;
        let idx = self
            .selected_btn_idx
            .min(self.cfg.deck_pages[page_idx].buttons.len().saturating_sub(1));

        let gap = 20.0;
        let avail_w = ui.available_width();
        let avail_h = ui.available_height();
        let left_w = ((avail_w - gap) * 0.54).max(360.0);
        let right_w = (avail_w - gap - left_w).max(310.0);
        let card_h = (avail_h - 32.0).max(300.0);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;

            // ---------------- LEFT COLUMN: Bàn phím 4×4 ----------------
            ui.allocate_ui_with_layout(
                egui::vec2(left_w, avail_h),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_min_width(left_w);
                    ui.set_max_width(left_w);
                    ui.horizontal(|ui| {
                        section_title(ui, "Bàn phím 4×4", pal);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if bankdash_btn(
                                ui,
                                "bd_reset_deck",
                                Some(Icon::Refresh),
                                "Mặc định",
                                BtnKind::Secondary,
                                egui::vec2(0.0, 28.0),
                                pal,
                            )
                            .clicked()
                            {
                                if page_idx == 1 {
                                    self.cfg.deck_pages[page_idx].buttons = default_macro_page_buttons();
                                } else {
                                    self.cfg.deck_pages[page_idx].buttons = default_deck_buttons();
                                }
                                if page_idx == 0 {
                                    self.cfg.deck_buttons = self.cfg.deck_pages[0].buttons.clone();
                                }
                                changed = true;
                                self.show_toast(
                                    format!("Đã khôi phục '{}' về mặc định.", self.cfg.deck_pages[page_idx].name),
                                    false,
                                );
                            }
                        });
                    });
                    ui.add_space(8.0);

                    bankdash_card(
                        ui,
                        "buttons_left_v62",
                        pal,
                        card_h,
                        egui::Margin::same(18),
                        |ui| {
                            let inner_w = (left_w - 36.0).max(280.0);
                            ui.set_min_width(inner_w);
                            ui.set_max_width(inner_w);
                            let scroll_h = (card_h - 36.0).max(240.0);
                            egui::ScrollArea::vertical()
                                .id_salt("buttons_left_scroll_v62")
                                .max_width(inner_w)
                                .max_height(scroll_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.set_max_width(inner_w);

                                    // Clean Page Switcher Pills
                                    let mut switch_to_page: Option<usize> = None;
                                    let mut add_page_clicked = false;
                                    let mut remove_cur_page = false;
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                                        for (pi, pg) in self.cfg.deck_pages.iter().enumerate() {
                                            let active = pi == page_idx;
                                            if bankdash_btn(
                                                ui,
                                                &format!("bd_pg_{}", pi),
                                                None,
                                                &format!("{}. {}", pi + 1, truncate_chars(&pg.name, 24)),
                                                if active { BtnKind::Primary } else { BtnKind::Secondary },
                                                egui::vec2(0.0, 28.0),
                                                pal,
                                            )
                                            .clicked()
                                                && !active
                                            {
                                                switch_to_page = Some(pi);
                                            }
                                        }
                                        if self.cfg.deck_pages.len() < 8
                                            && bankdash_btn(
                                                ui,
                                                "bd_add_pg",
                                                Some(Icon::Plus),
                                                "Thêm",
                                                BtnKind::Ghost,
                                                egui::vec2(0.0, 28.0),
                                                pal,
                                            )
                                            .clicked()
                                        {
                                            add_page_clicked = true;
                                        }
                                    });

                                    ui.add_space(8.0);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;
                                        ui.label(egui::RichText::new("Tên trang:").size(11.4).color(pal.ink_2));
                                        let name_w = (inner_w - 76.0 - if self.cfg.deck_pages.len() > 1 { 98.0 } else { 0.0 }).max(110.0);
                                        if ui
                                            .add(
                                                egui::TextEdit::singleline(&mut self.cfg.deck_pages[page_idx].name)
                                                    .margin(egui::Margin::symmetric(10, 5))
                                                    .desired_width(name_w),
                                            )
                                            .changed()
                                        {
                                            changed = true;
                                        }
                                        if self.cfg.deck_pages.len() > 1 {
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                if bankdash_btn(
                                                    ui,
                                                    "bd_del_pg",
                                                    Some(Icon::Trash),
                                                    "Xóa trang",
                                                    BtnKind::DangerSoft,
                                                    egui::vec2(0.0, 26.0),
                                                    pal,
                                                )
                                                .clicked()
                                                {
                                                    remove_cur_page = true;
                                                }
                                            });
                                        }
                                    });

                                    if let Some(pi) = switch_to_page {
                                        self.selected_deck_page = pi;
                                        let act = self.cfg.deck_pages[pi].buttons[idx].action.clone();
                                        self.btn_editor_mode = detect_action_mode(&act);
                                    }
                                    if add_page_clicked {
                                        let next_num = self.cfg.deck_pages.len() + 1;
                                        self.cfg.deck_pages.push(DeckPage {
                                            name: format!("Trang {}", next_num),
                                            buttons: default_macro_page_buttons(),
                                        });
                                        self.selected_deck_page = self.cfg.deck_pages.len() - 1;
                                        changed = true;
                                    }
                                    if remove_cur_page && self.cfg.deck_pages.len() > 1 {
                                        self.cfg.deck_pages.remove(page_idx);
                                        self.selected_deck_page = page_idx.saturating_sub(1);
                                        self.cfg.deck_buttons = self.cfg.deck_pages[0].buttons.clone();
                                        changed = true;
                                    }
                                    let page_idx = self
                                        .selected_deck_page
                                        .min(self.cfg.deck_pages.len().saturating_sub(1));

                                    ui.add_space(12.0);
                                    // Airy BankDash 4x4 Keycap Grid with Pastel Circular Icon Medallions
                                    let kgap = 10.0;
                                    let cell_w = ((inner_w - kgap * 3.0) / 4.0).max(74.0);
                                    let cell_h = ((card_h - 266.0) / 4.0).clamp(68.0, 86.0);
                                    let label_chars = ((cell_w - 14.0) / 6.6).clamp(9.0, 18.0) as usize;
                                    let sub_chars = ((cell_w - 14.0) / 5.7).clamp(11.0, 22.0) as usize;

                                    for row in 0..4 {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = kgap;
                                            for col in 0..4 {
                                                let i = row * 4 + col;
                                                let btn = &self.cfg.deck_pages[page_idx].buttons[i];
                                                let is_sel = self.selected_btn_idx == i;
                                                let tone = MedallionTone::from_accent(&btn.accent);
                                                let ic = map_deck_icon(&btn.icon);
                                                let is_web = is_web_action(&btn.action);
                                                let is_app = !is_web && btn.action.starts_with("open:");
                                                let is_macro = btn.action.starts_with("macro:") || btn.action.starts_with("text:");

                                                let (rect, resp) = ui.allocate_exact_size(
                                                    egui::vec2(cell_w, cell_h),
                                                    egui::Sense::click(),
                                                );
                                                let kid = ui.make_persistent_id(("bd_keycap", page_idx, i));
                                                let h_t = ui.ctx().animate_bool_with_time(kid.with("h"), resp.hovered(), 0.12);
                                                let s_t = ui.ctx().animate_bool_with_time(kid.with("s"), is_sel, 0.15);
                                                let draw_r = rect.translate(egui::vec2(0.0, -h_t * 1.2));
                                                let p = ui.painter();

                                                if s_t > 0.05 && pal.is_light {
                                                    paint_smooth_shadow(
                                                        p,
                                                        draw_r.translate(egui::vec2(0.0, 4.0)),
                                                        16.0,
                                                        10.0,
                                                        egui::Color32::from_rgba_unmultiplied(45, 96, 255, (s_t * 32.0) as u8),
                                                    );
                                                }
                                                let tile_fill = if is_sel {
                                                    pal.surface
                                                } else {
                                                    lerp_color(pal.surface_2, pal.nav_pill, h_t * 0.55)
                                                };
                                                let bd_col = if is_sel {
                                                    pal.accent
                                                } else if h_t > 0.05 {
                                                    lerp_color(pal.border, pal.accent, h_t * 0.45)
                                                } else {
                                                    pal.border
                                                };
                                                paint_smooth_rect(
                                                    p,
                                                    draw_r,
                                                    16.0,
                                                    tile_fill,
                                                    Some((1.0 + s_t * 0.7, bd_col)),
                                                );

                                                // Subtle index/type micro-badge top-right
                                                let badge = if is_web {
                                                    "WEB".to_string()
                                                } else if is_app {
                                                    "APP".to_string()
                                                } else if is_macro {
                                                    "MCR".to_string()
                                                } else {
                                                    format!("{:02}", i + 1)
                                                };
                                                p.text(
                                                    egui::pos2(draw_r.max.x - 9.0, draw_r.min.y + 11.0),
                                                    egui::Align2::RIGHT_CENTER,
                                                    badge,
                                                    egui::FontId::monospace(8.5),
                                                    if is_web || is_macro { pal.accent } else { pal.ink_2 },
                                                );

                                                // Signature BankDash Pastel Circular Icon Medallion (28px)
                                                let med_c = egui::pos2(draw_r.min.x + 22.0, draw_r.min.y + 21.0);
                                                paint_medallion(p, med_c, 28.0, ic, tone, pal);

                                                // Crisp Navy Title + Steel Subtitle
                                                p.text(
                                                    egui::pos2(draw_r.min.x + 11.0, draw_r.max.y - 25.0),
                                                    egui::Align2::LEFT_CENTER,
                                                    truncate_chars(&btn.label, label_chars),
                                                    font_semibold(11.6),
                                                    pal.ink,
                                                );
                                                p.text(
                                                    egui::pos2(draw_r.min.x + 11.0, draw_r.max.y - 11.0),
                                                    egui::Align2::LEFT_CENTER,
                                                    truncate_chars(&btn.sub, sub_chars),
                                                    egui::FontId::proportional(9.0),
                                                    pal.ink_2,
                                                );

                                                if resp.hovered() {
                                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                }
                                                if resp.clicked() {
                                                    self.selected_btn_idx = i;
                                                    self.btn_editor_mode = detect_action_mode(&self.cfg.deck_pages[page_idx].buttons[i].action);
                                                }
                                            }
                                        });
                                        if row < 3 {
                                            ui.add_space(kgap);
                                        }
                                    }

                                    ui.add_space(14.0);
                                    ui.label(text_semibold(
                                        format!("Trang web hay bật (chạm để gán vào phím #{})", idx + 1),
                                        11.8,
                                        pal.ink,
                                    ));
                                    ui.add_space(6.0);

                                    let mut assign_site: Option<SavedWebsite> = None;
                                    let mut remove_site_idx: Option<usize> = None;
                                    let chip_gap = 6.0;
                                    let max_row_w = (inner_w - 2.0).max(220.0);
                                    let site_meta: Vec<(usize, f32)> = self
                                        .cfg
                                        .saved_websites
                                        .iter()
                                        .enumerate()
                                        .map(|(si, s)| {
                                            let g = ui.fonts(|f| {
                                                f.layout_no_wrap(s.name.clone(), font_semibold(11.0), pal.ink)
                                            });
                                            (si, (g.size().x + 38.0).min(max_row_w))
                                        })
                                        .collect();

                                    let mut rows: Vec<Vec<(usize, f32)>> = Vec::new();
                                    let mut cur_row: Vec<(usize, f32)> = Vec::new();
                                    let mut cur_w = 0.0_f32;
                                    for (si, cw) in site_meta {
                                        let need = if cur_row.is_empty() { cw } else { chip_gap + cw };
                                        if !cur_row.is_empty() && cur_w + need > max_row_w {
                                            rows.push(cur_row);
                                            cur_row = vec![(si, cw)];
                                            cur_w = cw;
                                        } else {
                                            cur_row.push((si, cw));
                                            cur_w += need;
                                        }
                                    }
                                    if !cur_row.is_empty() {
                                        rows.push(cur_row);
                                    }

                                    for row_items in rows {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = chip_gap;
                                            for (si, cw) in row_items {
                                                let site = &self.cfg.saved_websites[si];
                                                let ac = accent_color(&site.accent, pal);
                                                let (rect, _) = ui.allocate_exact_size(egui::vec2(cw, 26.0), egui::Sense::hover());
                                                let del_r = egui::Rect::from_min_max(egui::pos2(rect.max.x - 19.0, rect.min.y), rect.max);
                                                let main_r = egui::Rect::from_min_max(rect.min, egui::pos2(del_r.min.x, rect.max.y));
                                                let main_resp = ui.interact(main_r, ui.make_persistent_id(("bd_site_m", si)), egui::Sense::click());
                                                let del_resp = ui.interact(del_r, ui.make_persistent_id(("bd_site_d", si)), egui::Sense::click());
                                                let hov = main_resp.hovered() || del_resp.hovered();
                                                let p = ui.painter();
                                                paint_smooth_rect(
                                                    p,
                                                    rect,
                                                    13.0,
                                                    if hov { pal.nav_pill } else { pal.surface_2 },
                                                    Some((1.0, if main_resp.hovered() { pal.accent } else { pal.border })),
                                                );
                                                p.circle_filled(egui::pos2(rect.min.x + 10.0, rect.center().y), 3.2, ac);
                                                p.text(egui::pos2(rect.min.x + 18.0, rect.center().y), egui::Align2::LEFT_CENTER, &site.name, font_semibold(11.0), pal.ink);
                                                p.text(del_r.center(), egui::Align2::CENTER_CENTER, "×", font_semibold(11.2), if del_resp.hovered() { pal.danger } else { pal.ink_2 });
                                                if hov {
                                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                }
                                                if main_resp.on_hover_text(format!("Gán {} vào phím #{}", site.url, idx + 1)).clicked() {
                                                    assign_site = Some(site.clone());
                                                }
                                                if del_resp.on_hover_text("Xóa khỏi danh sách web").clicked() {
                                                    remove_site_idx = Some(si);
                                                }
                                            }
                                        });
                                        ui.add_space(5.0);
                                    }

                                    if let Some(site) = assign_site {
                                        let b = &mut self.cfg.deck_pages[page_idx].buttons[idx];
                                        b.label = site.name.clone();
                                        b.sub = short_domain(&site.url);
                                        b.icon = site.icon.clone();
                                        b.accent = site.accent.clone();
                                        b.action = format!("open:{}", normalize_url(&site.url));
                                        if page_idx == 0 {
                                            self.cfg.deck_buttons = self.cfg.deck_pages[0].buttons.clone();
                                        }
                                        self.btn_editor_mode = 0;
                                        changed = true;
                                        self.show_toast(format!("Đã gán '{}' vào phím #{}.", site.name, idx + 1), false);
                                    }
                                    if let Some(ri) = remove_site_idx {
                                        if ri < self.cfg.saved_websites.len() {
                                            let removed = self.cfg.saved_websites.remove(ri);
                                            self.save_cfg();
                                            self.show_toast(format!("Đã xóa '{}' khỏi danh sách web.", removed.name), false);
                                        }
                                    }

                                    ui.add_space(6.0);
                                    let mut add_web_clicked = false;
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        let name_w = (inner_w * 0.28).clamp(92.0, 142.0);
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.new_web_name)
                                                .hint_text("Tên web (vd: Shopee)")
                                                .margin(egui::Margin::symmetric(10, 5))
                                                .desired_width(name_w),
                                        );
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            if bankdash_btn(
                                                ui,
                                                "bd_add_web",
                                                Some(Icon::Plus),
                                                "Lưu & Gán",
                                                BtnKind::Primary,
                                                egui::vec2(98.0, 28.0),
                                                pal,
                                            )
                                            .clicked()
                                            {
                                                add_web_clicked = true;
                                            }
                                            ui.add(
                                                egui::TextEdit::singleline(&mut self.new_web_url)
                                                    .hint_text("Link (vd: shopee.vn)")
                                                    .margin(egui::Margin::symmetric(10, 5))
                                                    .desired_width(ui.available_width().max(80.0)),
                                            );
                                        });
                                    });
                                    if add_web_clicked {
                                        let url_clean = normalize_url(&self.new_web_url);
                                        if !url_clean.is_empty() {
                                            let label_clean = if self.new_web_name.trim().is_empty() {
                                                short_domain(&url_clean)
                                            } else {
                                                self.new_web_name.trim().to_string()
                                            };
                                            let (guess_icon, guess_accent) = guess_web_style(&url_clean);
                                            let entry = SavedWebsite {
                                                name: label_clean.clone(),
                                                url: url_clean.clone(),
                                                icon: guess_icon.to_string(),
                                                accent: guess_accent.to_string(),
                                            };
                                            if !self.cfg.saved_websites.iter().any(|w| w.url.eq_ignore_ascii_case(&url_clean)) {
                                                self.cfg.saved_websites.push(entry.clone());
                                            }
                                            let b = &mut self.cfg.deck_pages[page_idx].buttons[idx];
                                            b.label = entry.name.clone();
                                            b.sub = short_domain(&url_clean);
                                            b.icon = entry.icon;
                                            b.accent = entry.accent;
                                            b.action = format!("open:{}", url_clean);
                                            if page_idx == 0 {
                                                self.cfg.deck_buttons = self.cfg.deck_pages[0].buttons.clone();
                                            }
                                            self.btn_editor_mode = 0;
                                            self.new_web_name.clear();
                                            self.new_web_url.clear();
                                            changed = true;
                                            self.show_toast(format!("Đã lưu '{}' và gán vào phím #{}!", label_clean, idx + 1), false);
                                        }
                                    }
                                });
                        },
                    );
                },
            );

            ui.add_space(gap);

            // ---------------- RIGHT COLUMN: Chỉnh sửa phím #N ----------------
            let page_idx = self
                .selected_deck_page
                .min(self.cfg.deck_pages.len().saturating_sub(1));
            ui.allocate_ui_with_layout(
                egui::vec2(right_w, avail_h),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_min_width(right_w);
                    ui.set_max_width(right_w);
                    let cur_act = self.cfg.deck_pages[page_idx].buttons[idx].action.clone();
                    ui.horizontal(|ui| {
                        section_title(ui, &format!("Chỉnh sửa phím #{}", idx + 1), pal);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if !cur_act.is_empty()
                                && cur_act != "switch_monitor_tab"
                                && bankdash_btn(
                                    ui,
                                    "bd_test_deck",
                                    Some(Icon::Play),
                                    "Thử ngay",
                                    BtnKind::Primary,
                                    egui::vec2(0.0, 28.0),
                                    pal,
                                )
                                .clicked()
                            {
                                self.engine.enqueue_deck(cur_act.clone());
                                self.show_toast(format!("Đã gửi lệnh thử: {}", cur_act), false);
                            }
                        });
                    });
                    ui.add_space(8.0);

                    bankdash_card(
                        ui,
                        "buttons_right_v62",
                        pal,
                        card_h,
                        egui::Margin::same(20),
                        |ui| {
                            let r_inner_w = (right_w - 40.0).max(260.0);
                            ui.set_min_width(r_inner_w);
                            ui.set_max_width(r_inner_w);
                            let scroll_h = (card_h - 40.0).max(240.0);
                            egui::ScrollArea::vertical()
                                .id_salt("buttons_right_scroll_v62")
                                .max_width(r_inner_w)
                                .max_height(scroll_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.set_max_width(r_inner_w);

                                    // BankDash Underline Mode Tabs
                                    let mode_items = [
                                        (0u8, "Trang web", Some(Icon::Globe)),
                                        (1u8, "Phím tắt / Macro", Some(Icon::Keyboard)),
                                        (2u8, "Ứng dụng", Some(Icon::AppWindow)),
                                    ];
                                    bankdash_underline_tabs(ui, "bd_insp_mode", &mode_items, &mut self.btn_editor_mode, pal);
                                    ui.add_space(12.0);

                                    let btn = &mut self.cfg.deck_pages[page_idx].buttons[idx];
                                    match self.btn_editor_mode {
                                        0 => {
                                            ui.label(text_semibold("Địa chỉ trang web (URL)", 12.0, pal.ink));
                                            ui.add_space(5.0);
                                            let mut url_val = if is_web_action(&btn.action) {
                                                btn.action.trim_start_matches("open:").to_string()
                                            } else {
                                                String::new()
                                            };
                                            if ui
                                                .add(
                                                    egui::TextEdit::singleline(&mut url_val)
                                                        .hint_text("https://youtube.com hoặc nhập tên miền bất kỳ...")
                                                        .margin(egui::Margin::symmetric(10, 6))
                                                        .font(egui::TextStyle::Monospace)
                                                        .desired_width(r_inner_w),
                                                )
                                                .changed()
                                            {
                                                let clean = normalize_url(&url_val);
                                                if !clean.is_empty() {
                                                    btn.action = format!("open:{}", clean);
                                                    btn.sub = short_domain(&clean);
                                                    if btn.icon == "mute" || btn.icon == "vol_down" || btn.icon == "vol_up" {
                                                        let (gi, ga) = guess_web_style(&clean);
                                                        btn.icon = gi.to_string();
                                                        btn.accent = ga.to_string();
                                                    }
                                                    changed = true;
                                                }
                                            }
                                            ui.add_space(5.0);
                                            ui.label(egui::RichText::new("Mở trực tiếp trên trình duyệt mặc định của PC khi bấm từ iPad.").size(11.0).color(pal.ink_2));
                                        }
                                        1 => {
                                            ui.label(text_semibold("Chọn phím tắt có sẵn", 12.0, pal.ink));
                                            ui.add_space(5.0);
                                            let cur_act_lbl = ACTION_PRESETS
                                                .iter()
                                                .find(|(k, _)| *k == btn.action)
                                                .map(|(_, v)| *v)
                                                .unwrap_or("Tổ hợp phím tự nhập bên dưới");
                                            egui::ComboBox::from_id_salt("bd_action_preset")
                                                .selected_text(cur_act_lbl)
                                                .width(r_inner_w)
                                                .show_ui(ui, |ui| {
                                                    for &(code, name) in &ACTION_PRESETS {
                                                        if ui.selectable_label(btn.action == code, name).clicked() {
                                                            btn.action = code.to_string();
                                                            changed = true;
                                                        }
                                                    }
                                                });

                                            ui.add_space(8.0);
                                            ui.label(egui::RichText::new("Tổ hợp phím tự chọn (vd: CTRL+SHIFT+T)").size(11.4).color(pal.ink_2));
                                            ui.add_space(4.0);
                                            let mut hk_val = btn.action.strip_prefix("hotkey:").unwrap_or("").to_string();
                                            if ui
                                                .add(
                                                    egui::TextEdit::singleline(&mut hk_val)
                                                        .hint_text("CTRL+SHIFT+T")
                                                        .margin(egui::Margin::symmetric(10, 6))
                                                        .font(egui::TextStyle::Monospace)
                                                        .desired_width(r_inner_w),
                                                )
                                                .changed()
                                            {
                                                let t = hk_val.trim();
                                                if !t.is_empty() {
                                                    btn.action = format!("hotkey:{}", t.to_uppercase());
                                                    btn.sub = t.to_uppercase();
                                                    changed = true;
                                                }
                                            }

                                            ui.add_space(8.0);
                                            ui.label(egui::RichText::new("Gõ nhanh / Macro chuỗi (text:... hoặc macro:...)").size(11.4).color(pal.ink_2));
                                            ui.add_space(4.0);
                                            let mut raw_macro = if btn.action.starts_with("text:") || btn.action.starts_with("macro:") {
                                                btn.action.clone()
                                            } else {
                                                String::new()
                                            };
                                            if ui
                                                .add(
                                                    egui::TextEdit::singleline(&mut raw_macro)
                                                        .hint_text("text:Xin chào! hoặc macro:copy;wait:120;paste")
                                                        .margin(egui::Margin::symmetric(10, 6))
                                                        .font(egui::TextStyle::Monospace)
                                                        .desired_width(r_inner_w),
                                                )
                                                .changed()
                                            {
                                                let t = raw_macro.trim();
                                                if t.starts_with("text:") || t.starts_with("macro:") {
                                                    btn.action = t.to_string();
                                                    changed = true;
                                                }
                                            }
                                        }
                                        _ => {
                                            ui.label(text_semibold("Chọn nhanh ứng dụng Windows", 12.0, pal.ink));
                                            ui.add_space(6.0);
                                            ui.horizontal_wrapped(|ui| {
                                                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                                                for &(name, cmd, ico, acc) in &APP_PRESETS {
                                                    let act_str = format!("open:{}", cmd);
                                                    let active = btn.action.eq_ignore_ascii_case(&act_str);
                                                    if bankdash_btn(
                                                        ui,
                                                        &format!("bd_app_{}", name),
                                                        None,
                                                        name,
                                                        if active { BtnKind::Primary } else { BtnKind::Secondary },
                                                        egui::vec2(0.0, 27.0),
                                                        pal,
                                                    )
                                                    .clicked()
                                                    {
                                                        btn.label = name.to_string();
                                                        btn.sub = "App".to_string();
                                                        btn.icon = ico.to_string();
                                                        btn.accent = acc.to_string();
                                                        btn.action = act_str;
                                                        changed = true;
                                                    }
                                                }
                                            });
                                            ui.add_space(8.0);
                                            ui.label(egui::RichText::new("Đường dẫn .exe / lệnh hệ thống").size(11.4).color(pal.ink_2));
                                            ui.add_space(4.0);
                                            let mut app_val = if !is_web_action(&btn.action) {
                                                btn.action.strip_prefix("open:").unwrap_or("").to_string()
                                            } else {
                                                String::new()
                                            };
                                            if ui
                                                .add(
                                                    egui::TextEdit::singleline(&mut app_val)
                                                        .hint_text(r"vd: C:\Program Files\...\app.exe hoặc calc.exe")
                                                        .margin(egui::Margin::symmetric(10, 6))
                                                        .font(egui::TextStyle::Monospace)
                                                        .desired_width(r_inner_w),
                                                )
                                                .changed()
                                            {
                                                let t = app_val.trim();
                                                if !t.is_empty() {
                                                    btn.action = format!("open:{}", t);
                                                    changed = true;
                                                }
                                            }
                                        }
                                    }

                                    ui.add_space(12.0);
                                    let (sep_r, _) = ui.allocate_exact_size(egui::vec2(r_inner_w, 1.0), egui::Sense::hover());
                                    ui.painter().line_segment(
                                        [sep_r.min, egui::pos2(sep_r.max.x, sep_r.min.y)],
                                        egui::Stroke::new(1.0_f32, pal.grid_line),
                                    );
                                    ui.add_space(10.0);

                                    // Appearance inputs
                                    ui.horizontal(|ui| {
                                        let half = ((r_inner_w - 10.0) * 0.5).max(100.0);
                                        ui.vertical(|ui| {
                                            ui.label(egui::RichText::new("Tên hiển thị").size(11.4).color(pal.ink_2));
                                            ui.add_space(3.0);
                                            if ui
                                                .add(
                                                    egui::TextEdit::singleline(&mut btn.label)
                                                        .margin(egui::Margin::symmetric(10, 5))
                                                        .desired_width(half),
                                                )
                                                .changed()
                                            {
                                                changed = true;
                                            }
                                        });
                                        ui.add_space(10.0);
                                        ui.vertical(|ui| {
                                            ui.label(egui::RichText::new("Chú thích nhỏ").size(11.4).color(pal.ink_2));
                                            ui.add_space(3.0);
                                            if ui
                                                .add(
                                                    egui::TextEdit::singleline(&mut btn.sub)
                                                        .margin(egui::Margin::symmetric(10, 5))
                                                        .desired_width(half),
                                                )
                                                .changed()
                                            {
                                                changed = true;
                                            }
                                        });
                                    });

                                    ui.add_space(9.0);
                                    ui.label(egui::RichText::new("Biểu tượng nút").size(11.4).color(pal.ink_2));
                                    ui.add_space(4.0);
                                    let cur_icon_lbl = ICON_OPTIONS
                                        .iter()
                                        .find(|(k, _)| *k == btn.icon)
                                        .map(|(_, v)| *v)
                                        .unwrap_or("Web / Trình duyệt");
                                    egui::ComboBox::from_id_salt("bd_icon_combo")
                                        .selected_text(cur_icon_lbl)
                                        .width(r_inner_w)
                                        .show_ui(ui, |ui| {
                                            for &(k, lbl) in &ICON_OPTIONS {
                                                if ui.selectable_label(btn.icon == k, lbl).clicked() {
                                                    btn.icon = k.to_string();
                                                    changed = true;
                                                }
                                            }
                                        });

                                    ui.add_space(10.0);
                                    // 6 Clean BankDash Circular Color Dots
                                    ui.horizontal(|ui| {
                                        ui.label(egui::RichText::new("Màu sắc:").size(11.6).color(pal.ink_2));
                                        ui.add_space(6.0);
                                        ui.spacing_mut().item_spacing.x = 10.0;
                                        for &(k, lbl) in &ACCENT_OPTIONS {
                                            let active = btn.accent == k;
                                            let col = accent_color(k, pal);
                                            let (dr, resp) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::click());
                                            let p = ui.painter();
                                            if active {
                                                p.circle_stroke(dr.center(), 11.5, egui::Stroke::new(2.0_f32, col));
                                            }
                                            p.circle_filled(dr.center(), if active { 8.5 } else { 9.5 }, col);
                                            if active {
                                                paint_icon(p, dr.center(), 9.0, Icon::Check, egui::Color32::WHITE);
                                            }
                                            if resp.hovered() {
                                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                            }
                                            if resp.on_hover_text(lbl).clicked() {
                                                btn.accent = k.to_string();
                                                changed = true;
                                            }
                                        }
                                    });

                                    // Clean BankDash Live Keycap Preview Row
                                    ui.add_space(14.0);
                                    let tone = MedallionTone::from_accent(&btn.accent);
                                    let pv_icon = map_deck_icon(&btn.icon);
                                    let pv_label = btn.label.clone();
                                    let pv_sub = btn.sub.clone();
                                    let pv_act = btn.action.clone();
                                    let kind_tag = if is_web_action(&pv_act) {
                                        "Mở Trang Web"
                                    } else if pv_act.starts_with("open:") {
                                        "Ứng Dụng PC"
                                    } else if pv_act.starts_with("macro:") || pv_act.starts_with("text:") {
                                        "Macro / Gõ Nhanh"
                                    } else {
                                        "Phím Tắt Hệ Thống"
                                    };

                                    let (pv_box, _) = ui.allocate_exact_size(egui::vec2(r_inner_w, 102.0), egui::Sense::hover());
                                    let p = ui.painter();
                                    paint_smooth_rect(p, pv_box, 16.0, pal.surface_2, Some((1.0, pal.border)));

                                    // Left live keycap tile inside preview strip
                                    let tile_r = egui::Rect::from_min_size(
                                        egui::pos2(pv_box.min.x + 12.0, pv_box.min.y + 10.0),
                                        egui::vec2(106.0, 82.0),
                                    );
                                    paint_smooth_rect(p, tile_r, 14.0, pal.surface, Some((1.5, pal.accent)));
                                    paint_medallion(p, egui::pos2(tile_r.min.x + 24.0, tile_r.min.y + 23.0), 30.0, pv_icon, tone, pal);
                                    p.text(egui::pos2(tile_r.max.x - 9.0, tile_r.min.y + 13.0), egui::Align2::RIGHT_CENTER, format!("#{:02}", idx + 1), egui::FontId::monospace(9.0), pal.ink_2);
                                    p.text(egui::pos2(tile_r.min.x + 11.0, tile_r.max.y - 25.0), egui::Align2::LEFT_CENTER, truncate_chars(&pv_label, 12), font_semibold(11.8), pal.ink);
                                    p.text(egui::pos2(tile_r.min.x + 11.0, tile_r.max.y - 11.0), egui::Align2::LEFT_CENTER, truncate_chars(&pv_sub, 14), egui::FontId::proportional(9.2), pal.ink_2);

                                    // Right live metadata text
                                    let tx = tile_r.max.x + 14.0;
                                    p.text(egui::pos2(tx, pv_box.min.y + 22.0), egui::Align2::LEFT_CENTER, "Xem trước phím trực tiếp", font_semibold(12.2), pal.ink);
                                    let (_, fg_tone) = tone.colors(pal);
                                    p.text(egui::pos2(tx, pv_box.min.y + 42.0), egui::Align2::LEFT_CENTER, kind_tag, font_semibold(10.8), fg_tone);
                                    let act_txt = if pv_act.is_empty() { "(Chưa gán lệnh)".to_string() } else { format!("Lệnh: {}", truncate_chars(&pv_act, 24)) };
                                    p.text(egui::pos2(tx, pv_box.min.y + 62.0), egui::Align2::LEFT_CENTER, act_txt, egui::FontId::monospace(10.4), pal.ink);
                                    p.text(egui::pos2(tx, pv_box.min.y + 80.0), egui::Align2::LEFT_CENTER, "Tự đồng bộ tức thì sang iPad / Android", egui::FontId::proportional(10.2), pal.ink_2);
                                });
                        },
                    );
                },
            );
        });

        if changed {
            if !self.cfg.deck_pages.is_empty() {
                self.cfg.deck_buttons = self.cfg.deck_pages[0].buttons.clone();
            }
            self.sync_ui_to_mobile();
            self.show_toast("Đã lưu & đồng bộ bàn phím Stream Deck!", false);
        }
    }

}

fn is_web_action(action: &str) -> bool {
    if let Some(rest) = action.strip_prefix("open:") {
        let low = rest.trim().to_lowercase();
        low.starts_with("http://") || low.starts_with("https://")
    } else {
        false
    }
}

fn detect_action_mode(action: &str) -> u8 {
    if is_web_action(action) {
        0
    } else if action.starts_with("open:") {
        2
    } else {
        1
    }
}

fn normalize_url(raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() {
        return String::new();
    }
    let low = t.to_lowercase();
    if low.starts_with("http://") || low.starts_with("https://") {
        t.to_string()
    } else {
        format!("https://{}", t)
    }
}

fn short_domain(url: &str) -> String {
    let s = url
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("www.");
    s.split('/').next().unwrap_or(s).to_string()
}

fn guess_web_style(url: &str) -> (&'static str, &'static str) {
    let low = url.to_lowercase();
    if low.contains("youtube")
        || low.contains("youtu.be")
        || low.contains("netflix")
        || low.contains("twitch")
    {
        ("youtube", "rose")
    } else if low.contains("mail.google") || low.contains("gmail") || low.contains("outlook") {
        ("mail", "rose")
    } else if low.contains("zalo")
        || low.contains("messenger")
        || low.contains("discord")
        || low.contains("telegram")
    {
        ("chat", "media")
    } else if low.contains("github") || low.contains("gitlab") || low.contains("stackoverflow") {
        ("code", "neutral")
    } else if low.contains("spotify")
        || low.contains("soundcloud")
        || low.contains("zingmp3")
        || low.contains("nhaccuatui")
    {
        ("music", "audio")
    } else if low.contains("chatgpt")
        || low.contains("openai")
        || low.contains("gemini")
        || low.contains("claude")
    {
        ("sparkle", "sys")
    } else if low.contains("drive.google") || low.contains("dropbox") || low.contains("onedrive") {
        ("folder", "edit")
    } else if low.contains("notion") || low.contains("docs.google") {
        ("book", "neutral")
    } else {
        ("browser", "media")
    }
}

fn map_deck_icon(icon_id: &str) -> Icon {
    match icon_id {
        "browser" | "mail" | "chat" => Icon::Globe,
        "youtube" | "play" | "prev" | "next" => Icon::Play,
        "sparkle" | "star" => Icon::Sparkles,
        "code" | "terminal" => Icon::Terminal,
        "music" | "mute" | "mic_mute" | "vol_down" | "vol_up" => Icon::Music,
        "monitor" | "camera" => Icon::Monitor,
        "grid" | "switch" => Icon::Grid4,
        "lock" => Icon::Shield,
        "folder" | "book" | "save" => Icon::AppWindow,
        "copy" | "paste" => Icon::Copy,
        "undo" | "redo" => Icon::Refresh,
        _ => Icon::Keyboard,
    }
}

