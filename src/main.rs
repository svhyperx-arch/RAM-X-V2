#![windows_subsystem = "windows"]

mod autoclean;
mod config;
mod icon;
mod memory;
mod tray;
mod ui;

use std::ptr::null;
use std::sync::Arc;

use eframe::egui;
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows_sys::Win32::System::Threading::CreateMutexW;

use crate::icon::{WINDOW_ICON_SIZE, window_icon_rgba};
use crate::tray::{WINDOW_TITLE, focus_existing_window};
use crate::ui::{RamXApp, WINDOW_HEIGHT, WINDOW_WIDTH};

struct InstanceGuard(HANDLE);

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

fn acquire_single_instance() -> Option<InstanceGuard> {
    let mut name: Vec<u16> = "Local\\SVHYPERX_RAM_X_V2_INSTANCE".encode_utf16().collect();
    name.push(0);

    unsafe {
        let handle = CreateMutexW(null(), 0, name.as_ptr());
        if handle.is_null() {
            return None;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(handle);
            focus_existing_window();
            return None;
        }
        Some(InstanceGuard(handle))
    }
}

fn main() -> eframe::Result {
    let _instance_guard = match acquire_single_instance() {
        Some(guard) => guard,
        None => return Ok(()),
    };

    let app_icon = egui::IconData {
        rgba: window_icon_rgba(),
        width: WINDOW_ICON_SIZE,
        height: WINDOW_ICON_SIZE,
    };

    let viewport = egui::ViewportBuilder::default()
        .with_title(WINDOW_TITLE)
        .with_inner_size([WINDOW_WIDTH, WINDOW_HEIGHT])
        .with_min_inner_size([WINDOW_WIDTH, WINDOW_HEIGHT])
        .with_max_inner_size([WINDOW_WIDTH, WINDOW_HEIGHT])
        .with_resizable(false)
        .with_decorations(false)
        .with_transparent(true)
        .with_maximize_button(false)
        .with_icon(Arc::new(app_icon));

    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        persist_window: false,
        system_font_fallback: false,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        WINDOW_TITLE,
        options,
        Box::new(|cc| Ok(Box::new(RamXApp::new(cc)))),
    )
}
