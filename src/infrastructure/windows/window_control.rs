use gpui::App;
use gpui::Window;

use crate::domain::settings::TopmostPreference;

/// Outcome of probing whether a primary Study Time instance is already running.
pub enum SingleInstanceOutcome {
    Primary(SingleInstanceGuard),
    SecondarySignaled,
}

/// Holds the OS-level single-instance wake event handle for the primary process.
pub struct SingleInstanceGuard {
    #[cfg(windows)]
    event_handle: isize,
}

impl SingleInstanceGuard {
    /// Non-blocking check returning `true` if a secondary launch requested showing the window.
    #[must_use]
    pub fn poll_wake_requested(&self) -> bool {
        #[cfg(windows)]
        {
            use windows::Win32::Foundation::HANDLE;
            use windows::Win32::Foundation::WAIT_OBJECT_0;
            use windows::Win32::System::Threading::WaitForSingleObject;

            let handle = HANDLE(self.event_handle as *mut core::ffi::c_void);
            unsafe { WaitForSingleObject(handle, 0) == WAIT_OBJECT_0 }
        }
        #[cfg(not(windows))]
        {
            false
        }
    }
}

#[cfg(windows)]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::Foundation::HANDLE;

        let handle = HANDLE(self.event_handle as *mut core::ffi::c_void);
        unsafe {
            let _ = CloseHandle(handle);
        }
    }
}

/// Ensures only one Study Time instance runs per user session.
///
/// If an instance is already running (even hidden in the tray), signals it to open
/// and focus the main window, returning `SingleInstanceOutcome::SecondarySignaled`.
#[must_use]
pub fn acquire_single_instance_or_signal_existing() -> SingleInstanceOutcome {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::Foundation::ERROR_ALREADY_EXISTS;
        use windows::Win32::Foundation::GetLastError;
        use windows::Win32::System::Threading::CreateEventW;
        use windows::Win32::System::Threading::SetEvent;
        use windows::core::w;

        let event_name = w!("Local\\StudyTimeWakeWindowEvent");
        if let Ok(handle) = unsafe { CreateEventW(None, false, false, event_name) } {
            let already_exists = unsafe { GetLastError() == ERROR_ALREADY_EXISTS };
            if already_exists {
                unsafe {
                    let _ = SetEvent(handle);
                    let _ = CloseHandle(handle);
                }
                return SingleInstanceOutcome::SecondarySignaled;
            }
            return SingleInstanceOutcome::Primary(SingleInstanceGuard {
                event_handle: handle.0 as isize,
            });
        }
        SingleInstanceOutcome::Primary(SingleInstanceGuard { event_handle: 0 })
    }
    #[cfg(not(windows))]
    {
        SingleInstanceOutcome::Primary(SingleInstanceGuard {})
    }
}

/// Applies or clears the Win32 `HWND_TOPMOST` flag asynchronously on a GPUI window.
pub fn set_window_topmost(window: &Window, preference: TopmostPreference) {
    #[cfg(windows)]
    {
        use raw_window_handle::HasWindowHandle;
        use raw_window_handle::RawWindowHandle;
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::HWND_NOTOPMOST;
        use windows::Win32::UI::WindowsAndMessaging::HWND_TOPMOST;
        use windows::Win32::UI::WindowsAndMessaging::SWP_ASYNCWINDOWPOS;
        use windows::Win32::UI::WindowsAndMessaging::SWP_NOACTIVATE;
        use windows::Win32::UI::WindowsAndMessaging::SWP_NOMOVE;
        use windows::Win32::UI::WindowsAndMessaging::SWP_NOSIZE;
        use windows::Win32::UI::WindowsAndMessaging::SetWindowPos;

        if let Ok(handle) = HasWindowHandle::window_handle(window)
            && let RawWindowHandle::Win32(win32) = handle.as_raw()
        {
            let hwnd = HWND(win32.hwnd.get() as *mut core::ffi::c_void);
            let insert_after = match preference {
                TopmostPreference::AlwaysOnTop => HWND_TOPMOST,
                TopmostPreference::Standard => HWND_NOTOPMOST,
            };
            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    Some(insert_after),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
                );
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (window, preference);
    }
}

/// Hides a specific native window asynchronously without destroying its GPUI entity state.
pub fn hide_native_window(window: &Window) {
    #[cfg(windows)]
    {
        use raw_window_handle::HasWindowHandle;
        use raw_window_handle::RawWindowHandle;
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
        use windows::Win32::UI::WindowsAndMessaging::ShowWindowAsync;

        if let Ok(handle) = HasWindowHandle::window_handle(window)
            && let RawWindowHandle::Win32(win32) = handle.as_raw()
        {
            let hwnd = HWND(win32.hwnd.get() as *mut core::ffi::c_void);
            unsafe {
                let _ = ShowWindowAsync(hwnd, SW_HIDE);
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = window;
    }
}

/// Shows, restores, and schedules foreground activation for a native window without
/// re-entering GPUI's `App` borrow synchronously during `WndProc` callbacks.
pub fn show_and_focus_native_window(window: &Window, cx: &App) {
    #[cfg(windows)]
    {
        use raw_window_handle::HasWindowHandle;
        use raw_window_handle::RawWindowHandle;
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::IsIconic;
        use windows::Win32::UI::WindowsAndMessaging::SW_RESTORE;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOW;
        use windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow;
        use windows::Win32::UI::WindowsAndMessaging::ShowWindowAsync;

        if let Ok(handle) = HasWindowHandle::window_handle(window)
            && let RawWindowHandle::Win32(win32) = handle.as_raw()
        {
            let raw_hwnd = win32.hwnd.get();
            let hwnd = HWND(raw_hwnd as *mut core::ffi::c_void);
            unsafe {
                let _ = ShowWindowAsync(hwnd, SW_SHOW);
                if IsIconic(hwnd).as_bool() {
                    let _ = ShowWindowAsync(hwnd, SW_RESTORE);
                }
            }
            cx.foreground_executor()
                .spawn(async move {
                    let hwnd = HWND(raw_hwnd as *mut core::ffi::c_void);
                    unsafe {
                        let _ = SetForegroundWindow(hwnd);
                    }
                })
                .detach();
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (window, cx);
    }
}
