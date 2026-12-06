use super::{lock_tunnel, StreamDeskGui};
use crate::ui_theme::{bankdash_btn, bankdash_card, bankdash_dual_chart, bankdash_kpi_card, bankdash_pill_switch, bankdash_toggle, font_mono_bold, paint_medallion, section_title, text_semibold, BtnKind, Icon, MedallionTone, ThemePalette};
use crate::win_capture::{
    pin_vdd_xml_to_igpu, repair_vdd_driver, set_mpo_enabled, set_vdd_refresh_rate,
    set_vdd_resolution, shell_execute,
};
use eframe::egui;
use std::time::Duration;

impl StreamDeskGui {
    // =========================================================================
    // TAB 4: HỆ THỐNG (4 BankDash KPI Cards + Dual Cobalt/Teal Chart + VDD/Firewall)
    // =========================================================================

    pub(super) fn render_system_tab(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        pal: &ThemePalette,
        tele: &crate::telemetry::SystemTelemetry,
    ) {
        let vdd = self.engine.get_vdd_health();
        let avail_w = ui.available_width();
        let avail_h = ui.available_height();

        let cpu_slice: Vec<f32> = self.cpu_hist.iter().copied().collect();
        let gpu_slice: Vec<f32> = self.gpu_hist.iter().copied().collect();
        let cpu_val = cpu_slice.last().copied().unwrap_or(tele.cpu_percent as f32).round() as u32;
        let gpu_val = gpu_slice.last().copied().unwrap_or(tele.gpu_percent as f32).round() as u32;
        let ram_txt = format!("{:.1}/{:.0} GB", tele.ram_used_gb, tele.ram_total_gb);
        let vdd_kpi = if let Some(vs) = self.vdd_display_state {
            if vs.attached {
                format!("{}Hz · Bật", vs.hz)
            } else {
                "Đang tắt".to_string()
            }
        } else if vdd.healthy {
            "Sẵn sàng".to_string()
        } else {
            "Cần bật".to_string()
        };

        // ---------------- TOP ROW: 4 Signature BankDash KPI Cards ----------------
        let kpi_gap = 16.0;
        let kpi_w = ((avail_w - kpi_gap * 3.0) / 4.0).max(160.0);
        let kpi_h = 84.0;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let vdd_tone = if self.vdd_display_state.map(|s| s.attached).unwrap_or(vdd.healthy) {
                MedallionTone::Mint
            } else {
                MedallionTone::Amber
            };
            let kpis = [
                ("kpi_cpu", Icon::Cpu, MedallionTone::Amber, "Vi xử lý CPU", format!("{}%", cpu_val)),
                ("kpi_ram", Icon::Sliders, MedallionTone::Blue, "Bộ nhớ RAM", ram_txt),
                ("kpi_gpu", Icon::Sparkles, MedallionTone::Rose, "Đồ họa GPU", format!("{}%", gpu_val)),
                ("kpi_vdd", Icon::Monitor, vdd_tone, "Màn 3 ảo (VDD)", vdd_kpi),
            ];
            for (ki, (id, ic, tone, lbl, val)) in kpis.iter().enumerate() {
                ui.allocate_ui_with_layout(
                    egui::vec2(kpi_w, kpi_h),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        ui.set_min_width(kpi_w);
                        ui.set_max_width(kpi_w);
                        bankdash_kpi_card(ui, id, *ic, *tone, lbl, val, pal);
                    },
                );
                if ki < 3 {
                    ui.add_space(kpi_gap);
                }
            }
        });

        ui.add_space(20.0);

        // ---------------- BOTTOM ROW: Left Dual-Series Chart & DWM/MPO | Right VDD & Logs ----------------
        let col_gap = 20.0;
        let left_w = ((avail_w - col_gap) * 0.49).max(310.0);
        let right_w = (avail_w - col_gap - left_w).max(310.0);
        let col_h = (avail_h - kpi_h - 54.0).max(260.0);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;

            // Left: Hiệu năng thời gian thực (Dual Chart + DWM/MPO Optimization)
            ui.allocate_ui_with_layout(
                egui::vec2(left_w, col_h + 32.0),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_min_width(left_w);
                    ui.set_max_width(left_w);
                    section_title(ui, "Hiệu năng thời gian thực", pal);
                    ui.add_space(10.0);

                    bankdash_card(
                        ui,
                        "sys_left_v62",
                        pal,
                        col_h,
                        egui::Margin::same(20),
                        |ui| {
                            let inner_w = (left_w - 40.0).max(260.0);
                            ui.set_min_width(inner_w);
                            ui.set_max_width(inner_w);
                            let scroll_h = (col_h - 40.0).max(200.0);
                            egui::ScrollArea::vertical()
                                .id_salt("sys_left_scroll_v62")
                                .max_width(inner_w)
                                .max_height(scroll_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.set_max_width(inner_w);

                                    // Authentic BankDash Dual-Series Rounded Bar + Spline Chart
                                    let col_cpu = pal.accent;
                                    bankdash_dual_chart(
                                        ui,
                                        "CPU",
                                        col_cpu,
                                        &cpu_slice,
                                        "GPU",
                                        pal.teal,
                                        &gpu_slice,
                                        pal,
                                    );

                                    ui.add_space(14.0);
                                    let (sep_r, _) = ui.allocate_exact_size(egui::vec2(inner_w, 1.0), egui::Sense::hover());
                                    ui.painter().line_segment(
                                        [sep_r.min, egui::pos2(sep_r.max.x, sep_r.min.y)],
                                        egui::Stroke::new(1.0_f32, pal.grid_line),
                                    );
                                    ui.add_space(12.0);

                                    // Tần số quét Màn 3 ảo (60Hz / 120Hz)
                                    let cur_hz = self.vdd_display_state.map(|s| s.hz).unwrap_or(60);
                                    let mut hz_sel = if cur_hz >= 100 { 120u32 } else { 60u32 };
                                    ui.horizontal(|ui| {
                                        ui.label(text_semibold("Tần số quét Màn 3 ảo", 12.2, pal.ink));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.label(
                                                egui::RichText::new(format!("Hiện tại: {} Hz", cur_hz))
                                                    .font(font_mono_bold(11.0))
                                                    .color(pal.accent),
                                            );
                                        });
                                    });
                                    ui.add_space(6.0);
                                    let hz_items = [
                                        (60u32, "60 Hz (Tiết kiệm GPU)"),
                                        (120u32, "120 Hz (Đồng bộ 240Hz)"),
                                    ];
                                    if bankdash_pill_switch(ui, "bd_hz_seg", &hz_items, &mut hz_sel, 32.0, pal) {
                                        match set_vdd_refresh_rate(hz_sel) {
                                            Ok(m) => {
                                                self.vdd_display_state = self.engine.refresh_vdd_display_state();
                                                self.show_toast(m, false);
                                            }
                                            Err(e) => self.show_toast(format!("Lỗi đổi Hz Màn 3: {}", e), true),
                                        }
                                    }

                                    ui.add_space(12.0);
                                    // Windows MPO clean row
                                    let mpo_col = if self.mpo_disabled { pal.warn } else { pal.ok };
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(text_semibold("Windows Multi-Plane Overlay (MPO)", 12.0, pal.ink));
                                            let mpo_txt = if self.mpo_disabled {
                                                "Đang TẮT (OverlayTestMode = 5) — dễ lag 240Hz"
                                            } else {
                                                "Đang BẬT (Mặc định Windows · Tối ưu)"
                                            };
                                            ui.label(egui::RichText::new(mpo_txt).size(11.0).color(mpo_col));
                                        });
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            let (lbl, target_on, kind) = if self.mpo_disabled {
                                                ("Bật lại MPO", true, BtnKind::Primary)
                                            } else {
                                                ("Tắt MPO", false, BtnKind::Secondary)
                                            };
                                            if bankdash_btn(
                                                ui,
                                                "bd_mpo_btn",
                                                None,
                                                lbl,
                                                kind,
                                                egui::vec2(0.0, 28.0),
                                                pal,
                                            )
                                            .on_hover_text("Cập nhật Registry DWM OverlayTestMode (cần khởi động lại PC)")
                                            .clicked()
                                            {
                                                set_mpo_enabled(target_on);
                                                self.mpo_disabled = !target_on;
                                                self.show_toast("Đã cập nhật Windows MPO — khởi động lại PC để áp dụng.", false);
                                            }
                                        });
                                    });

                                    ui.add_space(10.0);
                                    ui.label(
                                        egui::RichText::new("Zero-Copy iGPU Capture (ưu tiên DWM -7) · Ẩn khay ngủ hoàn toàn 0.0% CPU/GPU.")
                                            .size(10.8)
                                            .color(pal.ink_2),
                                    );
                                });
                        },
                    );
                },
            );

            ui.add_space(col_gap);

            // Right: Màn hình ảo thứ 3 (VDD) & Tường lửa + Nhật ký hệ thống
            ui.allocate_ui_with_layout(
                egui::vec2(right_w, col_h + 32.0),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_min_width(right_w);
                    ui.set_max_width(right_w);
                    section_title(ui, "Màn hình ảo thứ 3 (VDD) & Tường lửa", pal);
                    ui.add_space(10.0);

                    bankdash_card(
                        ui,
                        "sys_right_v62",
                        pal,
                        col_h,
                        egui::Margin::same(20),
                        |ui| {
                            let inner_w = (right_w - 40.0).max(260.0);
                            ui.set_min_width(inner_w);
                            ui.set_max_width(inner_w);
                            let scroll_h = (col_h - 40.0).max(200.0);
                            egui::ScrollArea::vertical()
                                .id_salt("sys_right_scroll_v62")
                                .max_width(inner_w)
                                .max_height(scroll_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.set_max_width(inner_w);

                                    // Clean Driver Health Row with Pastel Medallion
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 12.0;
                                        let (mr, _) = ui.allocate_exact_size(egui::vec2(40.0, 40.0), egui::Sense::hover());
                                        paint_medallion(
                                            ui.painter(),
                                            mr.center(),
                                            40.0,
                                            Icon::Monitor,
                                            if vdd.healthy { MedallionTone::Mint } else { MedallionTone::Amber },
                                            pal,
                                        );
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 1.5;
                                            ui.label(text_semibold("Virtual Display Driver (Màn 3)", 12.5, pal.ink));
                                            let gpu_note = vdd
                                                .integrated_gpu
                                                .as_deref()
                                                .map(|g| format!("iGPU cố định: {}", g))
                                                .unwrap_or_else(|| "Tự giám sát chống Code 43".to_string());
                                            ui.label(egui::RichText::new(gpu_note).size(11.0).color(pal.ink_2));
                                        });
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.label(text_semibold(
                                                &vdd.status_label,
                                                11.6,
                                                if vdd.healthy { pal.ok } else { pal.warn },
                                            ));
                                        });
                                    });

                                    ui.add_space(12.0);
                                    // Attach/Detach Màn 3 + Quick Resolution Chips
                                    if let Some(vstate) = self.vdd_display_state {
                                        let (t_lbl, t_kind) = if vstate.attached {
                                            ("Ngắt Màn 3 ảo khỏi Windows (Gọn 2 màn)", BtnKind::DangerSoft)
                                        } else {
                                            ("Bật lại Màn 3 ảo (2048×1536 · 60Hz)", BtnKind::Teal)
                                        };
                                        if bankdash_btn(
                                            ui,
                                            "bd_sys_vdd_tgl",
                                            Some(Icon::Monitor),
                                            t_lbl,
                                            t_kind,
                                            egui::vec2(inner_w, 36.0),
                                            pal,
                                        )
                                        .clicked()
                                        {
                                            if vstate.attached {
                                                self.detach_vdd_now();
                                            } else {
                                                self.attach_vdd_now();
                                            }
                                        }

                                        if vstate.attached {
                                            ui.add_space(8.0);
                                            ui.horizontal(|ui| {
                                                ui.label(egui::RichText::new("Độ phân giải:").size(11.4).color(pal.ink_2));
                                                let cur_hz = vstate.hz.max(60);
                                                for (rw, rh, lbl) in [
                                                    (2048u32, 1536u32, "2048×1536"),
                                                    (1920, 1080, "1920×1080"),
                                                    (1600, 1200, "1600×1200"),
                                                ] {
                                                    let act = vstate.width == rw && vstate.height == rh;
                                                    if bankdash_btn(
                                                        ui,
                                                        &format!("bd_res_{}x{}", rw, rh),
                                                        None,
                                                        lbl,
                                                        if act { BtnKind::Primary } else { BtnKind::Secondary },
                                                        egui::vec2(0.0, 26.0),
                                                        pal,
                                                    )
                                                    .clicked()
                                                    {
                                                        match set_vdd_resolution(rw, rh, cur_hz) {
                                                            Ok(m) => {
                                                                std::thread::sleep(Duration::from_millis(140));
                                                                self.engine.refresh_monitors();
                                                                self.vdd_display_state = self.engine.refresh_vdd_display_state();
                                                                self.cfg.vdd_saved_w = rw;
                                                                self.cfg.vdd_saved_h = rh;
                                                                self.save_cfg();
                                                                self.show_toast(m, false);
                                                            }
                                                            Err(e) => self.show_toast(e, true),
                                                        }
                                                    }
                                                }
                                            });
                                        }
                                        ui.add_space(6.0);
                                    }

                                    // Primary Cobalt Code 43 Repair CTA
                                    if bankdash_btn(
                                        ui,
                                        "bd_vdd_repair",
                                        Some(Icon::Bolt),
                                        "Khởi động lại Màn 3 ảo (Tự sửa Code 43)",
                                        BtnKind::Primary,
                                        egui::vec2(inner_w, 36.0),
                                        pal,
                                    )
                                    .clicked()
                                    {
                                        repair_vdd_driver(
                                            &self.root_dir,
                                            &vdd.instance_id,
                                            vdd.integrated_gpu.as_deref(),
                                        );
                                        self.show_toast("Đang tự Disable -> Enable Virtual Display Driver...", false);
                                    }

                                    ui.add_space(6.0);
                                    if bankdash_toggle(
                                        ui,
                                        "bd_sys_auto_vdd",
                                        &mut self.cfg.auto_toggle_vdd_with_app,
                                        "Tự bật Màn 3 khi mở app & tự tắt khi Thoát hẳn",
                                        None,
                                        pal,
                                    ) {
                                        self.save_cfg();
                                    }

                                    ui.add_space(8.0);
                                    // Clean 2-up Utility Buttons
                                    let half = ((inner_w - 8.0) * 0.5).max(110.0);
                                    if let Some(gpu) = &vdd.integrated_gpu {
                                        ui.horizontal(|ui| {
                                            if bankdash_btn(
                                                ui,
                                                "bd_pin_igpu",
                                                Some(Icon::Cpu),
                                                "Gắn cố định iGPU",
                                                BtnKind::Secondary,
                                                egui::vec2(half, 32.0),
                                                pal,
                                            )
                                            .clicked()
                                            {
                                                let ok = pin_vdd_xml_to_igpu(&self.root_dir, gpu);
                                                self.show_toast(
                                                    if ok {
                                                        format!("Đã gắn cố định vdd_settings.xml vào {}.", gpu)
                                                    } else {
                                                        format!("vdd_settings.xml đã gắn sẵn vào {}.", gpu)
                                                    },
                                                    false,
                                                );
                                            }
                                            ui.add_space(8.0);
                                            if bankdash_btn(
                                                ui,
                                                "bd_sys_fw",
                                                Some(Icon::Shield),
                                                "Mở Tường lửa",
                                                BtnKind::Secondary,
                                                egui::vec2(half, 32.0),
                                                pal,
                                            )
                                            .clicked()
                                            {
                                                self.open_windows_firewall();
                                            }
                                        });
                                        ui.add_space(8.0);
                                    } else {
                                        if bankdash_btn(
                                            ui,
                                            "bd_sys_fw_full",
                                            Some(Icon::Shield),
                                            "Mở tường lửa Windows (8585 / 8587 / 8588)",
                                            BtnKind::Secondary,
                                            egui::vec2(inner_w, 32.0),
                                            pal,
                                        )
                                        .clicked()
                                        {
                                            self.open_windows_firewall();
                                        }
                                        ui.add_space(8.0);
                                    }

                                    ui.horizontal(|ui| {
                                        if bankdash_btn(
                                            ui,
                                            "bd_vdd_ctrl",
                                            Some(Icon::Sliders),
                                            "Mở VDD Control",
                                            BtnKind::Secondary,
                                            egui::vec2(half, 32.0),
                                            pal,
                                        )
                                        .clicked()
                                        {
                                            let vdd_exe = self.root_dir.join("bin").join("VDD-Control").join("VDD Control.exe");
                                            if let (Some(f), Some(d)) =
                                                (vdd_exe.to_str(), vdd_exe.parent().and_then(|p| p.to_str()))
                                            {
                                                shell_execute("runas", f, "", d);
                                                self.show_toast("Đã mở VDD Control.", false);
                                            }
                                        }
                                        ui.add_space(8.0);
                                        if bankdash_btn(
                                            ui,
                                            "bd_win_disp",
                                            Some(Icon::External),
                                            "Display Settings",
                                            BtnKind::Secondary,
                                            egui::vec2(half, 32.0),
                                            pal,
                                        )
                                        .clicked()
                                        {
                                            shell_execute("open", "ms-settings:display", "", "");
                                        }
                                    });

                                    ui.add_space(10.0);
                                    // Collapsible Clean System Logs Drawer
                                    let log_entries: Vec<String> =
                                        lock_tunnel(&self.tunnel_state)
                                            .history
                                            .iter()
                                            .cloned()
                                            .collect();
                                    ui.horizontal(|ui| {
                                        let lbl = if self.show_logs_panel {
                                            format!("Ẩn nhật ký ({})", log_entries.len())
                                        } else {
                                            format!("Nhật ký hệ thống ({})", log_entries.len())
                                        };
                                        if bankdash_btn(
                                            ui,
                                            "bd_toggle_logs",
                                            Some(Icon::Terminal),
                                            &lbl,
                                            BtnKind::Ghost,
                                            egui::vec2(0.0, 28.0),
                                            pal,
                                        )
                                        .clicked()
                                        {
                                            self.show_logs_panel = !self.show_logs_panel;
                                        }
                                        if self.show_logs_panel {
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                if bankdash_btn(
                                                    ui,
                                                    "bd_copy_logs",
                                                    Some(Icon::Copy),
                                                    "Copy log",
                                                    BtnKind::Ghost,
                                                    egui::vec2(0.0, 26.0),
                                                    pal,
                                                )
                                                .clicked()
                                                {
                                                    ctx.copy_text(log_entries.join("\n"));
                                                    self.show_toast("Đã sao chép nhật ký hệ thống.", false);
                                                }
                                            });
                                        }
                                    });

                                    if self.show_logs_panel {
                                        ui.add_space(6.0);
                                        let bg_idx = ui.painter().add(egui::Shape::Noop);
                                        let log_resp = egui::Frame::NONE
                                            .inner_margin(egui::Margin::same(10))
                                            .show(ui, |ui| {
                                                ui.set_width((inner_w - 20.0).max(200.0));
                                                egui::ScrollArea::vertical()
                                                    .id_salt("bd_logs_scroll")
                                                    .max_height(128.0)
                                                    .stick_to_bottom(true)
                                                    .show(ui, |ui| {
                                                        for (li, entry) in log_entries.iter().enumerate() {
                                                            ui.label(
                                                                egui::RichText::new(format!("[{:02}] {}", li + 1, entry))
                                                                    .size(10.5)
                                                                    .monospace()
                                                                    .color(if li + 1 == log_entries.len() { pal.ink } else { pal.ink_2 }),
                                                            );
                                                        }
                                                    });
                                            });
                                        let lr = log_resp.response.rect;
                                        ui.painter().set(
                                            bg_idx,
                                            egui::Shape::mesh(crate::ui_theme::smooth_rounded_mesh(
                                                lr,
                                                12.0,
                                                pal.surface_2,
                                                pal.surface_2,
                                                None,
                                                Some((1.0, pal.border)),
                                                ui.ctx().pixels_per_point(),
                                            )),
                                        );
                                    }
                                });
                        },
                    );
                },
            );
        });
    }
}
