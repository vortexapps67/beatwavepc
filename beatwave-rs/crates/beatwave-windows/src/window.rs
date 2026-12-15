//! Custom window chrome and DWM integration

use anyhow::Result;
use windows::Win32::Foundation::{BOOL, HWND, POINT, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmEnableBlurBehindWindow, DwmExtendFrameIntoClientArea, DWM_BB_BLURREGION, DWM_BB_ENABLE,
    DWM_BLURBEHIND,
};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, SetWindowPos, SWP_FRAMECHANGED, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    WM_NCCALCSIZE, WM_NCHITTEST, HTCLIENT, HTCAPTION, HTLEFT, HTRIGHT, HTTOP, HTBOTTOM,
    HTTOPLEFT, HTTOPRIGHT, HTBOTTOMLEFT, HTBOTTOMRIGHT,
};

/// Custom window frame manager
pub struct CustomWindowFrame {
    hwnd: HWND,
    margins: MARGINS,
    blur_enabled: bool,
}

impl CustomWindowFrame {
    pub fn new(hwnd: HWND) -> Result<Self> {
        let frame = Self {
            hwnd,
            margins: MARGINS {
                cxLeftWidth: 1,
                cxRightWidth: 1,
                cyTopHeight: 1,
                cyBottomHeight: 1,
            },
            blur_enabled: false,
        };

        // Extend frame into client area for custom chrome
        unsafe {
            DwmExtendFrameIntoClientArea(hwnd, &frame.margins)?;
        }

        Ok(frame)
    }

    /// Enable acrylic/mica blur behind window
    pub fn enable_blur(&mut self, enable: bool) -> Result<()> {
        self.blur_enabled = enable;

        let mut blur = DWM_BLURBEHIND::default();
        blur.dwFlags = DWM_BB_ENABLE;
        blur.fEnable = enable.into();

        if enable {
            // Create a region for the title bar area
            // This would typically be the top 40px or so
        }

        unsafe {
            DwmEnableBlurBehindWindow(self.hwnd, &blur)?;
        }

        Ok(())
    }

    /// Handle WM_NCCALCSIZE to remove standard frame
    pub fn on_nc_calc_size(&self, _wparam: usize, _lparam: isize) -> isize {
        // Return 0 to indicate we handled it and want no standard frame
        0
    }

    /// Handle WM_NCHITTEST for custom drag/resize regions
    pub fn on_nc_hit_test(&self, x: i32, y: i32) -> isize {
        let mut rect = RECT::default();
        unsafe { GetWindowRect(self.hwnd, &mut rect).ok() };

        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;

        const BORDER: i32 = 8;
        const TITLEBAR: i32 = 40;

        let left = x - rect.left;
        let top = y - rect.top;

        // Check corners first
        if left < BORDER && top < BORDER {
            return HTTOPLEFT as isize;
        }
        if left >= width - BORDER && top < BORDER {
            return HTTOPRIGHT as isize;
        }
        if left < BORDER && top >= height - BORDER {
            return HTBOTTOMLEFT as isize;
        }
        if left >= width - BORDER && top >= height - BORDER {
            return HTBOTTOMRIGHT as isize;
        }

        // Check edges
        if left < BORDER {
            return HTLEFT as isize;
        }
        if left >= width - BORDER {
            return HTRIGHT as isize;
        }
        if top < BORDER {
            return HTTOP as isize;
        }
        if top >= height - BORDER {
            return HTBOTTOM as isize;
        }

        // Title bar area
        if top < TITLEBAR {
            return HTCAPTION as isize;
        }

        HTCLIENT as isize
    }

    /// Force window to redraw frame
    pub fn redraw_frame(&self) -> Result<()> {
        unsafe {
            SetWindowPos(
                self.hwnd,
                None,
                0, 0, 0, 0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
            )?;
        }
        Ok(())
    }
}

/// High DPI support
pub fn enable_per_monitor_dpi_awareness() -> Result<()> {
    // Set process DPI awareness
    // This should be called very early in main()
    Ok(())
}

/// Get DPI for a window
pub fn get_window_dpi(hwnd: HWND) -> Result<u32> {
    // Use GetDpiForWindow on Windows 10 1607+
    Ok(96) // Default
}