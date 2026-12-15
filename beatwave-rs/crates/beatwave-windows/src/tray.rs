//! System tray integration

use anyhow::Result;
use beatwave_core::model::PlaybackState;
use std::sync::Arc;
use tokio::sync::Mutex;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Shell::{NIF_ICON, NIF_MESSAGE, NIF_TIP, NOTIFYICONDATAW, Shell_NotifyIconW, NIM_ADD, NIM_DELETE, NIM_MODIFY};
use windows::Win32::UI::WindowsAndMessaging::{
    LoadImageW, HICON, IMAGE_ICON, LR_DEFAULTSIZE, LR_LOADFROMFILE,
};
use windows::core::PCWSTR;

/// System tray icon
pub struct TrayIcon {
    hwnd: HWND,
    icon_id: u32,
    nid: Mutex<NOTIFYICONDATAW>,
}

impl TrayIcon {
    pub fn new(hwnd: HWND, icon_path: &str, tooltip: &str) -> Result<Self> {
        let icon_path_w: Vec<u16> = icon_path.encode_utf16().chain(Some(0)).collect();
        let tooltip_w: Vec<u16> = tooltip.encode_utf16().chain(Some(0)).collect();

        // Load icon
        let hicon = unsafe {
            LoadImageW(
                None,
                PCWSTR(icon_path_w.as_ptr()),
                IMAGE_ICON,
                0,
                0,
                LR_DEFAULTSIZE | LR_LOADFROMFILE,
            )
        }?;

        let mut nid = NOTIFYICONDATAW::default();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        nid.uCallbackMessage = 0x8000; // Custom message
        nid.hIcon = HICON(hicon.0);
        nid.szTip[..tooltip_w.len().min(127)].copy_from_slice(&tooltip_w);

        let tray = Self {
            hwnd,
            icon_id: 1,
            nid: Mutex::new(nid),
        };

        // Add to tray
        unsafe {
            Shell_NotifyIconW(NIM_ADD, &*tray.nid.blocking_lock() as *const _);
        }

        Ok(tray)
    }

    pub async fn set_tooltip(&self, tooltip: &str) -> Result<()> {
        let mut nid = self.nid.lock().await;
        let tooltip_w: Vec<u16> = tooltip.encode_utf16().chain(Some(0)).collect();
        nid.szTip[..tooltip_w.len().min(127)].copy_from_slice(&tooltip_w);
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &*nid as *const _);
        }
        Ok(())
    }

    pub async fn set_icon(&self, icon_path: &str) -> Result<()> {
        let icon_path_w: Vec<u16> = icon_path.encode_utf16().chain(Some(0)).collect();
        let hicon = unsafe {
            LoadImageW(
                None,
                PCWSTR(icon_path_w.as_ptr()),
                IMAGE_ICON,
                0,
                0,
                LR_DEFAULTSIZE | LR_LOADFROMFILE,
            )
        }?;

        let mut nid = self.nid.lock().await;
        nid.hIcon = HICON(hicon.0);
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &*nid as *const _);
        }
        Ok(())
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        let nid = self.nid.blocking_lock();
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &*nid as *const _);
        }
    }
}

/// Tray menu handler
pub struct TrayMenu {
    // Menu items would be defined here
}

impl TrayMenu {
    pub fn new() -> Self {
        Self {}
    }

    pub fn show(&self, _hwnd: HWND) -> Result<()> {
        // Show context menu at cursor position
        Ok(())
    }
}