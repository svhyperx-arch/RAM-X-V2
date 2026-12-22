use std::collections::VecDeque;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};

use eframe::egui;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, IsWindowVisible, PostMessageW, SW_HIDE, SW_RESTORE, SW_SHOW, SetForegroundWindow,
    ShowWindow, WM_CLOSE,
};

use crate::icon::{TRAY_ICON_SIZE, tray_icon_rgba};
use crate::memory::trim_self_working_set;

pub const WINDOW_TITLE: &str = "RAM X V2";

const MENU_ID_TOGGLE: &str = "ramx_toggle";
const MENU_ID_SAFE_CLEAN: &str = "ramx_safe_clean";
const MENU_ID_PURGE: &str = "ramx_purge";
const MENU_ID_AUTOCLEAN: &str = "ramx_toggle_autoclean";
const MENU_ID_EXIT: &str = "ramx_exit";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayCommand {
    QuickSafeClean,
    TriggerPurge,
    ToggleAutoClean,
    Exit,
}

pub struct TrayShared {
    pub hwnd: AtomicIsize,
    pub hidden: AtomicBool,
    pub commands: Mutex<VecDeque<TrayCommand>>,
}

impl TrayShared {
    pub fn new() -> Self {
        Self {
            hwnd: AtomicIsize::new(0),
            hidden: AtomicBool::new(false),
            commands: Mutex::new(VecDeque::new()),
        }
    }

    pub fn try_resolve_hwnd(&self) -> Option<HWND> {
        let cached = self.hwnd.load(Ordering::Relaxed);
        if cached != 0 {
            return Some(cached as HWND);
        }

        let found = find_app_window();
        if !found.is_null() {
            self.hwnd.store(found as isize, Ordering::Relaxed);
            return Some(found);
        }
        None
    }

    pub fn hide_to_tray(&self) {
        if let Some(hwnd) = self.try_resolve_hwnd() {
            unsafe {
                ShowWindow(hwnd, SW_HIDE);
            }
            self.hidden.store(true, Ordering::Relaxed);
            trim_self_working_set();
        }
    }

    pub fn show_from_tray(&self, ctx: &egui::Context) {
        if let Some(hwnd) = self.try_resolve_hwnd() {
            unsafe {
                ShowWindow(hwnd, SW_SHOW);
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
            }
            self.hidden.store(false, Ordering::Relaxed);
            ctx.request_repaint();
        }
    }

    pub fn toggle_window(&self, ctx: &egui::Context) {
        if let Some(hwnd) = self.try_resolve_hwnd() {
            let visible = unsafe { IsWindowVisible(hwnd) != 0 };
            if visible {
                self.hide_to_tray();
            } else {
                self.show_from_tray(ctx);
            }
        }
    }

    pub fn request_close(&self, ctx: &egui::Context) {
        if let Some(hwnd) = self.try_resolve_hwnd() {
            unsafe {
                ShowWindow(hwnd, SW_SHOW);
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        ctx.request_repaint();
    }

    pub fn is_hidden(&self) -> bool {
        self.hidden.load(Ordering::Relaxed)
    }

    pub fn push_command(&self, cmd: TrayCommand) {
        if let Ok(mut q) = self.commands.lock() {
            q.push_back(cmd);
        }
    }

    pub fn pop_command(&self) -> Option<TrayCommand> {
        self.commands.lock().ok().and_then(|mut q| q.pop_front())
    }
}

pub struct TrayController {
    icon: Option<TrayIcon>,
    item_autoclean: MenuItem,
    last_tooltip: String,
    last_autoclean_label: String,
    pub shared: Arc<TrayShared>,
}

impl TrayController {
    pub fn new(ctx: egui::Context, auto_clean: bool, threshold: u8) -> Self {
        let shared = Arc::new(TrayShared::new());
        shared.try_resolve_hwnd();

        let ac_label = format_autoclean_menu_label(auto_clean, threshold);

        let menu = Menu::new();
        let item_toggle =
            MenuItem::with_id(MenuId::new(MENU_ID_TOGGLE), "Show / Hide RAM X", true, None);
        let item_safe_clean =
            MenuItem::with_id(MenuId::new(MENU_ID_SAFE_CLEAN), "Quick Safe Clean", true, None);
        let item_purge = MenuItem::with_id(
            MenuId::new(MENU_ID_PURGE),
            "Ultimate 1-Click Purge",
            true,
            None,
        );
        let sep1 = PredefinedMenuItem::separator();
        let item_autoclean =
            MenuItem::with_id(MenuId::new(MENU_ID_AUTOCLEAN), &ac_label, true, None);
        let sep2 = PredefinedMenuItem::separator();
        let item_exit = MenuItem::with_id(MenuId::new(MENU_ID_EXIT), "Exit RAM X", true, None);

        let _ = menu.append(&item_toggle);
        let _ = menu.append(&item_safe_clean);
        let _ = menu.append(&item_purge);
        let _ = menu.append(&sep1);
        let _ = menu.append(&item_autoclean);
        let _ = menu.append(&sep2);
        let _ = menu.append(&item_exit);

        let rgba = tray_icon_rgba();
        let tray_icon = Icon::from_rgba(rgba, TRAY_ICON_SIZE, TRAY_ICON_SIZE).ok().and_then(|icon| {
            TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_tooltip("RAM X V2 • Ultimate Memory Engine")
                .with_icon(icon)
                .with_menu_on_left_click(false)
                .build()
                .ok()
        });

        {
            let shared_click = Arc::clone(&shared);
            let ctx_click = ctx.clone();
            TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| match event {
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
                | TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                } => {
                    shared_click.toggle_window(&ctx_click);
                }
                _ => {}
            }));
        }

        {
            let shared_menu = Arc::clone(&shared);
            let ctx_menu = ctx;
            MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
                let id = event.id().as_ref();
                if id == MENU_ID_TOGGLE {
                    shared_menu.toggle_window(&ctx_menu);
                } else if id == MENU_ID_SAFE_CLEAN {
                    shared_menu.push_command(TrayCommand::QuickSafeClean);
                    ctx_menu.request_repaint();
                } else if id == MENU_ID_PURGE {
                    shared_menu.push_command(TrayCommand::TriggerPurge);
                    ctx_menu.request_repaint();
                } else if id == MENU_ID_AUTOCLEAN {
                    shared_menu.push_command(TrayCommand::ToggleAutoClean);
                    ctx_menu.request_repaint();
                } else if id == MENU_ID_EXIT {
                    shared_menu.push_command(TrayCommand::Exit);
                    shared_menu.request_close(&ctx_menu);
                }
            })));
        }

        Self {
            icon: tray_icon,
            item_autoclean,
            last_tooltip: String::new(),
            last_autoclean_label: ac_label,
            shared,
        }
    }

    pub fn update_tooltip(&mut self, text: &str) {
        if self.last_tooltip == text {
            return;
        }
        if let Some(ref tray) = self.icon {
            let _ = tray.set_tooltip(Some(text));
        }
        self.last_tooltip.clear();
        self.last_tooltip.push_str(text);
    }

    pub fn sync_autoclean_label(&mut self, enabled: bool, threshold: u8) {
        let label = format_autoclean_menu_label(enabled, threshold);
        if self.last_autoclean_label == label {
            return;
        }
        self.item_autoclean.set_text(&label);
        self.last_autoclean_label = label;
    }
}

fn format_autoclean_menu_label(enabled: bool, threshold: u8) -> String {
    if enabled {
        format!("Toggle Auto-Clean: ON ({threshold}%)")
    } else {
        "Toggle Auto-Clean: OFF".to_string()
    }
}

pub fn find_app_window() -> HWND {
    let mut wide: Vec<u16> = WINDOW_TITLE.encode_utf16().collect();
    wide.push(0);
    unsafe { FindWindowW(null(), wide.as_ptr()) }
}

pub fn focus_existing_window() {
    let hwnd = find_app_window();
    if !hwnd.is_null() {
        unsafe {
            ShowWindow(hwnd, SW_SHOW);
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        }
    }
    let _ = null_mut::<std::ffi::c_void>();
}
