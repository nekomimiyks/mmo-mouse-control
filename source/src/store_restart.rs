use std::time::Instant;

#[cfg(windows)]
use {
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    std::cell::Cell,
    windows_sys::Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::{
            Diagnostics::Debug::OutputDebugStringW,
            Recovery::{RegisterApplicationRestart, RESTART_NO_CRASH, RESTART_NO_HANG, RESTART_NO_REBOOT},
        },
        UI::{
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::{
                PostMessageW, ENDSESSION_CLOSEAPP, ENDSESSION_LOGOFF, WM_CLOSE, WM_ENDSESSION,
                WM_NCDESTROY, WM_QUERYENDSESSION,
            },
        },
    },
};

#[cfg(windows)]
const RESTART_FLAGS: u32 = RESTART_NO_CRASH | RESTART_NO_HANG | RESTART_NO_REBOOT;

#[cfg(windows)]
fn register_with_windows() -> windows_sys::core::HRESULT {
    // Restart the application in the updated package with its normal startup.
    unsafe { RegisterApplicationRestart(std::ptr::null(), RESTART_FLAGS) }
}

pub struct StoreRestart {
    #[cfg(windows)]
    window: Option<Box<UpdateWindow>>,
}

impl StoreRestart {
    pub fn register(creation: &eframe::CreationContext<'_>) -> Self {
        #[cfg(windows)]
        {
            if !crate::update::is_packaged() {
                return Self { window: None };
            }

            let result = register_with_windows();
            diagnostic(&format!("RegisterApplicationRestart: 0x{:08X}", result as u32));

            let window = creation.window_handle().ok().and_then(|handle| {
                let RawWindowHandle::Win32(handle) = handle.as_raw() else { return None };
                UpdateWindow::attach(handle.hwnd.get() as HWND)
            });
            if window.is_none() {
                diagnostic("Unable to attach the package update shutdown handler");
            }
            Self { window }
        }
        #[cfg(not(windows))]
        {
            let _ = creation;
            Self {}
        }
    }

    pub fn captures_edits(&self) -> bool {
        #[cfg(windows)]
        return self.window.is_some();
        #[cfg(not(windows))]
        false
    }

    pub fn set_save(&self, save: Box<dyn FnOnce()>) {
        #[cfg(windows)]
        if let Some(window) = &self.window {
            window.save.set(Some(save));
        }
        #[cfg(not(windows))]
        let _ = save;
    }

    pub fn closing_since(&self) -> Option<Instant> {
        #[cfg(windows)]
        return self.window.as_ref().and_then(|window| window.closing_since.get());
        #[cfg(not(windows))]
        None
    }
}

pub fn diagnostic(message: &str) {
    #[cfg(windows)]
    {
        let message = g600ctl::gui::single::wide(&format!("MMO Mouse Control: {message}\n"));
        unsafe { OutputDebugStringW(message.as_ptr()) };
    }
    #[cfg(not(windows))]
    eprintln!("MMO Mouse Control: {message}");
}

#[cfg(windows)]
struct UpdateWindow {
    handle: Cell<HWND>,
    update_query: Cell<bool>,
    save: Cell<Option<Box<dyn FnOnce()>>>,
    closing_since: Cell<Option<Instant>>,
}

#[cfg(windows)]
impl UpdateWindow {
    fn attach(handle: HWND) -> Option<Box<Self>> {
        let window = Box::new(Self {
            handle: Cell::new(handle),
            update_query: Cell::new(false),
            save: Cell::new(None),
            closing_since: Cell::new(None),
        });
        let id = (&*window as *const Self) as usize;
        // Both the callback and the owner run on the window's UI thread.
        if unsafe { SetWindowSubclass(handle, Some(Self::message), id, id) } != 0 {
            Some(window)
        } else {
            window.handle.set(std::ptr::null_mut());
            None
        }
    }

    fn begin_close(&self) {
        self.closing_since.set(Some(Instant::now()));
        // Windows can terminate the process as soon as WM_ENDSESSION returns.
        if let Some(save) = self.save.take() {
            save();
        }
    }

    unsafe extern "system" fn message(
        handle: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        id: usize,
        state: usize,
    ) -> LRESULT {
        let window = unsafe { &*(state as *const Self) };
        let is_update = lparam as u32 & (ENDSESSION_CLOSEAPP | ENDSESSION_LOGOFF) == ENDSESSION_CLOSEAPP;
        match message {
            WM_QUERYENDSESSION => {
                window.update_query.set(is_update);
                if is_update {
                    return 1;
                }
            }
            WM_ENDSESSION => {
                window.update_query.set(false);
                if wparam != 0 && is_update && window.closing_since.get().is_none() {
                    window.begin_close();
                    // Wake eframe through its normal close event, after returning to Windows.
                    unsafe { PostMessageW(handle, WM_CLOSE, 0, 0) };
                    return 0;
                }
            }
            WM_CLOSE if window.update_query.replace(false) && window.closing_since.get().is_none() => {
                // The Store may send WM_CLOSE as a fallback after the update query.
                window.begin_close();
            }
            WM_NCDESTROY => {
                unsafe { RemoveWindowSubclass(handle, Some(Self::message), id) };
                window.handle.set(std::ptr::null_mut());
            }
            _ => {}
        }
        unsafe { DefSubclassProc(handle, message, wparam, lparam) }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use windows_sys::Win32::{
        System::Recovery::{GetApplicationRestartSettings, UnregisterApplicationRestart, RESTART_NO_PATCH},
        UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, SendMessageW},
    };

    #[test]
    fn windows_registers_for_update_only() {
        let mut flags = 0;
        let mut command_line = [0u16; 1024];
        let mut length = command_line.len() as u32;
        assert_eq!(register_with_windows(), 0);
        // GetCurrentProcess's documented pseudo-handle.
        let settings = unsafe {
            GetApplicationRestartSettings((-1isize) as _, command_line.as_mut_ptr(), &mut length, &mut flags)
        };
        assert_eq!(unsafe { UnregisterApplicationRestart() }, 0);
        assert_eq!(settings, 0);
        assert_eq!(flags, RESTART_FLAGS);
        assert_eq!(flags & RESTART_NO_PATCH, 0);
        assert_eq!(command_line[0], 0);
    }

    #[test]
    fn store_close_fallback_finishes_save_before_destroying_window() {
        let class = g600ctl::gui::single::wide("STATIC");
        let handle = unsafe {
            CreateWindowExW(0, class.as_ptr(), std::ptr::null(), 0, 0, 0, 0, 0,
                std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null())
        };
        assert!(!handle.is_null());
        let window = UpdateWindow::attach(handle).expect("subclass");
        let saved = std::rc::Rc::new(Cell::new(false));
        let signal = saved.clone();
        window.save.set(Some(Box::new(move || signal.set(true))));
        unsafe { SendMessageW(handle, WM_QUERYENDSESSION, 0, ENDSESSION_CLOSEAPP as LPARAM) };
        assert!(!saved.get());
        unsafe { SendMessageW(handle, WM_CLOSE, 0, 0) };
        assert!(saved.get());
        assert!(window.handle.get().is_null());
    }

    #[test]
    fn update_shutdown_requires_confirmation() {
        let class = g600ctl::gui::single::wide("STATIC");
        let handle = unsafe {
            CreateWindowExW(0, class.as_ptr(), std::ptr::null(), 0, 0, 0, 0, 0,
                std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null())
        };
        assert!(!handle.is_null());
        let window = UpdateWindow::attach(handle).expect("subclass");
        let send = |message, wparam, flags| unsafe { SendMessageW(handle, message, wparam, flags) };
        let saved = std::rc::Rc::new(Cell::new(false));
        let signal = saved.clone();
        window.save.set(Some(Box::new(move || signal.set(true))));
        let update = ENDSESSION_CLOSEAPP as LPARAM;
        send(WM_QUERYENDSESSION, 0, update);
        assert!(window.closing_since.get().is_none());
        send(WM_ENDSESSION, 0, update);
        assert!(!window.update_query.get());
        assert!(window.closing_since.get().is_none());
        send(WM_ENDSESSION, 1, (ENDSESSION_CLOSEAPP | ENDSESSION_LOGOFF) as LPARAM);
        assert!(window.closing_since.get().is_none());
        send(WM_QUERYENDSESSION, 0, update);
        assert!(!saved.get());
        send(WM_ENDSESSION, 1, update);
        assert!(saved.get(), "save must finish before WM_ENDSESSION returns");
        assert!(window.closing_since.get().is_some());
        unsafe { DestroyWindow(handle) };
        assert!(window.handle.get().is_null());
    }
}

#[cfg(windows)]
impl Drop for UpdateWindow {
    fn drop(&mut self) {
        let handle = self.handle.get();
        if !handle.is_null() {
            let id = (self as *const Self) as usize;
            unsafe { RemoveWindowSubclass(handle, Some(Self::message), id) };
        }
    }
}
