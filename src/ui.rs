use std::f32::consts::{FRAC_PI_2, TAU};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontData, FontDefinitions, FontFamily, FontId,
    Mesh, Painter, PointerButton, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
    ViewportCommand, epaint::Shadow,
};

use crate::autoclean::{AutoCleanDecision, AutoCleanGuard, AutoCleanStatus};
use crate::config::{AppConfig, VALID_THRESHOLDS};
use crate::icon::{HEADER_ICON_RGBA, HEADER_ICON_SIZE};
use crate::memory::{
    CpuSampler, MemorySnapshot, PurgeStep, StepStatus, bytes_to_gb, enable_kernel_privileges,
    execute_purge_step, execute_safe_standby_clean, is_elevated, query_memory,
    trim_self_working_set,
};
use crate::tray::{TrayCommand, TrayController};

pub const WINDOW_WIDTH: f32 = 325.0;
pub const WINDOW_HEIGHT: f32 = 545.0;
const WINDOW_RADIUS: f32 = 19.0;

const BRAND_FONT_OTF: &[u8] = include_bytes!("../assets/DarkestCurse.otf");

#[derive(Clone, Copy)]
struct ThemePalette {
    bg_top: Color32,
    bg_bottom: Color32,
    window_border: Color32,
    card_fill: Color32,
    card_border: Color32,
    card_shadow: Color32,
    badge_bg: Color32,
    badge_text: Color32,
    btn_fill: Color32,
    btn_hover: Color32,
    btn_active: Color32,
    btn_border: Color32,
    btn_shadow: Color32,
    text_primary: Color32,
    text_dark: Color32,
    text_subtitle: Color32,
    text_muted: Color32,
    bar_track: Color32,
    bar_fill: Color32,
    pill_track: Color32,
    pill_active_bg: Color32,
    pill_active_text: Color32,
    pill_hover_bg: Color32,
    pill_text: Color32,
    toggle_off: Color32,
    toggle_on: Color32,
    toggle_knob: Color32,
    cta_fill: Color32,
    cta_hover: Color32,
    cta_active: Color32,
    cta_purging: Color32,
    cta_text: Color32,
    cta_border: Color32,
    cta_shadow: Color32,
    dot_ready: Color32,
    accent_running: Color32,
    accent_done_dot: Color32,
    accent_done_text: Color32,
    accent_warn_dot: Color32,
    accent_warn_text: Color32,
    accent_cpu_dot: Color32,
    accent_cpu_text: Color32,
    accent_err_dot: Color32,
    accent_err_text: Color32,
    footer_warn: Color32,
}

impl ThemePalette {
    const fn light() -> Self {
        Self {
            bg_top: Color32::from_rgb(245, 247, 250),
            bg_bottom: Color32::from_rgb(230, 236, 243),
            window_border: Color32::from_rgb(209, 218, 229),
            // rgba(252, 253, 255, 228) premultiplied = (225, 226, 228, 228)
            card_fill: Color32::from_rgba_premultiplied(225, 226, 228, 228),
            card_border: Color32::from_rgb(218, 226, 236),
            // rgba(15, 23, 42, 14) premultiplied = (1, 1, 2, 14)
            card_shadow: Color32::from_rgba_premultiplied(1, 1, 2, 14),
            badge_bg: Color32::from_rgb(226, 232, 240),
            badge_text: Color32::from_rgb(51, 65, 85),
            btn_fill: Color32::WHITE,
            btn_hover: Color32::from_rgb(241, 245, 249),
            btn_active: Color32::from_rgb(226, 232, 240),
            btn_border: Color32::from_rgb(226, 232, 240),
            btn_shadow: Color32::from_rgba_premultiplied(1, 1, 2, 14),
            text_primary: Color32::from_rgb(15, 23, 42),
            text_dark: Color32::from_rgb(30, 41, 59),
            text_subtitle: Color32::from_rgb(71, 85, 105),
            text_muted: Color32::from_rgb(100, 116, 139),
            bar_track: Color32::from_rgb(217, 224, 233),
            bar_fill: Color32::from_rgb(24, 36, 56),
            pill_track: Color32::from_rgb(233, 238, 245),
            pill_active_bg: Color32::from_rgb(19, 30, 48),
            pill_active_text: Color32::WHITE,
            pill_hover_bg: Color32::from_rgb(220, 228, 238),
            pill_text: Color32::from_rgb(71, 85, 105),
            toggle_off: Color32::from_rgb(203, 213, 225),
            toggle_on: Color32::from_rgb(16, 185, 129),
            toggle_knob: Color32::WHITE,
            cta_fill: Color32::from_rgb(19, 30, 48),
            cta_hover: Color32::from_rgb(29, 44, 69),
            cta_active: Color32::from_rgb(11, 18, 32),
            cta_purging: Color32::from_rgb(38, 53, 77),
            cta_text: Color32::WHITE,
            cta_border: Color32::from_rgba_premultiplied(24, 24, 24, 24),
            cta_shadow: Color32::from_rgba_premultiplied(2, 3, 6, 38),
            dot_ready: Color32::from_rgb(148, 163, 184),
            accent_running: Color32::from_rgb(37, 99, 235),
            accent_done_dot: Color32::from_rgb(16, 185, 129),
            accent_done_text: Color32::from_rgb(5, 150, 105),
            accent_warn_dot: Color32::from_rgb(245, 158, 11),
            accent_warn_text: Color32::from_rgb(180, 83, 9),
            accent_cpu_dot: Color32::from_rgb(249, 115, 22),
            accent_cpu_text: Color32::from_rgb(194, 65, 12),
            accent_err_dot: Color32::from_rgb(239, 68, 68),
            accent_err_text: Color32::from_rgb(220, 38, 38),
            footer_warn: Color32::from_rgb(180, 83, 9),
        }
    }

    const fn dark() -> Self {
        Self {
            bg_top: Color32::from_rgb(18, 22, 29),
            bg_bottom: Color32::from_rgb(14, 17, 22), // #0E1116 matte obsidian
            window_border: Color32::from_rgb(38, 45, 56), // #262D38
            card_fill: Color32::from_rgb(22, 27, 34), // #161B22 charcoal
            card_border: Color32::from_rgb(38, 45, 56), // #262D38
            card_shadow: Color32::from_rgba_premultiplied(0, 0, 0, 72),
            badge_bg: Color32::from_rgb(33, 40, 52),
            badge_text: Color32::from_rgb(148, 163, 184), // #94A3B8
            btn_fill: Color32::from_rgb(22, 27, 34),
            btn_hover: Color32::from_rgb(33, 40, 52),
            btn_active: Color32::from_rgb(43, 52, 67),
            btn_border: Color32::from_rgb(38, 45, 56),
            btn_shadow: Color32::from_rgba_premultiplied(0, 0, 0, 56),
            text_primary: Color32::from_rgb(241, 245, 249), // #F1F5F9 bright silver-white
            text_dark: Color32::from_rgb(226, 232, 240),
            text_subtitle: Color32::from_rgb(148, 163, 184), // #94A3B8 muted steel
            text_muted: Color32::from_rgb(138, 152, 172),
            bar_track: Color32::from_rgb(34, 41, 52),
            bar_fill: Color32::from_rgb(241, 245, 249),
            pill_track: Color32::from_rgb(15, 19, 25),
            pill_active_bg: Color32::from_rgb(241, 245, 249),
            pill_active_text: Color32::from_rgb(14, 17, 22),
            pill_hover_bg: Color32::from_rgb(30, 37, 48),
            pill_text: Color32::from_rgb(148, 163, 184),
            toggle_off: Color32::from_rgb(48, 56, 70),
            toggle_on: Color32::from_rgb(16, 185, 129),
            toggle_knob: Color32::from_rgb(248, 250, 252),
            cta_fill: Color32::from_rgb(241, 245, 249),
            cta_hover: Color32::from_rgb(255, 255, 255),
            cta_active: Color32::from_rgb(203, 213, 225),
            cta_purging: Color32::from_rgb(148, 163, 184),
            cta_text: Color32::from_rgb(14, 17, 22),
            cta_border: Color32::from_rgba_premultiplied(36, 36, 36, 36),
            cta_shadow: Color32::from_rgba_premultiplied(0, 0, 0, 90),
            dot_ready: Color32::from_rgb(100, 116, 139),
            accent_running: Color32::from_rgb(96, 165, 250),
            accent_done_dot: Color32::from_rgb(52, 211, 153),
            accent_done_text: Color32::from_rgb(52, 211, 153),
            accent_warn_dot: Color32::from_rgb(251, 191, 36),
            accent_warn_text: Color32::from_rgb(251, 191, 36),
            accent_cpu_dot: Color32::from_rgb(251, 146, 60),
            accent_cpu_text: Color32::from_rgb(251, 146, 60),
            accent_err_dot: Color32::from_rgb(248, 113, 113),
            accent_err_text: Color32::from_rgb(248, 113, 113),
            footer_warn: Color32::from_rgb(251, 191, 36),
        }
    }
}

struct SharedState {
    snapshot: MemorySnapshot,
    cpu_pct: f32,
    steps: [StepStatus; 5],
    purging: bool,
    status_line: String,
    elevated: bool,
    autoclean: AutoCleanGuard,
    dark_mode: bool,
}

impl SharedState {
    fn to_config(&self) -> AppConfig {
        AppConfig {
            auto_clean: self.autoclean.enabled,
            threshold: self.autoclean.threshold,
            dark_mode: self.dark_mode,
        }
    }
}

pub struct RamXApp {
    state: Arc<Mutex<SharedState>>,
    stop_monitor: Arc<AtomicBool>,
    tray: TrayController,
    logo_tex: egui::TextureHandle,
    display_pct: f32,
    toggle_anim: f32,
    last_frame_time: Instant,
    hwnd_bound: bool,
    startup_frames: u8,
}

impl RamXApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_fonts(&cc.egui_ctx);
        let cfg = AppConfig::load();
        setup_visuals(&cc.egui_ctx, cfg.dark_mode);

        let elevated = is_elevated();
        let _ = enable_kernel_privileges();
        let initial_snap = query_memory();

        let status_line = if elevated {
            "Kernel ready. Click to purge all 5 memory lists.".to_string()
        } else {
            "Limited mode — run as Administrator for kernel purge.".to_string()
        };

        let state = Arc::new(Mutex::new(SharedState {
            snapshot: initial_snap,
            cpu_pct: 0.0,
            steps: std::array::from_fn(|_| StepStatus::Ready),
            purging: false,
            status_line,
            elevated,
            autoclean: AutoCleanGuard::new(cfg.auto_clean, cfg.threshold),
            dark_mode: cfg.dark_mode,
        }));

        let tray = TrayController::new(cc.egui_ctx.clone(), cfg.auto_clean, cfg.threshold);
        let stop_monitor = Arc::new(AtomicBool::new(false));

        // Lightweight 1-second background polling loop (pure std::thread, zero async runtime).
        // Samples RAM + Win32 GetSystemTimes CPU load and runs the Safe Auto-Clean Guard.
        // While hidden to tray, skips all UI repaints (zero OpenGL overhead) unless the
        // integer RAM % changes so the tray tooltip stays live via `App::logic`.
        {
            let state_bg = Arc::clone(&state);
            let stop_bg = Arc::clone(&stop_monitor);
            let tray_shared = Arc::clone(&tray.shared);
            let ctx_bg = cc.egui_ctx.clone();

            thread::spawn(move || {
                let mut cpu_sampler = CpuSampler::new();
                let mut last_hidden_pct = initial_snap.used_percent.round() as u32;

                while !stop_bg.load(Ordering::Relaxed) {
                    thread::sleep(Duration::from_secs(1));
                    if stop_bg.load(Ordering::Relaxed) {
                        break;
                    }

                    let snap = query_memory();
                    let cpu_pct = cpu_sampler.sample();
                    let now = Instant::now();

                    let should_auto_clean = {
                        let Ok(mut st) = state_bg.lock() else {
                            continue;
                        };
                        st.snapshot = snap;
                        st.cpu_pct = cpu_pct;
                        let manual_busy = st.purging;
                        matches!(
                            st.autoclean
                                .evaluate(now, snap.used_percent, cpu_pct, manual_busy),
                            AutoCleanDecision::TriggerSafeClean
                        )
                    };

                    if should_auto_clean {
                        let report = execute_safe_standby_clean();
                        let after = query_memory();
                        let finish_now = Instant::now();

                        if let Ok(mut st) = state_bg.lock() {
                            st.snapshot = after;
                            st.autoclean.record_auto_clean(finish_now);
                            if !st.purging {
                                st.steps = [
                                    StepStatus::Ready,
                                    StepStatus::Ready,
                                    StepStatus::Ready,
                                    if report.steps_ok >= 1 {
                                        StepStatus::Done
                                    } else {
                                        StepStatus::Failed("Privilege required".to_string())
                                    },
                                    if report.steps_ok >= 2 {
                                        StepStatus::Done
                                    } else {
                                        StepStatus::Failed("Privilege required".to_string())
                                    },
                                ];
                                if report.freed_standby_bytes >= 5 * 1024 * 1024 {
                                    st.status_line = format!(
                                        "Auto-cleaned {:.2} GB standby (Safe Mode) • {} ms",
                                        bytes_to_gb(report.freed_standby_bytes),
                                        report.elapsed_ms
                                    );
                                } else {
                                    st.status_line = format!(
                                        "Safe standby clean complete • {} ms",
                                        report.elapsed_ms
                                    );
                                }
                            }
                        }

                        if !tray_shared.is_hidden() {
                            ctx_bg.request_repaint();
                        } else {
                            let new_pct = after.used_percent.round() as u32;
                            if new_pct != last_hidden_pct {
                                last_hidden_pct = new_pct;
                                ctx_bg.request_repaint();
                            }
                        }
                        continue;
                    }

                    if !tray_shared.is_hidden() {
                        ctx_bg.request_repaint();
                    } else {
                        // Zero UI/GL pass while hidden: only wake App::logic when the integer %
                        // changes so the system tray tooltip stays fresh with negligible CPU.
                        let curr_pct = snap.used_percent.round() as u32;
                        if curr_pct != last_hidden_pct {
                            last_hidden_pct = curr_pct;
                            ctx_bg.request_repaint();
                        }
                    }
                }
            });
        }

        let logo_image = egui::ColorImage::from_rgba_unmultiplied(
            [HEADER_ICON_SIZE as usize, HEADER_ICON_SIZE as usize],
            HEADER_ICON_RGBA,
        );
        let logo_tex = cc.egui_ctx.load_texture(
            "ramx_header_logo",
            logo_image,
            egui::TextureOptions::LINEAR,
        );

        let mut app = Self {
            state,
            stop_monitor,
            tray,
            logo_tex,
            display_pct: initial_snap.used_percent,
            toggle_anim: if cfg.auto_clean { 1.0 } else { 0.0 },
            last_frame_time: Instant::now(),
            hwnd_bound: false,
            startup_frames: 0,
        };

        app.sync_tray_tooltip(&initial_snap);
        app
    }

    fn sync_tray_tooltip(&mut self, snap: &MemorySnapshot) {
        let pct = snap.used_percent.round() as u32;
        let tip = format!(
            "RAM X V2 • {}% ({:.2} / {:.2} GB)",
            pct,
            snap.in_use_gb(),
            snap.total_gb()
        );
        self.tray.update_tooltip(&tip);
    }

    fn persist_and_sync_tray(&mut self) {
        let cfg = self.state.lock().ok().map(|st| st.to_config());
        if let Some(cfg) = cfg {
            cfg.save();
            self.tray.sync_autoclean_label(cfg.auto_clean, cfg.threshold);
        }
    }

    fn toggle_auto_clean(&mut self, ctx: &egui::Context) {
        if let Ok(mut st) = self.state.lock() {
            let next = !st.autoclean.enabled;
            st.autoclean.set_enabled(next, Instant::now());
        }
        self.persist_and_sync_tray();
        if !self.tray.shared.is_hidden() {
            ctx.request_repaint();
        }
    }

    fn set_threshold(&mut self, threshold: u8, ctx: &egui::Context) {
        if let Ok(mut st) = self.state.lock() {
            st.autoclean.set_threshold(threshold);
        }
        self.persist_and_sync_tray();
        ctx.request_repaint();
    }

    fn toggle_theme(&mut self, ctx: &egui::Context) {
        let new_dark = if let Ok(mut st) = self.state.lock() {
            st.dark_mode = !st.dark_mode;
            st.dark_mode
        } else {
            return;
        };
        setup_visuals(ctx, new_dark);
        self.persist_and_sync_tray();
        ctx.request_repaint();
    }

    fn start_quick_safe_clean(&self, ctx: &egui::Context) {
        {
            let Ok(st) = self.state.lock() else {
                return;
            };
            if st.purging {
                return;
            }
        }

        let state_bg = Arc::clone(&self.state);
        let ctx_bg = ctx.clone();

        thread::spawn(move || {
            let report = execute_safe_standby_clean();
            let after = query_memory();

            if let Ok(mut st) = state_bg.lock() {
                st.snapshot = after;
                if !st.purging {
                    st.steps = [
                        StepStatus::Ready,
                        StepStatus::Ready,
                        StepStatus::Ready,
                        if report.steps_ok >= 1 {
                            StepStatus::Done
                        } else {
                            StepStatus::Failed("Privilege required".to_string())
                        },
                        if report.steps_ok >= 2 {
                            StepStatus::Done
                        } else {
                            StepStatus::Failed("Privilege required".to_string())
                        },
                    ];
                    if report.steps_ok == 0 {
                        st.status_line = "Safe clean denied. Run as Administrator.".to_string();
                    } else if report.freed_standby_bytes >= 5 * 1024 * 1024 {
                        st.status_line = format!(
                            "Quick Safe Clean freed {:.2} GB standby • {} ms",
                            bytes_to_gb(report.freed_standby_bytes),
                            report.elapsed_ms
                        );
                    } else {
                        st.status_line =
                            format!("Quick Safe Clean completed • {} ms", report.elapsed_ms);
                    }
                }
            }
            ctx_bg.request_repaint();
        });
    }

    fn start_purge(&self, ctx: &egui::Context, silent: bool) {
        {
            let Ok(mut st) = self.state.lock() else {
                return;
            };
            if st.purging {
                return;
            }
            st.purging = true;
            st.steps = std::array::from_fn(|_| StepStatus::Ready);
            st.status_line = "Elevating kernel token privileges...".to_string();
        }

        ctx.request_repaint();

        let state_bg = Arc::clone(&self.state);
        let ctx_bg = ctx.clone();

        thread::spawn(move || {
            let _ = enable_kernel_privileges();
            let before = query_memory();
            let mut kernel_elapsed = Duration::ZERO;
            let mut succeeded = 0usize;

            for (idx, &step) in PurgeStep::ALL.iter().enumerate() {
                if let Ok(mut st) = state_bg.lock() {
                    st.steps[idx] = StepStatus::Running;
                    st.status_line = format!("Step {}/5: {}...", idx + 1, step.label());
                }
                ctx_bg.request_repaint();

                let step_start = Instant::now();
                let res = execute_purge_step(step);
                let step_dur = step_start.elapsed();
                kernel_elapsed += step_dur;

                if !silent {
                    let min_visual = Duration::from_millis(55);
                    if step_dur < min_visual {
                        thread::sleep(min_visual - step_dur);
                    }
                }

                let live = query_memory();
                if let Ok(mut st) = state_bg.lock() {
                    st.snapshot = live;
                    match res {
                        Ok(()) => {
                            st.steps[idx] = StepStatus::Done;
                            succeeded += 1;
                        }
                        Err(err) => {
                            st.steps[idx] = StepStatus::Failed(err);
                        }
                    }
                }
                ctx_bg.request_repaint();
            }

            trim_self_working_set();
            let after = query_memory();
            let total_ms = kernel_elapsed.as_millis().max(1);

            let freed_in_use = before.in_use_bytes.saturating_sub(after.in_use_bytes);
            let freed_standby = before.standby_bytes.saturating_sub(after.standby_bytes);
            let before_pct = before.used_percent.round() as u32;
            let after_pct = after.used_percent.round() as u32;

            let summary = if succeeded == 0 {
                "Purge denied. Launch RAM X V2 as Administrator.".to_string()
            } else if freed_in_use >= 10 * 1024 * 1024 {
                format!(
                    "Purged! Freed {:.2} GB ({}% → {}%) • {} ms",
                    bytes_to_gb(freed_in_use),
                    before_pct,
                    after_pct,
                    total_ms
                )
            } else if freed_standby >= 10 * 1024 * 1024 {
                format!(
                    "Purged! Flushed {:.2} GB standby • {} ms",
                    bytes_to_gb(freed_standby),
                    total_ms
                )
            } else if succeeded < 5 {
                format!("Completed {}/5 kernel lists • {} ms", succeeded, total_ms)
            } else {
                format!("All 5 kernel lists purged • {} ms", total_ms)
            };

            if let Ok(mut st) = state_bg.lock() {
                st.snapshot = after;
                st.purging = false;
                st.status_line = summary;
            }
            ctx_bg.request_repaint();
        });
    }
}

impl eframe::App for RamXApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.hwnd_bound && self.tray.shared.try_resolve_hwnd().is_some() {
            self.hwnd_bound = true;
        }

        // Process tray menu commands cleanly even while the window is hidden.
        while let Some(cmd) = self.tray.shared.pop_command() {
            match cmd {
                TrayCommand::QuickSafeClean => {
                    self.start_quick_safe_clean(ctx);
                }
                TrayCommand::TriggerPurge => {
                    let silent = self.tray.shared.is_hidden();
                    self.start_purge(ctx, silent);
                }
                TrayCommand::ToggleAutoClean => {
                    self.toggle_auto_clean(ctx);
                }
                TrayCommand::Exit => {
                    self.stop_monitor.store(true, Ordering::Relaxed);
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }

        let snap_and_ac = self
            .state
            .lock()
            .ok()
            .map(|st| (st.snapshot, st.autoclean.enabled, st.autoclean.threshold));

        if let Some((snap, ac_on, ac_thresh)) = snap_and_ac {
            self.sync_tray_tooltip(&snap);
            self.tray.sync_autoclean_label(ac_on, ac_thresh);
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // Trim one-time OpenGL/font initialization pages from our own working set right after first render.
        if self.startup_frames < 3 {
            self.startup_frames += 1;
            if self.startup_frames == 3 {
                trim_self_working_set();
            }
        }

        let now = Instant::now();
        let dt = now.duration_since(self.last_frame_time).as_secs_f32().min(0.1);
        self.last_frame_time = now;

        let (
            snapshot,
            cpu_pct,
            steps,
            purging,
            status_line,
            elevated,
            ac_enabled,
            ac_threshold,
            ac_status,
            dark_mode,
        ) = {
            let st = self.state.lock().unwrap();
            (
                st.snapshot,
                st.cpu_pct,
                st.steps.clone(),
                st.purging,
                st.status_line.clone(),
                st.elevated,
                st.autoclean.enabled,
                st.autoclean.threshold,
                st.autoclean.current_status(now, st.cpu_pct),
                st.dark_mode,
            )
        };

        let palette = if dark_mode {
            ThemePalette::dark()
        } else {
            ThemePalette::light()
        };

        // Smooth animated hero gauge + iOS toggle switch interpolation.
        let target_pct = snapshot.used_percent.clamp(0.0, 100.0);
        let pct_diff = target_pct - self.display_pct;
        if pct_diff.abs() > 0.04 {
            let alpha = 1.0 - (-10.0 * dt).exp();
            self.display_pct += pct_diff * alpha;
            ctx.request_repaint();
        } else {
            self.display_pct = target_pct;
        }

        let target_toggle = if ac_enabled { 1.0 } else { 0.0 };
        let toggle_diff = target_toggle - self.toggle_anim;
        if toggle_diff.abs() > 0.01 {
            let alpha = 1.0 - (-18.0 * dt).exp();
            self.toggle_anim += toggle_diff * alpha;
            ctx.request_repaint();
        } else {
            self.toggle_anim = target_toggle;
        }

        if purging {
            ctx.request_repaint_after(Duration::from_millis(32));
        }

        // Keyboard shortcuts while focused.
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.tray.shared.hide_to_tray();
        } else if !purging
            && ctx.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space))
        {
            self.start_purge(&ctx, false);
        }

        let mut want_toggle_theme = false;
        let mut want_toggle_autoclean = false;
        let mut want_threshold: Option<u8> = None;

        egui::CentralPanel::no_frame().show(ui, |ui| {
            let full_rect = ui.max_rect();
            let outer_rect = full_rect.shrink(0.5);
            let painter = ui.painter().clone();

            // 1. Rounded 22px macOS-style outer window with smooth vertical gradient & crisp 1px border.
            paint_rounded_vertical_gradient(
                &painter,
                outer_rect.shrink(0.5),
                WINDOW_RADIUS - 0.5,
                palette.bg_top,
                palette.bg_bottom,
            );
            painter.rect_stroke(
                outer_rect,
                CornerRadius::same(WINDOW_RADIUS as u8),
                Stroke::new(1.0, palette.window_border),
                StrokeKind::Inside,
            );
            // Subtle inner top sheen in Dark Mode for smooth macOS dark glass polish.
            if dark_mode {
                let sheen_y = outer_rect.top() + 1.25;
                painter.line_segment(
                    [
                        Pos2::new(outer_rect.left() + WINDOW_RADIUS, sheen_y),
                        Pos2::new(outer_rect.right() - WINDOW_RADIUS, sheen_y),
                    ],
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 18)),
                );
            }

            let pad_x = 14.0;
            let content_w = outer_rect.width() - pad_x * 2.0;
            let content_left = outer_rect.left() + pad_x;

            // 2. Top-Right Controls: Theme Toggle + macOS Circular Traffic-Light Buttons (12px dots, 7px gap).
            let header_center_y = outer_rect.top() + 28.0;
            let dot_diam = 12.0;
            let dot_gap = 7.0;

            let close_dot_rect = Rect::from_center_size(
                Pos2::new(outer_rect.right() - pad_x - dot_diam * 0.5, header_center_y),
                Vec2::splat(dot_diam),
            );
            let min_dot_rect = Rect::from_center_size(
                Pos2::new(
                    close_dot_rect.left() - dot_gap - dot_diam * 0.5,
                    header_center_y,
                ),
                Vec2::splat(dot_diam),
            );

            let theme_size = 22.0;
            let theme_rect = Rect::from_center_size(
                Pos2::new(
                    min_dot_rect.left() - 9.0 - theme_size * 0.5,
                    header_center_y,
                ),
                Vec2::splat(theme_size),
            );

            // Draggable header + hero background zones (clear of Theme & Traffic-Light controls).
            let header_rect = Rect::from_min_max(
                Pos2::new(outer_rect.left(), outer_rect.top()),
                Pos2::new(theme_rect.left() - 5.0, outer_rect.top() + 50.0),
            );
            let hero_drag_rect = Rect::from_min_size(
                Pos2::new(outer_rect.left(), outer_rect.top() + 50.0),
                Vec2::new(outer_rect.width(), 92.0),
            );
            let header_drag = ui.interact(
                header_rect,
                ui.scope_id().with("header_drag"),
                Sense::click_and_drag(),
            );
            let hero_drag = ui.interact(
                hero_drag_rect,
                ui.scope_id().with("hero_drag"),
                Sense::click_and_drag(),
            );
            if header_drag.drag_started_by(PointerButton::Primary)
                || hero_drag.drag_started_by(PointerButton::Primary)
                || ((header_drag.hovered() || hero_drag.hovered())
                    && ui.input(|i| i.pointer.button_pressed(PointerButton::Primary)))
            {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }

            // 3. Header Brand Logo (30x30 HiDPI texture) + DarkestCurse "RAM X" + V2 Badge + Subtitle.
            let logo_size = 30.0;
            let logo_rect = Rect::from_min_size(
                Pos2::new(content_left, outer_rect.top() + 13.0),
                Vec2::splat(logo_size),
            );
            let logo_shadow = Shadow {
                offset: [0, 2],
                blur: 5,
                spread: 0,
                color: palette.btn_shadow,
            };
            painter.add(logo_shadow.as_shape(logo_rect, CornerRadius::same(7)));
            painter.image(
                self.logo_tex.id(),
                logo_rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );

            let text_left = logo_rect.right() + 8.0;
            let title_galley = painter.layout_no_wrap(
                "RAM X".to_string(),
                font_brand(22.0),
                palette.text_primary,
            );
            let title_size = title_galley.size();
            let title_pos = Pos2::new(text_left, outer_rect.top() + 10.5);
            painter.galley(title_pos, title_galley, palette.text_primary);

            let badge_rect = Rect::from_min_size(
                Pos2::new(
                    title_pos.x + title_size.x + 5.0,
                    title_pos.y + (title_size.y - 13.0) * 0.5 + 1.0,
                ),
                Vec2::new(19.0, 13.0),
            );
            painter.rect_filled(badge_rect, CornerRadius::same(4), palette.badge_bg);
            painter.text(
                badge_rect.center(),
                Align2::CENTER_CENTER,
                "V2",
                font_bold(8.2),
                palette.badge_text,
            );

            painter.text(
                Pos2::new(text_left, outer_rect.top() + 34.5),
                Align2::LEFT_TOP,
                "ULTIMATE MEMORY ENGINE • SVHYPER-X",
                font_semibold(8.4),
                palette.text_muted,
            );

            // Paint Theme toggle & macOS Traffic-Light buttons (authentic group hover reveal).
            if paint_theme_button(ui, theme_rect, dark_mode, &palette) {
                want_toggle_theme = true;
            }

            let min_hit = min_dot_rect.expand(2.5);
            let close_hit = close_dot_rect.expand(2.5);
            let min_resp = ui.interact(min_hit, ui.scope_id().with("btn_min"), Sense::click());
            let close_resp =
                ui.interact(close_hit, ui.scope_id().with("btn_close"), Sense::click());
            let lights_hovered = min_resp.hovered() || close_resp.hovered();

            paint_traffic_light(
                ui,
                min_dot_rect,
                &min_resp,
                lights_hovered,
                TrafficLightKind::Minimize,
            );
            paint_traffic_light(
                ui,
                close_dot_rect,
                &close_resp,
                lights_hovered,
                TrafficLightKind::Close,
            );

            let min_clicked = min_resp.clicked();
            let close_clicked = close_resp.clicked();
            let _ = min_resp.on_hover_text("Minimize to System Tray");
            let _ = close_resp.on_hover_text("Exit RAM X");

            if min_clicked {
                self.tray.shared.hide_to_tray();
            }
            if close_clicked {
                self.stop_monitor.store(true, Ordering::Relaxed);
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }

            // 4. Hero RAM Usage Percentage + Subtitle + 4px Progress Bar.
            let center_x = outer_rect.center().x;
            let pct_text = format!("{}%", self.display_pct.round() as u32);
            painter.text(
                Pos2::new(center_x, outer_rect.top() + 81.0),
                Align2::CENTER_CENTER,
                pct_text,
                font_bold(42.0),
                palette.text_primary,
            );

            let usage_sub = format!(
                "{:.2} GB / {:.2} GB IN USE",
                snapshot.in_use_gb(),
                snapshot.total_gb()
            );
            painter.text(
                Pos2::new(center_x, outer_rect.top() + 113.0),
                Align2::CENTER_CENTER,
                usage_sub,
                font_bold(11.0),
                palette.text_subtitle,
            );

            let bar_rect = Rect::from_min_size(
                Pos2::new(content_left, outer_rect.top() + 127.0),
                Vec2::new(content_w, 4.0),
            );
            painter.rect_filled(bar_rect, CornerRadius::same(2), palette.bar_track);

            let fill_frac = (self.display_pct / 100.0).clamp(0.0, 1.0);
            if fill_frac > 0.002 {
                let fill_w = (bar_rect.width() * fill_frac).max(4.0);
                let fill_rect =
                    Rect::from_min_size(bar_rect.min, Vec2::new(fill_w, bar_rect.height()));
                painter.rect_filled(fill_rect, CornerRadius::same(2), palette.bar_fill);
            }

            // 5. 3-Column Memory Breakdown Card (IN USE | STANDBY | FREE).
            let stats_rect = Rect::from_min_size(
                Pos2::new(content_left, outer_rect.top() + 143.0),
                Vec2::new(content_w, 56.0),
            );
            paint_surface_card(&painter, stats_rect, 13, &palette);

            let col_w = stats_rect.width() / 3.0;
            let stats_items = [
                ("IN USE", format!("{:.2} GB", snapshot.in_use_gb())),
                ("STANDBY", format!("{:.2} GB", snapshot.standby_gb())),
                ("FREE", format!("{:.2} GB", snapshot.free_gb())),
            ];

            for (i, (label, value)) in stats_items.iter().enumerate() {
                let cx = stats_rect.left() + col_w * (i as f32 + 0.5);
                painter.text(
                    Pos2::new(cx, stats_rect.top() + 18.0),
                    Align2::CENTER_CENTER,
                    *label,
                    font_bold(9.5),
                    palette.text_muted,
                );
                painter.text(
                    Pos2::new(cx, stats_rect.top() + 38.0),
                    Align2::CENTER_CENTER,
                    value,
                    font_bold(13.5),
                    palette.text_primary,
                );
            }

            if !snapshot.standby_exact {
                let standby_col = Rect::from_min_size(
                    Pos2::new(stats_rect.left() + col_w, stats_rect.top()),
                    Vec2::new(col_w, stats_rect.height()),
                );
                ui.interact(standby_col, ui.scope_id().with("standby_tip"), Sense::hover())
                    .on_hover_text("Requires Administrator privilege to query Standby list.");
            }

            // 6. SAFE AUTO-CLEAN Card (Zero Micro-Stutter Guard).
            let ac_rect = Rect::from_min_size(
                Pos2::new(content_left, outer_rect.top() + 208.0),
                Vec2::new(content_w, 79.0),
            );
            paint_surface_card(&painter, ac_rect, 13, &palette);

            let ac_pad_x = 13.0;
            painter.text(
                Pos2::new(ac_rect.left() + ac_pad_x, ac_rect.top() + 10.0),
                Align2::LEFT_TOP,
                "SAFE AUTO-CLEAN",
                font_bold(9.5),
                palette.text_muted,
            );

            let (ac_dot_col, ac_text_col) = match ac_status {
                AutoCleanStatus::Disabled => (palette.dot_ready, palette.text_muted),
                AutoCleanStatus::Guarding => (palette.accent_done_dot, palette.accent_done_text),
                AutoCleanStatus::Cooldown(_) => (palette.accent_warn_dot, palette.accent_warn_text),
                AutoCleanStatus::PausedHighCpu(_) => {
                    (palette.accent_cpu_dot, palette.accent_cpu_text)
                }
            };

            let ac_status_y = ac_rect.top() + 29.0;
            let ac_dot_center = Pos2::new(ac_rect.left() + ac_pad_x + 3.0, ac_status_y);
            painter.circle_filled(ac_dot_center, 2.4, ac_dot_col);

            let ac_status_label = ac_status.display_text();
            painter.text(
                Pos2::new(ac_rect.left() + ac_pad_x + 10.5, ac_status_y),
                Align2::LEFT_CENTER,
                &ac_status_label,
                font_semibold(10.5),
                ac_text_col,
            );

            let status_tip_rect = Rect::from_min_size(
                Pos2::new(ac_rect.left() + ac_pad_x, ac_rect.top() + 9.0),
                Vec2::new(ac_rect.width() - 74.0, 28.0),
            );
            ui.interact(
                status_tip_rect,
                ui.scope_id().with("ac_status_tip"),
                Sense::hover(),
            )
            .on_hover_text(format!(
                "Safe Standby-only guard (Steps 4 & 5) • 3m cooldown • Pauses above 85% CPU (Live CPU: {:.0}%)",
                cpu_pct
            ));

            // Slimmer custom-painted iOS-style toggle switch.
            let toggle_rect = Rect::from_min_size(
                Pos2::new(ac_rect.right() - ac_pad_x - 36.0, ac_rect.top() + 13.0),
                Vec2::new(36.0, 20.0),
            );
            if paint_ios_toggle(ui, toggle_rect, self.toggle_anim, &palette) {
                want_toggle_autoclean = true;
            }

            // Segmented threshold selector pills (75% | 80% | 85% | 90%), 24px height.
            let pills_outer = Rect::from_min_size(
                Pos2::new(ac_rect.left() + ac_pad_x, ac_rect.top() + 45.0),
                Vec2::new(ac_rect.width() - ac_pad_x * 2.0, 24.0),
            );
            painter.rect_filled(pills_outer, CornerRadius::same(7), palette.pill_track);

            let pill_pad = 2.5;
            let pill_gap = 2.5;
            let inner_w = pills_outer.width() - pill_pad * 2.0 - pill_gap * 3.0;
            let pill_w = inner_w / 4.0;
            let pill_h = pills_outer.height() - pill_pad * 2.0;

            for (idx, &thresh) in VALID_THRESHOLDS.iter().enumerate() {
                let px = pills_outer.left() + pill_pad + idx as f32 * (pill_w + pill_gap);
                let pill_rect = Rect::from_min_size(
                    Pos2::new(px, pills_outer.top() + pill_pad),
                    Vec2::new(pill_w, pill_h),
                );
                let selected = ac_threshold == thresh;
                let resp = ui.interact(
                    pill_rect,
                    ui.scope_id().with(("ac_thresh", thresh)),
                    Sense::click(),
                );
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }

                if selected {
                    painter.rect_filled(pill_rect, CornerRadius::same(5), palette.pill_active_bg);
                } else if resp.hovered() {
                    painter.rect_filled(pill_rect, CornerRadius::same(5), palette.pill_hover_bg);
                }

                let text_col = if selected {
                    palette.pill_active_text
                } else {
                    palette.pill_text
                };
                painter.text(
                    pill_rect.center(),
                    Align2::CENTER_CENTER,
                    format!("{thresh}%"),
                    font_bold(11.0),
                    text_col,
                );

                if resp.clicked() && !selected {
                    want_threshold = Some(thresh);
                }
            }

            // 7. Kernel Purge Pipeline Card (5 live stages, compact row spacing).
            let pipe_rect = Rect::from_min_size(
                Pos2::new(content_left, outer_rect.top() + 296.0),
                Vec2::new(content_w, 154.0),
            );
            paint_surface_card(&painter, pipe_rect, 13, &palette);

            let pipe_pad_x = 13.0;
            painter.text(
                Pos2::new(pipe_rect.left() + pipe_pad_x, pipe_rect.top() + 11.0),
                Align2::LEFT_TOP,
                "KERNEL PURGE PIPELINE",
                font_bold(9.5),
                palette.text_muted,
            );

            let pulse = (ui.input(|i| i.time) as f32 * 5.0).sin() * 0.5 + 0.5;
            let row_start_y = pipe_rect.top() + 39.0;
            let row_step = 24.0;

            for (idx, step) in PurgeStep::ALL.iter().enumerate() {
                let row_cy = row_start_y + idx as f32 * row_step;
                let dot_center = Pos2::new(pipe_rect.left() + pipe_pad_x + 3.5, row_cy);

                let (dot_color, status_text, status_color, err_detail) = match &steps[idx] {
                    StepStatus::Ready => (palette.dot_ready, "READY", palette.text_muted, None),
                    StepStatus::Running => {
                        (palette.accent_running, "PURGING", palette.accent_running, None)
                    }
                    StepStatus::Done => (
                        palette.accent_done_dot,
                        "DONE",
                        palette.accent_done_text,
                        None,
                    ),
                    StepStatus::Failed(msg) => (
                        palette.accent_err_dot,
                        "FAILED",
                        palette.accent_err_text,
                        Some(msg.as_str()),
                    ),
                };

                if matches!(steps[idx], StepStatus::Running) {
                    let halo_r = 4.0 + pulse * 2.5;
                    let halo_alpha = ((1.0 - pulse) * 90.0) as u8;
                    let c = palette.accent_running;
                    painter.circle_filled(
                        dot_center,
                        halo_r,
                        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), halo_alpha),
                    );
                }

                painter.circle_filled(dot_center, 2.4, dot_color);

                painter.text(
                    Pos2::new(pipe_rect.left() + pipe_pad_x + 13.0, row_cy),
                    Align2::LEFT_CENTER,
                    step.label(),
                    font_bold(11.5),
                    palette.text_dark,
                );

                painter.text(
                    Pos2::new(pipe_rect.right() - pipe_pad_x, row_cy),
                    Align2::RIGHT_CENTER,
                    status_text,
                    font_bold(10.5),
                    status_color,
                );

                let row_rect = Rect::from_min_max(
                    Pos2::new(pipe_rect.left() + 8.0, row_cy - 10.5),
                    Pos2::new(pipe_rect.right() - 8.0, row_cy + 10.5),
                );
                let row_tip = if let Some(err_msg) = err_detail {
                    format!("Failed: {err_msg}")
                } else {
                    match step {
                        PurgeStep::EmptyWorkingSets => {
                            "Trims active process working sets via NtSetSystemInformation"
                                .to_string()
                        }
                        PurgeStep::EmptySystemWorkingSet => {
                            "Flushes Windows kernel system file cache working set".to_string()
                        }
                        PurgeStep::EmptyModifiedPageList => {
                            let mod_mb = snapshot.modified_bytes as f64 / (1024.0 * 1024.0);
                            format!("Flushes modified pages to disk ({mod_mb:.0} MB modified)")
                        }
                        PurgeStep::EmptyPriority0StandbyList => {
                            "Purges lowest-priority (Priority 0) standby memory pages (Safe Auto-Clean)"
                                .to_string()
                        }
                        PurgeStep::EmptyStandbyList => {
                            format!(
                                "Purges all cached standby pages ({:.2} GB standby • Safe Auto-Clean)",
                                snapshot.standby_gb()
                            )
                        }
                    }
                };
                ui.interact(
                    row_rect,
                    ui.scope_id().with(("pipe_row", idx)),
                    Sense::hover(),
                )
                .on_hover_text(row_tip);
            }

            // 8. Primary CTA Button: ULTIMATE 1-CLICK PURGE (38px height, 11px radius).
            let cta_rect = Rect::from_min_size(
                Pos2::new(content_left, outer_rect.top() + 462.0),
                Vec2::new(content_w, 38.0),
            );
            let cta_resp = ui.interact(
                cta_rect,
                ui.scope_id().with("btn_ultimate_purge"),
                if purging { Sense::hover() } else { Sense::click() },
            );

            if !purging && cta_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }

            let cta_fill = if purging {
                palette.cta_purging
            } else if cta_resp.is_pointer_button_down_on() {
                palette.cta_active
            } else if cta_resp.hovered() {
                palette.cta_hover
            } else {
                palette.cta_fill
            };

            let cta_shadow = Shadow {
                offset: [0, 3],
                blur: 10,
                spread: 0,
                color: palette.cta_shadow,
            };
            painter.add(cta_shadow.as_shape(cta_rect, CornerRadius::same(11)));
            painter.rect_filled(cta_rect, CornerRadius::same(11), cta_fill);
            painter.rect_stroke(
                cta_rect,
                CornerRadius::same(11),
                Stroke::new(0.75, palette.cta_border),
                StrokeKind::Inside,
            );

            let cta_label = if purging {
                "PURGING KERNEL LISTS..."
            } else {
                "ULTIMATE 1-CLICK PURGE"
            };
            painter.text(
                cta_rect.center(),
                Align2::CENTER_CENTER,
                cta_label,
                font_bold(12.0),
                palette.cta_text,
            );

            if !purging && cta_resp.clicked() {
                self.start_purge(&ctx, false);
            }

            // 9. Footer Status Line (10.5px with clean breathing room above bottom border).
            let footer_color = if !elevated && !purging {
                palette.footer_warn
            } else {
                palette.text_subtitle
            };
            painter.text(
                Pos2::new(center_x, outer_rect.top() + 522.0),
                Align2::CENTER_CENTER,
                status_line,
                font_semibold(10.5),
                footer_color,
            );
        });

        if want_toggle_theme {
            self.toggle_theme(&ctx);
        }
        if want_toggle_autoclean {
            self.toggle_auto_clean(&ctx);
        }
        if let Some(t) = want_threshold {
            self.set_threshold(t, &ctx);
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.stop_monitor.store(true, Ordering::Relaxed);
    }
}

#[derive(Clone, Copy)]
enum TrafficLightKind {
    Minimize,
    Close,
}

fn paint_traffic_light(
    ui: &mut Ui,
    rect: Rect,
    resp: &egui::Response,
    reveal_symbol: bool,
    kind: TrafficLightKind,
) {
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let (base_fill, hover_fill, active_fill, stroke_col, symbol_col) = match kind {
        TrafficLightKind::Minimize => (
            Color32::from_rgb(255, 189, 46),  // #FFBD2E macOS Yellow
            Color32::from_rgb(255, 203, 79),  // subtle brightness lift on hover
            Color32::from_rgb(224, 162, 32),  // pressed feedback
            Color32::from_rgb(222, 161, 35),  // #DEA123 1px border
            Color32::from_rgb(122, 75, 0),    // #7A4B00 hover symbol
        ),
        TrafficLightKind::Close => (
            Color32::from_rgb(255, 95, 86),   // #FF5F56 macOS Red
            Color32::from_rgb(255, 118, 110), // subtle brightness lift on hover
            Color32::from_rgb(224, 72, 65),   // pressed feedback
            Color32::from_rgb(224, 68, 62),   // #E0443E 1px border
            Color32::from_rgb(110, 15, 11),   // #6E0F0B hover symbol
        ),
    };

    let fill = if resp.is_pointer_button_down_on() {
        active_fill
    } else if resp.hovered() {
        hover_fill
    } else {
        base_fill
    };

    let painter = ui.painter();
    let c = rect.center();
    let r = rect.width() * 0.5;

    painter.circle_filled(c, r, fill);
    painter.circle_stroke(c, r - 0.5, Stroke::new(1.0, stroke_col));

    if reveal_symbol {
        match kind {
            TrafficLightKind::Minimize => {
                let d = 2.8;
                painter.line_segment(
                    [Pos2::new(c.x - d, c.y), Pos2::new(c.x + d, c.y)],
                    Stroke::new(1.35, symbol_col),
                );
            }
            TrafficLightKind::Close => {
                let d = 2.35;
                let stroke = Stroke::new(1.35, symbol_col);
                painter.line_segment(
                    [Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)],
                    stroke,
                );
                painter.line_segment(
                    [Pos2::new(c.x + d, c.y - d), Pos2::new(c.x - d, c.y + d)],
                    stroke,
                );
            }
        }
    }
}

fn paint_theme_button(ui: &mut Ui, rect: Rect, dark_mode: bool, palette: &ThemePalette) -> bool {
    let resp = ui.interact(rect, ui.scope_id().with("btn_theme"), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let fill = if resp.is_pointer_button_down_on() {
        palette.btn_active
    } else if resp.hovered() {
        palette.btn_hover
    } else {
        palette.btn_fill
    };

    let painter = ui.painter();
    let shadow = Shadow {
        offset: [0, 1],
        blur: 4,
        spread: 0,
        color: palette.btn_shadow,
    };
    let r = (rect.width() * 0.5).round() as u8;
    painter.add(shadow.as_shape(rect, CornerRadius::same(r)));
    painter.rect_filled(rect, CornerRadius::same(r), fill);
    painter.rect_stroke(
        rect,
        CornerRadius::same(r),
        Stroke::new(1.0, palette.btn_border),
        StrokeKind::Inside,
    );

    let c = rect.center();
    if dark_mode {
        // Minimalist sun icon (switches to Light Mode).
        let col = Color32::from_rgb(241, 245, 249);
        painter.circle_stroke(c, 2.3, Stroke::new(1.2, col));
        for i in 0..8 {
            let ang = (i as f32 / 8.0) * TAU;
            let p0 = Pos2::new(c.x + 3.9 * ang.cos(), c.y + 3.9 * ang.sin());
            let p1 = Pos2::new(c.x + 5.2 * ang.cos(), c.y + 5.2 * ang.sin());
            painter.line_segment([p0, p1], Stroke::new(1.1, col));
        }
    } else {
        // Minimalist crescent moon icon (switches to Dark Mode).
        let col = palette.text_dark;
        painter.circle_filled(c, 4.0, col);
        painter.circle_filled(Pos2::new(c.x + 1.8, c.y - 1.4), 3.4, fill);
    }

    let clicked = resp.clicked();
    let _ = resp.on_hover_text(if dark_mode {
        "Switch to Light Mode"
    } else {
        "Switch to Dark Mode"
    });
    clicked
}

fn paint_surface_card(painter: &Painter, rect: Rect, radius: u8, palette: &ThemePalette) {
    let shadow = Shadow {
        offset: [0, 3],
        blur: 10,
        spread: 0,
        color: palette.card_shadow,
    };
    painter.add(shadow.as_shape(rect, CornerRadius::same(radius)));
    painter.rect_filled(rect, CornerRadius::same(radius), palette.card_fill);
    painter.rect_stroke(
        rect,
        CornerRadius::same(radius),
        Stroke::new(1.0, palette.card_border),
        StrokeKind::Inside,
    );
}

fn paint_ios_toggle(ui: &mut Ui, rect: Rect, anim: f32, palette: &ThemePalette) -> bool {
    let resp = ui.interact(rect, ui.scope_id().with("ios_autoclean_toggle"), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let t = anim.clamp(0.0, 1.0);
    let painter = ui.painter();
    let track_r = (rect.height() * 0.5).round() as u8;
    let track_col = lerp_color(palette.toggle_off, palette.toggle_on, t);

    painter.rect_filled(rect, CornerRadius::same(track_r), track_col);

    let pad = 2.0;
    let knob_r = (rect.height() - pad * 2.0) * 0.5;
    let min_x = rect.left() + pad + knob_r;
    let max_x = rect.right() - pad - knob_r;
    let knob_center = Pos2::new(min_x + (max_x - min_x) * t, rect.center().y);

    // Subtle elevation halo under knob.
    painter.circle_filled(
        Pos2::new(knob_center.x, knob_center.y + 0.8),
        knob_r + 0.5,
        Color32::from_rgba_unmultiplied(0, 0, 0, 36),
    );
    painter.circle_filled(knob_center, knob_r, palette.toggle_knob);

    let clicked = resp.clicked();
    let _ = resp.on_hover_text("Enable/Disable Safe Standby Auto-Clean");
    clicked
}

/// Renders a smooth vertical gradient strictly clipped to a rounded rectangle using a
/// triangulated vertex-colored mesh (zero clipping artifacts, transparent outer corners).
fn paint_rounded_vertical_gradient(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    top: Color32,
    bottom: Color32,
) {
    let r = radius.min(rect.width() * 0.5).min(rect.height() * 0.5);
    const SEGMENTS: usize = 24;

    let corners = [
        (Pos2::new(rect.right() - r, rect.top() + r), -FRAC_PI_2, 0.0_f32),
        (Pos2::new(rect.right() - r, rect.bottom() - r), 0.0_f32, FRAC_PI_2),
        (
            Pos2::new(rect.left() + r, rect.bottom() - r),
            FRAC_PI_2,
            std::f32::consts::PI,
        ),
        (
            Pos2::new(rect.left() + r, rect.top() + r),
            std::f32::consts::PI,
            3.0 * FRAC_PI_2,
        ),
    ];

    let mut mesh = Mesh::default();
    let center = rect.center();
    let center_color = lerp_color(top, bottom, 0.5);
    mesh.colored_vertex(center, center_color);

    let inv_h = 1.0 / rect.height().max(1.0);
    for (c, a0, a1) in corners {
        for i in 0..=SEGMENTS {
            let frac = i as f32 / SEGMENTS as f32;
            let angle = a0 + (a1 - a0) * frac;
            let pos = Pos2::new(c.x + r * angle.cos(), c.y + r * angle.sin());
            let t = ((pos.y - rect.top()) * inv_h).clamp(0.0, 1.0);
            mesh.colored_vertex(pos, lerp_color(top, bottom, t));
        }
    }

    let ring_count = (mesh.vertices.len() - 1) as u32;
    for i in 0..ring_count {
        let next = if i + 1 == ring_count { 1 } else { i + 2 };
        mesh.add_triangle(0, i + 1, next);
    }

    painter.add(Shape::mesh(mesh));
}

#[inline]
fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let lerp = |u: u8, v: u8| -> u8 { (u as f32 + (v as f32 - u as f32) * t).round() as u8 };
    Color32::from_rgba_unmultiplied(
        lerp(a.r(), b.r()),
        lerp(a.g(), b.g()),
        lerp(a.b(), b.b()),
        lerp(a.a(), b.a()),
    )
}

#[inline]
fn font_brand(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("BrandTitle".into()))
}

#[inline]
fn font_bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

#[inline]
fn font_semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

fn setup_visuals(ctx: &egui::Context, dark_mode: bool) {
    let mut visuals = if dark_mode {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.window_fill = Color32::TRANSPARENT;
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.window_shadow = Shadow::NONE;
    ctx.set_visuals(visuals);
}

/// Loads native Windows Segoe UI font weights directly from %WINDIR%\Fonts at runtime,
/// delivering authentic Bold/SemiBold/Regular typography with zero embedded font binary bloat.
fn setup_fonts(ctx: &egui::Context) {
    let fonts_dir = std::env::var_os("WINDIR")
        .map(|w| PathBuf::from(w).join("Fonts"))
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows\Fonts"));

    let load_first = |candidates: &[&str]| -> Option<Vec<u8>> {
        for name in candidates {
            if let Ok(bytes) = std::fs::read(fonts_dir.join(name)) {
                return Some(bytes);
            }
        }
        None
    };

    let regular = load_first(&["segoeui.ttf", "arial.ttf", "calibri.ttf", "tahoma.ttf"]);
    let bold = load_first(&["segoeuib.ttf", "arialbd.ttf", "calibrib.ttf", "tahomabd.ttf"]);
    let semibold = load_first(&["seguisb.ttf", "segoeuib.ttf", "segoeui.ttf"]);

    let mut defs = FontDefinitions::empty();

    // Custom embedded brand font strictly for the main "RAM X" header title.
    defs.font_data.insert(
        "brand_title".into(),
        Arc::new(FontData::from_static(BRAND_FONT_OTF)),
    );

    if let Some(bytes) = regular {
        defs.font_data
            .insert("ui_regular".into(), Arc::new(FontData::from_owned(bytes)));
    }
    if let Some(bytes) = bold {
        defs.font_data
            .insert("ui_bold".into(), Arc::new(FontData::from_owned(bytes)));
    }
    if let Some(bytes) = semibold {
        defs.font_data
            .insert("ui_semibold".into(), Arc::new(FontData::from_owned(bytes)));
    }

    let mut prop_chain = Vec::new();
    if defs.font_data.contains_key("ui_regular") {
        prop_chain.push("ui_regular".to_string());
    }
    if defs.font_data.contains_key("ui_bold") {
        prop_chain.push("ui_bold".to_string());
    }

    let mut bold_chain = Vec::new();
    if defs.font_data.contains_key("ui_bold") {
        bold_chain.push("ui_bold".to_string());
    }
    if defs.font_data.contains_key("ui_regular") {
        bold_chain.push("ui_regular".to_string());
    }

    let mut semi_chain = Vec::new();
    if defs.font_data.contains_key("ui_semibold") {
        semi_chain.push("ui_semibold".to_string());
    }
    if defs.font_data.contains_key("ui_bold") {
        semi_chain.push("ui_bold".to_string());
    }
    if defs.font_data.contains_key("ui_regular") {
        semi_chain.push("ui_regular".to_string());
    }

    let mut brand_chain = vec!["brand_title".to_string()];
    if defs.font_data.contains_key("ui_bold") {
        brand_chain.push("ui_bold".to_string());
    }
    if defs.font_data.contains_key("ui_regular") {
        brand_chain.push("ui_regular".to_string());
    }

    defs.families
        .insert(FontFamily::Proportional, prop_chain.clone());
    defs.families.insert(FontFamily::Monospace, prop_chain);
    defs.families
        .insert(FontFamily::Name("BrandTitle".into()), brand_chain);
    defs.families
        .insert(FontFamily::Name("bold".into()), bold_chain);
    defs.families
        .insert(FontFamily::Name("semibold".into()), semi_chain);

    ctx.set_fonts(defs);
}
