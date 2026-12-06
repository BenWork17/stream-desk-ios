use super::StreamDeskGui;
use crate::config::{generate_pin, NetMode};
use crate::ui_theme::{
    bankdash_btn, bankdash_card, bankdash_hero_card, bankdash_toggle, bankdash_underline_tabs,
    font_mono_bold, font_semibold, lerp_color, paint_medallion, paint_smooth_rect,
    paint_smooth_shadow, section_title, text_bold, text_semibold, with_alpha, BtnKind, Icon,
    MedallionTone, ThemePalette,
};
use crate::win_capture::{repair_vdd_driver, set_vdd_resolution, shell_execute};
use eframe::egui;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ConnGroup {
    Usb,
    Lan,
    Internet,
}

const QUALITY_ITEMS: [(&str, &str); 4] = [
    ("hd", "Siêu nét Max 4:4:4 (2K · 120Hz)"),
    ("smart", "Cân bằng 1440p · 90Hz"),
    ("fast", "Siêu nhẹ 1024p · 120Hz"),
    ("native", "Gốc 2560p 4:4:4 · 90Hz"),
];

const USB_PROFILE_CARDS: [(&str, &str, &str, &str); 4] = [
    ("ultra_60", "Siêu nét 60 FPS", "2048×1536", "Retina gốc"),
    ("balanced_60", "Cân bằng 60 FPS", "1600×1200", "-40% GPU"),
    ("eco_30", "Tiết kiệm 30 FPS", "Chơi game", "-70% GPU"),
    ("pro_120", "ProMotion 120 FPS", "120Hz mượt", "iPad/Android Pro"),
];


impl StreamDeskGui {
    // =========================================================================
    // TAB 1: TỔNG QUAN (BankDash Royal-Blue Hero + Device/QR Card + Underline Settings)
    // =========================================================================

    pub(super) fn render_connect_tab(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        pal: &ThemePalette,
        status: &crate::server::EngineStatus,
        full_url: &str,
    ) {
        let avail_w = ui.available_width();
        let avail_h = ui.available_height();

        egui::ScrollArea::vertical()
            .id_salt("overview_main_scroll_v62")
            .max_height(avail_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(avail_w);
                let col_gap = 20.0;
                let top_left_w = ((avail_w - col_gap) * 0.48).max(320.0);
                let top_right_w = (avail_w - col_gap - top_left_w).max(320.0);
                let top_card_h = 232.0;

                let vdd = self.engine.get_vdd_health();
                let mode_badge = match self.cfg.mode {
                    NetMode::UsbLightning => "Cáp USB · < 2 ms",
                    NetMode::LanMdns => "Wi-Fi nội bộ",
                    NetMode::CloudflareQuick => "Cloudflare HTTPS",
                    NetMode::CloudflareToken => "CF Domain cố định",
                    NetMode::NgrokStatic => "ngrok Tĩnh",
                };
                let active_mon_str = status
                    .screens
                    .get(status.monitor)
                    .map(|m| format!("Màn {} · {}×{}", m.index + 1, m.width, m.height))
                    .unwrap_or_else(|| "Màn 1".to_string());
                let cur_prof_short = USB_PROFILE_CARDS
                    .iter()
                    .find(|(k, _, _, _)| *k == self.cfg.usb_video_profile)
                    .map(|(_, t, _, _)| *t)
                    .unwrap_or("Siêu nét 60 FPS");

                // ---------------- TOP ROW: Royal-Blue Hero Card + Right USB/QR Card ----------------
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;

                    // Left: Signature BankDash Royal-Blue Gradient Hero Card
                    ui.allocate_ui_with_layout(
                        egui::vec2(top_left_w, top_card_h + 32.0),
                        egui::Layout::top_down(egui::Align::LEFT),
                        |ui| {
                            ui.set_min_width(top_left_w);
                            ui.set_max_width(top_left_w);
                            section_title(ui, "Kết nối chính", pal);
                            ui.add_space(10.0);

                            bankdash_hero_card(
                                ui,
                                "overview_hero_card",
                                pal,
                                top_card_h,
                                egui::Margin::same(22),
                                |ui| {
                                    ui.set_width(ui.available_width());
                                    // Top meta row: eyebrow + translucent mode badge
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new("TRẠNG THÁI PHÁT HÌNH")
                                                .font(font_semibold(10.5))
                                                .color(egui::Color32::from_rgba_unmultiplied(255, 255, 255, 190)),
                                        );
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            let g = ui.fonts(|f| {
                                                f.layout_no_wrap(
                                                    mode_badge.to_string(),
                                                    font_semibold(10.8),
                                                    egui::Color32::WHITE,
                                                )
                                            });
                                            let (br, _) = ui.allocate_exact_size(
                                                egui::vec2(g.size().x + 18.0, 24.0),
                                                egui::Sense::hover(),
                                            );
                                            paint_smooth_rect(
                                                ui.painter(),
                                                br,
                                                12.0,
                                                egui::Color32::from_rgba_unmultiplied(15, 23, 84, 76),
                                                Some((1.0, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 64))),
                                            );
                                            ui.painter().galley(
                                                egui::pos2(br.min.x + 9.0, br.center().y - g.size().y * 0.5),
                                                g,
                                                egui::Color32::WHITE,
                                            );
                                        });
                                    });

                                    ui.add_space(10.0);
                                    let hero_headline = if !self.is_running {
                                        "Engine đang tạm dừng".to_string()
                                    } else if status.clients > 0 {
                                        format!("Đang phát · {:.0} FPS", status.capture_fps)
                                    } else {
                                        "Sẵn sàng kết nối".to_string()
                                    };
                                    ui.label(text_bold(hero_headline, 24.0, egui::Color32::WHITE));
                                    ui.add_space(4.0);
                                    ui.label(
                                        egui::RichText::new(format!("{}  ·  {}", active_mon_str, cur_prof_short))
                                            .font(font_semibold(12.2))
                                            .color(egui::Color32::from_rgba_unmultiplied(255, 255, 255, 210)),
                                    );

                                    // Quiet inline rescue strip if Màn 3 ảo is disabled/unhealthy
                                    ui.add_space(14.0);
                                    if vdd.installed && !vdd.healthy {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 10.0;
                                            if bankdash_btn(
                                                ui,
                                                "hero_fix_vdd_btn",
                                                Some(Icon::Bolt),
                                                "Khôi phục Màn 3 ảo",
                                                BtnKind::HeroAmber,
                                                egui::vec2(0.0, 28.0),
                                                pal,
                                            )
                                            .clicked()
                                            {
                                                repair_vdd_driver(
                                                    &self.root_dir,
                                                    &vdd.instance_id,
                                                    vdd.integrated_gpu.as_deref(),
                                                );
                                                self.show_toast("Đang tự động khởi động lại Màn 3 ảo (~4 giây)...", false);
                                            }
                                            ui.label(
                                                egui::RichText::new(&vdd.status_label)
                                                    .size(11.0)
                                                    .color(egui::Color32::from_rgba_unmultiplied(255, 245, 220, 232)),
                                            );
                                        });
                                    } else {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 18.0;
                                            ui.vertical(|ui| {
                                                ui.label(
                                                    egui::RichText::new("MÁY CHỦ")
                                                        .size(9.5)
                                                        .color(egui::Color32::from_rgba_unmultiplied(255, 255, 255, 165)),
                                                );
                                                ui.label(text_semibold(&self.hostname, 12.0, egui::Color32::WHITE));
                                            });
                                            ui.vertical(|ui| {
                                                ui.label(
                                                    egui::RichText::new("ĐỊA CHỈ LAN")
                                                        .size(9.5)
                                                        .color(egui::Color32::from_rgba_unmultiplied(255, 255, 255, 165)),
                                                );
                                                ui.label(
                                                    egui::RichText::new(format!("{}:{}", self.lan_ip, self.cfg.port))
                                                        .font(font_mono_bold(11.8))
                                                        .color(egui::Color32::WHITE),
                                                );
                                            });
                                        });
                                    }

                                    ui.add_space(16.0);
                                    // Bottom hero CTA row: Start/Stop + clickable PIN chip
                                    ui.horizontal(|ui| {
                                        let (ic, lbl) = if self.is_running {
                                            (Icon::Stop, "Dừng phát")
                                        } else {
                                            (Icon::Play, "Bắt đầu phát")
                                        };
                                        if bankdash_btn(
                                            ui,
                                            "hero_start_stop_v62",
                                            Some(ic),
                                            lbl,
                                            BtnKind::HeroLight,
                                            egui::vec2(142.0, 36.0),
                                            pal,
                                        )
                                        .clicked()
                                        {
                                            if self.is_running {
                                                self.stop_all();
                                                self.show_toast("Đã dừng hoàn toàn Server và Tunnel.", false);
                                            } else {
                                                self.start_all();
                                                self.show_toast("Đã khởi động StreamDesk Engine.", false);
                                            }
                                        }

                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            let spaced_pin: String = self
                                                .cfg
                                                .pin
                                                .chars()
                                                .enumerate()
                                                .map(|(i, c)| if i == 3 { format!(" {}", c) } else { c.to_string() })
                                                .collect();
                                            if bankdash_btn(
                                                ui,
                                                "hero_copy_pin",
                                                Some(Icon::Key),
                                                &format!("PIN {}", spaced_pin),
                                                BtnKind::HeroLight,
                                                egui::vec2(0.0, 36.0),
                                                pal,
                                            )
                                            .on_hover_text("Bấm để sao chép mã PIN cố định")
                                            .clicked()
                                            {
                                                ctx.copy_text(self.cfg.pin.clone());
                                                self.show_toast("Đã sao chép mã PIN vào Clipboard.", false);
                                            }
                                        });
                                    });
                                },
                            );
                        },
                    );

                    ui.add_space(col_gap);

                    // Right: Pure White BankDash Card (3 Pastel Medallion USB rows OR Clean QR Pairing Card)
                    ui.allocate_ui_with_layout(
                        egui::vec2(top_right_w, top_card_h + 32.0),
                        egui::Layout::top_down(egui::Align::LEFT),
                        |ui| {
                            ui.set_min_width(top_right_w);
                            ui.set_max_width(top_right_w);
                            let right_heading = if self.cfg.mode == NetMode::UsbLightning {
                                "Trạng thái thiết bị USB"
                            } else {
                                "Quét QR kết nối nhanh"
                            };
                            section_title(ui, right_heading, pal);
                            ui.add_space(10.0);

                            bankdash_card(
                                ui,
                                "overview_right_top_card",
                                pal,
                                top_card_h,
                                egui::Margin::symmetric(20, 16),
                                |ui| {
                                    ui.set_width(ui.available_width());
                                    if self.cfg.mode == NetMode::UsbLightning {
                                        self.render_bankdash_usb_rows(ui, ctx, pal);
                                    } else {
                                        self.render_bankdash_qr_card(ui, ctx, pal, full_url);
                                    }
                                },
                            );
                        },
                    );
                });

                ui.add_space(20.0);

                // ---------------- BOTTOM ROW: Full-Width Clean White Settings Card with Underline Tabs ----------------
                section_title(ui, "Cấu hình phát & Chế độ mạng", pal);
                ui.add_space(10.0);

                bankdash_card(
                    ui,
                    "overview_settings_card",
                    pal,
                    0.0,
                    egui::Margin::symmetric(22, 16),
                    |ui| {
                        let inner_w = (avail_w - 44.0).max(520.0);
                        ui.set_min_width(inner_w);
                        ui.set_max_width(inner_w);

                        // BankDash Underline Mode Tabs
                        let mut group = match self.cfg.mode {
                            NetMode::UsbLightning => ConnGroup::Usb,
                            NetMode::LanMdns => ConnGroup::Lan,
                            _ => ConnGroup::Internet,
                        };
                        let old_mode = self.cfg.mode.clone();
                        let tab_items = [
                            (ConnGroup::Usb, "Cáp USB (iOS & Android)", Some(Icon::Usb)),
                            (ConnGroup::Lan, "Wi-Fi nội bộ (.local)", Some(Icon::Wifi)),
                            (ConnGroup::Internet, "Qua Internet (Tunnel)", Some(Icon::Globe)),
                        ];
                        if bankdash_underline_tabs(ui, "conn_underline_tabs", &tab_items, &mut group, pal) {
                            self.cfg.mode = match group {
                                ConnGroup::Usb => NetMode::UsbLightning,
                                ConnGroup::Lan => NetMode::LanMdns,
                                ConnGroup::Internet => self.last_internet_mode.clone(),
                            };
                        }

                        // Sub-mode options cleanly beneath underline tabs
                        if group == ConnGroup::Internet {
                            ui.add_space(10.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
                                for (m, lbl) in [
                                    (NetMode::CloudflareQuick, "Cloudflare nhanh"),
                                    (NetMode::CloudflareToken, "CF Domain cố định"),
                                    (NetMode::NgrokStatic, "ngrok Tĩnh"),
                                ] {
                                    let active = self.cfg.mode == m;
                                    if bankdash_btn(
                                        ui,
                                        &format!("inet_sub_{}", lbl),
                                        None,
                                        lbl,
                                        if active { BtnKind::Primary } else { BtnKind::Secondary },
                                        egui::vec2(0.0, 28.0),
                                        pal,
                                    )
                                    .clicked()
                                    {
                                        self.cfg.mode = m.clone();
                                        self.last_internet_mode = m;
                                    }
                                }
                            });
                            match self.cfg.mode {
                                NetMode::CloudflareToken => {
                                    ui.add_space(8.0);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;
                                        let dom_w = (inner_w * 0.42).clamp(160.0, 320.0);
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.cfg.cf_domain)
                                                .hint_text("Domain (vd: https://ipad.tenmien.com)")
                                                .margin(egui::Margin::symmetric(10, 6))
                                                .desired_width(dom_w),
                                        );
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if bankdash_btn(
                                                ui,
                                                "cf_apply_v62",
                                                Some(Icon::Check),
                                                "Áp dụng",
                                                BtnKind::Primary,
                                                egui::vec2(88.0, 28.0),
                                                pal,
                                            )
                                            .clicked()
                                            {
                                                self.save_cfg();
                                                self.restart_tunnel_if_needed();
                                                self.show_toast("Đã áp dụng Cloudflare Named Tunnel.", false);
                                            }
                                            ui.add(
                                                egui::TextEdit::singleline(&mut self.cfg.cf_token)
                                                    .password(true)
                                                    .hint_text("Cloudflare Tunnel Token (eyJh...)")
                                                    .margin(egui::Margin::symmetric(10, 6))
                                                    .desired_width(ui.available_width().max(120.0)),
                                            );
                                        });
                                    });
                                }
                                NetMode::NgrokStatic => {
                                    ui.add_space(8.0);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if bankdash_btn(
                                                ui,
                                                "ngrok_apply_v62",
                                                Some(Icon::Check),
                                                "Áp dụng",
                                                BtnKind::Primary,
                                                egui::vec2(88.0, 28.0),
                                                pal,
                                            )
                                            .clicked()
                                            {
                                                self.save_cfg();
                                                self.restart_tunnel_if_needed();
                                                self.show_toast("Đã áp dụng tên miền ngrok tĩnh.", false);
                                            }
                                            ui.add(
                                                egui::TextEdit::singleline(&mut self.cfg.ngrok_domain)
                                                    .hint_text("Tên miền tĩnh ngrok (vd: ten-ban.ngrok-free.app)")
                                                    .margin(egui::Margin::symmetric(10, 6))
                                                    .desired_width(ui.available_width().max(160.0)),
                                            );
                                        });
                                    });
                                }
                                _ => {}
                            }
                        }

                        if self.cfg.mode != old_mode {
                            if matches!(
                                self.cfg.mode,
                                NetMode::CloudflareQuick | NetMode::CloudflareToken | NetMode::NgrokStatic
                            ) {
                                self.last_internet_mode = self.cfg.mode.clone();
                            }
                            self.save_cfg();
                            self.restart_tunnel_if_needed();
                        }

                        ui.add_space(14.0);

                        // Spacious 2-column settings grid inside the white card
                        let s_gap = 24.0;
                        let s_left_w = ((inner_w - s_gap) * 0.46).max(240.0);
                        let s_right_w = (inner_w - s_gap - s_left_w).max(260.0);

                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;

                            // Left sub-column: Display picker + Web quality + VDD quick toggle
                            ui.allocate_ui_with_layout(
                                egui::vec2(s_left_w, 0.0),
                                egui::Layout::top_down(egui::Align::LEFT),
                                |ui| {
                                    ui.set_min_width(s_left_w);
                                    ui.set_max_width(s_left_w);

                                    ui.horizontal(|ui| {
                                        ui.label(text_semibold("Màn hình gửi đi", 12.6, pal.ink));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            if bankdash_btn(
                                                ui,
                                                "rescan_mon_v62",
                                                Some(Icon::Refresh),
                                                "Quét lại",
                                                BtnKind::Secondary,
                                                egui::vec2(0.0, 26.0),
                                                pal,
                                            )
                                            .clicked()
                                            {
                                                self.engine.refresh_monitors();
                                                self.engine.refresh_vdd_health();
                                                self.vdd_display_state = self.engine.refresh_vdd_display_state();
                                                self.show_toast("Đã quét lại màn hình & driver Màn 3.", false);
                                            }
                                            if vdd.installed
                                                && bankdash_btn(
                                                    ui,
                                                    "fix_vdd_inline_v62",
                                                    Some(Icon::Bolt),
                                                    "Fix Màn 3",
                                                    BtnKind::Ghost,
                                                    egui::vec2(0.0, 26.0),
                                                    pal,
                                                )
                                                .on_hover_text("Tự động Disable -> Enable driver Màn 3 ảo")
                                                .clicked()
                                            {
                                                repair_vdd_driver(
                                                    &self.root_dir,
                                                    &vdd.instance_id,
                                                    vdd.integrated_gpu.as_deref(),
                                                );
                                                self.show_toast("Đang khởi động lại Màn 3 ảo...", false);
                                            }
                                        });
                                    });
                                    ui.add_space(6.0);

                                    let selected_mon_label = status
                                        .screens
                                        .get(status.monitor)
                                        .map(|m| {
                                            format!(
                                                "Màn {}  ·  {}×{}  ({})",
                                                m.index + 1,
                                                m.width,
                                                m.height,
                                                if m.primary { "Chính" } else { "Phụ" }
                                            )
                                        })
                                        .unwrap_or_else(|| "Màn 1 (Chính)".to_string());
                                    egui::ComboBox::from_id_salt("mon_combo_v62")
                                        .selected_text(selected_mon_label)
                                        .width(s_left_w)
                                        .show_ui(ui, |ui| {
                                            for m in &status.screens {
                                                let lbl = format!(
                                                    "Màn {}  ·  {}×{}  ({})",
                                                    m.index + 1,
                                                    m.width,
                                                    m.height,
                                                    if m.primary { "Chính" } else { "Phụ" }
                                                );
                                                if ui.selectable_label(m.index == status.monitor, lbl).clicked() {
                                                    self.cfg.monitor_index = m.index;
                                                    self.engine.set_monitor(m.index);
                                                    self.save_cfg();
                                                    self.show_toast(format!("Đã chọn phát Màn {}.", m.index + 1), false);
                                                }
                                            }
                                        });

                                    ui.add_space(12.0);
                                    ui.label(text_semibold("Chất lượng Web / Wi-Fi (Dự phòng)", 12.2, pal.ink));
                                    ui.add_space(6.0);
                                    let cur_q_label = QUALITY_ITEMS
                                        .iter()
                                        .find(|(k, _)| *k == self.cfg.quality)
                                        .map(|(_, v)| *v)
                                        .unwrap_or(QUALITY_ITEMS[0].1);
                                    egui::ComboBox::from_id_salt("qual_combo_v62")
                                        .selected_text(cur_q_label)
                                        .width(s_left_w)
                                        .show_ui(ui, |ui| {
                                            for &(k, lbl) in &QUALITY_ITEMS {
                                                if ui.selectable_label(self.cfg.quality == k, lbl).clicked() {
                                                    self.cfg.quality = k.to_string();
                                                    self.engine.set_quality(k.to_string());
                                                    self.save_cfg();
                                                    self.show_toast(format!("Chất lượng Web: {}", lbl), false);
                                                }
                                            }
                                        });

                                    // Inline Virtual Monitor 3 quick control + Teal auto-toggle
                                    if let Some(vstate) = self.vdd_display_state {
                                        ui.add_space(12.0);
                                        let low_res = vstate.attached && (vstate.width < 1600 || vstate.height < 1200);
                                        ui.horizontal(|ui| {
                                            let st_txt = if vstate.attached {
                                                format!("Màn 3 ảo: {}×{} · {}Hz", vstate.width, vstate.height, vstate.hz)
                                            } else {
                                                "Màn 3 ảo: Đang tắt".to_string()
                                            };
                                            let st_col = if !vstate.attached {
                                                pal.ink_2
                                            } else if low_res {
                                                pal.warn
                                            } else {
                                                pal.ok
                                            };
                                            ui.label(text_semibold(st_txt, 11.8, st_col));
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                ui.spacing_mut().item_spacing.x = 6.0;
                                                if vstate.attached {
                                                    if bankdash_btn(
                                                        ui,
                                                        "ov_vdd_off",
                                                        None,
                                                        "Tắt Màn 3",
                                                        BtnKind::DangerSoft,
                                                        egui::vec2(0.0, 26.0),
                                                        pal,
                                                    )
                                                    .clicked()
                                                    {
                                                        self.detach_vdd_now();
                                                    }
                                                    if low_res
                                                        && bankdash_btn(
                                                            ui,
                                                            "ov_vdd_retina",
                                                            None,
                                                            "2048×1536",
                                                            BtnKind::AmberSoft,
                                                            egui::vec2(0.0, 26.0),
                                                            pal,
                                                        )
                                                        .clicked()
                                                    {
                                                        match set_vdd_resolution(2048, 1536, 60) {
                                                            Ok(msg) => {
                                                                std::thread::sleep(Duration::from_millis(140));
                                                                self.engine.refresh_monitors();
                                                                self.vdd_display_state = self.engine.refresh_vdd_display_state();
                                                                if let Some(s) = self.vdd_display_state {
                                                                    self.cfg.vdd_saved_w = s.width;
                                                                    self.cfg.vdd_saved_h = s.height;
                                                                    self.save_cfg();
                                                                }
                                                                self.show_toast(msg, false);
                                                            }
                                                            Err(e) => self.show_toast(e, true),
                                                        }
                                                    }
                                                } else if bankdash_btn(
                                                    ui,
                                                    "ov_vdd_on",
                                                    Some(Icon::Monitor),
                                                    "Bật Màn 3 ảo",
                                                    BtnKind::Primary,
                                                    egui::vec2(0.0, 26.0),
                                                    pal,
                                                )
                                                .clicked()
                                                {
                                                    self.attach_vdd_now();
                                                }
                                            });
                                        });
                                        ui.add_space(4.0);
                                        if bankdash_toggle(
                                            ui,
                                            "ov_auto_vdd_tgl",
                                            &mut self.cfg.auto_toggle_vdd_with_app,
                                            "Tự bật Màn 3 khi mở app & tắt khi Thoát",
                                            None,
                                            pal,
                                        ) {
                                            self.save_cfg();
                                        }
                                    } else {
                                        ui.add_space(12.0);
                                        if bankdash_toggle(
                                            ui,
                                            "ov_auto_vdd_tgl_idle",
                                            &mut self.cfg.auto_toggle_vdd_with_app,
                                            "Tự bật Màn 3 khi mở app & tắt khi Thoát",
                                            None,
                                            pal,
                                        ) {
                                            self.save_cfg();
                                        }
                                    }
                                },
                            );

                            ui.add_space(s_gap);

                            // Right sub-column: 4 Calm BankDash H.264 Profile Tiles + Quick Utilities
                            ui.allocate_ui_with_layout(
                                egui::vec2(s_right_w, 0.0),
                                egui::Layout::top_down(egui::Align::LEFT),
                                |ui| {
                                    ui.set_min_width(s_right_w);
                                    ui.set_max_width(s_right_w);
                                    ui.label(text_semibold("Cấu hình H.264 Native (Chống tụt FPS màn chính)", 12.6, pal.ink));
                                    ui.add_space(8.0);

                                    let p_gap = 10.0;
                                    let pw = ((s_right_w - p_gap) * 0.5).max(120.0);
                                    for row in 0..2 {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = p_gap;
                                            for col in 0..2 {
                                                let (key, title, spec, badge) = USB_PROFILE_CARDS[row * 2 + col];
                                                let active = self.cfg.usb_video_profile == key;
                                                let (rect, resp) = ui.allocate_exact_size(
                                                    egui::vec2(pw, 58.0),
                                                    egui::Sense::click(),
                                                );
                                                let id = ui.make_persistent_id(("bd_prof", key));
                                                let h_t = ui.ctx().animate_bool_with_time(id.with("h"), resp.hovered(), 0.13);
                                                let a_t = ui.ctx().animate_bool_with_time(id.with("a"), active, 0.16);
                                                let p = ui.painter();

                                                if a_t > 0.05 && pal.is_light {
                                                    paint_smooth_shadow(
                                                        p,
                                                        rect.translate(egui::vec2(0.0, 3.0)),
                                                        14.0,
                                                        8.0,
                                                        egui::Color32::from_rgba_unmultiplied(45, 96, 255, (a_t * 28.0) as u8),
                                                    );
                                                }
                                                let fill = if active {
                                                    pal.surface
                                                } else {
                                                    lerp_color(pal.surface_2, pal.nav_pill, h_t * 0.55)
                                                };
                                                let bd_col = lerp_color(
                                                    pal.border,
                                                    pal.accent,
                                                    a_t.max(h_t * 0.45),
                                                );
                                                paint_smooth_rect(
                                                    p,
                                                    rect,
                                                    14.0,
                                                    fill,
                                                    Some((1.0 + a_t * 0.65, bd_col)),
                                                );

                                                p.text(
                                                    egui::pos2(rect.min.x + 13.0, rect.min.y + 20.0),
                                                    egui::Align2::LEFT_CENTER,
                                                    title,
                                                    font_semibold(12.2),
                                                    if active { pal.ink } else { lerp_color(pal.ink, pal.accent, h_t * 0.3) },
                                                );
                                                p.text(
                                                    egui::pos2(rect.min.x + 13.0, rect.min.y + 40.0),
                                                    egui::Align2::LEFT_CENTER,
                                                    spec,
                                                    egui::FontId::monospace(10.5),
                                                    pal.ink_2,
                                                );

                                                let b_col = if active { pal.accent } else { pal.ink_2 };
                                                let b_bg = if active {
                                                    pal.nav_pill
                                                } else {
                                                    with_alpha(pal.ink_2, if pal.is_light { 24 } else { 30 })
                                                };
                                                let bg = ui.fonts(|f| f.layout_no_wrap(badge.to_string(), font_semibold(9.8), b_col));
                                                let br = egui::Rect::from_min_size(
                                                    egui::pos2(rect.max.x - bg.size().x - 20.0, rect.min.y + 30.0),
                                                    egui::vec2(bg.size().x + 12.0, 18.0),
                                                );
                                                paint_smooth_rect(p, br, 9.0, b_bg, None);
                                                p.galley(
                                                    egui::pos2(br.min.x + 6.0, br.center().y - bg.size().y * 0.5),
                                                    bg,
                                                    b_col,
                                                );

                                                if active {
                                                    p.circle_filled(egui::pos2(rect.max.x - 13.0, rect.min.y + 15.0), 4.0, pal.accent);
                                                }
                                                if resp.hovered() {
                                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                }
                                                if resp.clicked() && !active {
                                                    self.cfg.usb_video_profile = key.to_string();
                                                    self.engine.set_usb_video_profile(key.to_string());
                                                    self.save_cfg();
                                                    self.show_toast(format!("Cấu hình video: {} ({})", title, spec), false);
                                                }
                                            }
                                        });
                                        ui.add_space(9.0);
                                    }

                                    ui.add_space(5.0);
                                    ui.horizontal(|ui| {
                                        let half = ((s_right_w - 10.0) * 0.5).max(110.0);
                                        if bankdash_btn(
                                            ui,
                                            "ov_open_web_btn",
                                            Some(Icon::External),
                                            "Mở Web Studio",
                                            BtnKind::Secondary,
                                            egui::vec2(half, 34.0),
                                            pal,
                                        )
                                        .clicked()
                                        {
                                            let target = if !full_url.is_empty() {
                                                full_url.to_string()
                                            } else {
                                                format!("http://127.0.0.1:{}/?pin={}", self.cfg.port, self.cfg.pin)
                                            };
                                            shell_execute("open", &target, "", "");
                                        }
                                        ui.add_space(10.0);
                                        if bankdash_btn(
                                            ui,
                                            "ov_fw_btn",
                                            Some(Icon::Shield),
                                            "Mở Tường lửa",
                                            BtnKind::Secondary,
                                            egui::vec2(half, 34.0),
                                            pal,
                                        )
                                        .clicked()
                                        {
                                            self.open_windows_firewall();
                                        }
                                    });
                                },
                            );
                        });
                    },
                );
            });
    }

    /// 3 BankDash "Recent Transaction"-style pastel medallion rows for USB iOS & Android ADB.
    fn render_bankdash_usb_rows(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        pal: &ThemePalette,
    ) {
        let usb = self.engine.get_usb_status();
        let adb = self.engine.get_adb_status();
        let adb_ready = adb.active_serial.is_some();
        let adb_unauth = adb.devices.iter().any(|d| d.state == "unauthorized");

        let rows = [
            (
                Icon::Usb,
                MedallionTone::Blue,
                "Apple Mobile Device",
                "Dịch vụ truyền cáp iOS (usbmuxd)",
                if usb.service_available { "Đang chạy" } else { "Chưa chạy" },
                if usb.service_available { pal.ok } else { pal.danger },
            ),
            (
                Icon::Signal,
                MedallionTone::Amber,
                "iPad / iPhone USB",
                if usb.devices.is_empty() {
                    "Cắm dây Type-C / Lightning"
                } else {
                    "Đã nhận thiết bị iOS qua dây"
                },
                if usb.connected {
                    "Đang truyền"
                } else if usb.devices.is_empty() {
                    "Chưa cắm cáp"
                } else {
                    "Chờ mở app"
                },
                if usb.connected { pal.ok } else { pal.warn },
            ),
            (
                Icon::Android,
                MedallionTone::Mint,
                "Android ADB Reverse",
                if let Some(dev) = adb.devices.first() {
                    if dev.reversed { "Đã chuyển tiếp :8585 & :8587" } else { "Đã phát hiện máy Android" }
                } else {
                    "H.264 60–120Hz trực tiếp cổng USB"
                },
                if adb_ready {
                    "Sẵn sàng"
                } else if adb_unauth {
                    "Cho phép USB"
                } else if adb.adb_available {
                    "Chờ cáp ADB"
                } else {
                    "Chưa thấy ADB"
                },
                if adb_ready { pal.ok } else if adb_unauth { pal.warn } else { pal.ink_2 },
            ),
        ];

        for (i, (icon, tone, title, sub, val, val_col)) in rows.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let (mr, _) = ui.allocate_exact_size(egui::vec2(40.0, 40.0), egui::Sense::hover());
                paint_medallion(ui.painter(), mr.center(), 40.0, *icon, *tone, pal);

                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.5;
                    ui.add_space(2.0);
                    ui.label(text_semibold(*title, 12.6, pal.ink));
                    ui.label(egui::RichText::new(*sub).size(11.0).color(pal.ink_2));
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(text_semibold(*val, 12.0, *val_col));
                });
            });
            if i < 2 {
                ui.add_space(5.0);
                let (sep_r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
                ui.painter().line_segment(
                    [egui::pos2(sep_r.min.x + 52.0, sep_r.min.y), egui::pos2(sep_r.max.x, sep_r.min.y)],
                    egui::Stroke::new(1.0_f32, pal.grid_line),
                );
                ui.add_space(5.0);
            }
        }

        ui.add_space(16.0);
        ui.horizontal(|ui| {
            let local_ipa = self.root_dir.join("StreamDesk-iOS12.ipa");
            let ipa_lbl = if local_ipa.exists() {
                "Mở thư mục IPA"
            } else {
                "Tải iOS IPA"
            };
            let half = ((ui.available_width() - 8.0) * 0.5).max(110.0);
            if bankdash_btn(
                ui,
                "bd_open_ipa",
                Some(Icon::External),
                ipa_lbl,
                BtnKind::Primary,
                egui::vec2(half, 34.0),
                pal,
            )
            .clicked()
            {
                if local_ipa.exists() {
                    if let Some(dir) = self.root_dir.to_str() {
                        shell_execute("open", dir, "", "");
                    }
                } else {
                    shell_execute("open", "https://github.com/BenWork17/stream-desk-ios/releases", "", "");
                }
            }
            ui.add_space(8.0);
            if let Some(tether_ip) = usb.tether_ip {
                let tether_url = format!("http://{}:{}/?pin={}", tether_ip, self.cfg.port, self.cfg.pin);
                if bankdash_btn(
                    ui,
                    "bd_copy_tether",
                    Some(Icon::Copy),
                    "Copy USB Safari",
                    BtnKind::Teal,
                    egui::vec2(half, 34.0),
                    pal,
                )
                .clicked()
                {
                    ctx.copy_text(tether_url);
                    self.show_toast("Đã sao chép link USB Tethering Safari!", false);
                }
            } else if bankdash_btn(
                ui,
                "bd_open_apk",
                Some(Icon::External),
                "Tải Android APK",
                BtnKind::Secondary,
                egui::vec2(half, 34.0),
                pal,
            )
            .clicked()
            {
                shell_execute(
                    "open",
                    "https://github.com/BenWork17/stream-desk-ios/releases/tag/android-latest",
                    "",
                    "",
                );
            }
        });
    }

    /// Clean BankDash QR + Tabular PIN Pairing Card (Wi-Fi / Internet modes).
    fn render_bankdash_qr_card(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        pal: &ThemePalette,
        full_url: &str,
    ) {
        ui.add_space(16.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;

            // Left: Crisp pure-white QR square with whisper border (zero loud brackets!)
            let qr_box = 160.0;
            let (qr_r, _) = ui.allocate_exact_size(egui::vec2(qr_box, qr_box), egui::Sense::hover());
            let p = ui.painter();
            paint_smooth_rect(p, qr_r, 16.0, egui::Color32::WHITE, Some((1.0, pal.border)));
            let img_r = qr_r.shrink(8.0);
            if let Some(tex) = &self.qr_texture {
                p.image(
                    tex.id(),
                    img_r,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            } else {
                p.text(
                    img_r.center(),
                    egui::Align2::CENTER_CENTER,
                    "Đang tạo mã QR...",
                    font_semibold(11.5),
                    pal.ink_2,
                );
            }

            // Right: Clean PIN readout + URL + Cobalt copy button
            let right_w = ui.available_width().max(150.0);
            ui.allocate_ui_with_layout(
                egui::vec2(right_w, qr_box),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_min_width(right_w);
                    ui.set_max_width(right_w);
                    ui.label(egui::RichText::new("MÃ PIN CỐ ĐỊNH").font(font_semibold(10.0)).color(pal.ink_2));
                    ui.add_space(2.0);
                    let spaced_pin: String = self
                        .cfg
                        .pin
                        .chars()
                        .map(|c| c.to_string())
                        .collect::<Vec<_>>()
                        .join(" ");
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(spaced_pin).font(font_mono_bold(20.5)).color(pal.ink));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if bankdash_btn(
                                ui,
                                "bd_regen_pin",
                                Some(Icon::Refresh),
                                "Đổi",
                                BtnKind::Secondary,
                                egui::vec2(0.0, 26.0),
                                pal,
                            )
                            .clicked()
                            {
                                let new_pin = generate_pin();
                                self.cfg.pin = new_pin.clone();
                                self.engine.set_pin(new_pin);
                                self.save_cfg();
                                self.show_toast(format!("Đã tạo mã PIN mới: {}", self.cfg.pin), false);
                            }
                        });
                    });

                    ui.add_space(10.0);
                    ui.label(egui::RichText::new("Địa chỉ kết nối").size(11.2).color(pal.ink_2));
                    ui.add_space(4.0);
                    let mut url_display = if full_url.is_empty() {
                        "Đang khởi tạo link...".to_string()
                    } else {
                        full_url.to_string()
                    };
                    ui.add(
                        egui::TextEdit::singleline(&mut url_display)
                            .desired_width(right_w)
                            .margin(egui::Margin::symmetric(10, 6))
                            .font(egui::FontId::monospace(10.5)),
                    );

                    ui.add_space(10.0);
                    if bankdash_btn(
                        ui,
                        "bd_copy_full_url",
                        Some(Icon::Copy),
                        "Sao chép link kèm PIN",
                        BtnKind::Primary,
                        egui::vec2(right_w, 34.0),
                        pal,
                    )
                    .clicked()
                        && !full_url.is_empty()
                    {
                        ctx.copy_text(full_url.to_string());
                        self.show_toast("Đã sao chép link kèm mã PIN vào Clipboard.", false);
                    }
                },
            );
        });
    }

}
