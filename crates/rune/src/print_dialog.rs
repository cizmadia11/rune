//! Deferred Windows print dialog. The application supplies the document renderer.

use crate::WindowHandle;

struct Printer {
    copies: u16,
    collated: bool,
    #[cfg(windows)]
    dc: windows_sys::Win32::Graphics::Gdi::HDC,
}

/// Printer selected for a whole document. Only valid during the print callback.
pub struct PrintContext<'a>(&'a Printer);

impl PrintContext<'_> {
    /// Number of copies the application must render.
    pub fn copies(&self) -> u16 {
        self.0.copies
    }

    /// If true, render complete documents in sequence. Otherwise repeat each page.
    pub fn collated(&self) -> bool {
        self.0.collated
    }

    /// Borrow the printer DC for StartDoc through EndDoc. Do not retain or delete it.
    #[cfg(windows)]
    pub fn hdc(&self) -> windows_sys::Win32::Graphics::Gdi::HDC {
        self.0.dc
    }
}

impl WindowHandle {
    /// Queue the Windows Print dialog from the window thread, including input callbacks.
    /// Returns an error without calling the callback if the request cannot be queued
    /// (including unsupported platforms, headless windows and nested modal requests).
    ///
    /// The callback runs on the window thread after dispatch. Cancellation or owner
    /// destruction before opening yields Ok(None). On acceptance, the application
    /// renders the requested copies and collation using the borrowed context.
    pub fn print_dialog(
        &self,
        answer: impl FnOnce(Result<Option<PrintContext<'_>>, String>) + 'static,
    ) -> Result<(), String> {
        #[cfg(windows)]
        {
            self.with_raw_handle(|handle| {
                let winit::raw_window_handle::RawWindowHandle::Win32(win) = handle.as_raw() else {
                    return Err("expected a Windows owner".into());
                };
                win32::post(win.hwnd.get() as _, answer)
            })?
        }
        #[cfg(not(windows))]
        {
            let _ = answer;
            Err("native printing is unavailable on this platform".into())
        }
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod win32 {
    use super::{PrintContext, Printer};
    use std::cell::RefCell;
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
    use windows_sys::Win32::Foundation::{GlobalFree, HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{DeleteDC, InvalidateRect};
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::Controls::Dialogs::{
        CommDlgExtendedError, PD_COLLATE, PD_HIDEPRINTTOFILE, PD_NOPAGENUMS, PD_NOSELECTION,
        PD_RETURNDC, PRINTDLGW, PrintDlgW,
    };
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowThreadProcessId, PostMessageW, RegisterWindowMessageW, WM_NCDESTROY,
    };

    struct Pending {
        id: usize,
        run: Box<dyn FnOnce(bool)>,
    }

    thread_local! {
        static PENDING: RefCell<Option<Pending>> = const { RefCell::new(None) };
    }

    fn reserve(run: impl FnOnce(bool) + 'static) -> Result<usize, String> {
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        let guard =
            crate::popup_menu::enter_menu_loop().ok_or("a modal request is already active")?;
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        PENDING.set(Some(Pending {
            id,
            run: Box::new(move |open| {
                let _guard = guard;
                run(open);
            }),
        }));
        Ok(id)
    }

    fn take(id: usize) -> Option<Pending> {
        PENDING.with_borrow_mut(|slot| slot.take_if(|p| p.id == id))
    }

    fn message() -> u32 {
        static MESSAGE: OnceLock<u32> = OnceLock::new();
        // SAFETY: the static name is NUL terminated.
        *MESSAGE.get_or_init(|| unsafe {
            RegisterWindowMessageW(windows_sys::core::w!("Rune::PrintDialog"))
        })
    }

    pub(super) fn post(
        owner: HWND,
        answer: impl FnOnce(Result<Option<PrintContext<'_>>, String>) + 'static,
    ) -> Result<(), String> {
        // SAFETY: owner is borrowed from the live window. No process ID is requested.
        if unsafe { GetWindowThreadProcessId(owner, std::ptr::null_mut()) != GetCurrentThreadId() }
        {
            return Err("queue the print dialog on the window thread".into());
        }
        let msg = message();
        if msg == 0 {
            return Err("cannot register the print message".into());
        }
        let claim = crate::platform::win32::native_dialog::claim(owner)
            .ok_or("a modal request is already active")?;
        let id = reserve(move |open| {
            // Held until the application has rendered, so no file dialog opens meanwhile.
            let _claim = claim;
            if !open {
                return answer(Ok(None));
            }
            match show(owner) {
                Ok(Some(dialog)) => answer(Ok(Some(PrintContext(&printer(&dialog.native))))),
                Ok(None) => answer(Ok(None)),
                Err(error) => answer(Err(error)),
            }
        })?;
        // SAFETY: this thread owns the window. Only an ID crosses Win32, never a pointer
        // to the callback. The subclass is removed at dispatch, destruction or post failure.
        unsafe {
            if SetWindowSubclass(owner, Some(procedure), id, 0) != 0 {
                if PostMessageW(owner, msg, id, 0) != 0 {
                    return Ok(());
                }
                RemoveWindowSubclass(owner, Some(procedure), id);
            }
        }
        drop(take(id));
        Err("cannot post the print dialog".into())
    }

    unsafe extern "system" fn procedure(
        hwnd: HWND,
        msg: u32,
        w: WPARAM,
        l: LPARAM,
        id: usize,
        _: usize,
    ) -> LRESULT {
        let open = msg == message() && w == id;
        if open || msg == WM_NCDESTROY {
            // SAFETY: detach this subclass before the modal loop pumps any more messages.
            unsafe {
                RemoveWindowSubclass(hwnd, Some(procedure), id);
            }
            if let Some(pending) = take(id)
                && std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (pending.run)(open)))
                    .is_err()
            {
                eprintln!("rune: print callback panicked");
            }
            if open {
                // The frame it asks for opens a file dialog that waited for this one.
                // SAFETY: asks this thread's window for a paint; one destroyed meanwhile fails.
                unsafe {
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                return 0;
            }
        }
        // SAFETY: pass other messages, including destruction, to the remaining procedures.
        unsafe { DefSubclassProc(hwnd, msg, w, l) }
    }

    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            // SAFETY: balances this thread's successful OleInitialize, including S_FALSE.
            unsafe { OleUninitialize() }
        }
    }

    struct Dialog {
        native: PRINTDLGW,
        _apartment: Apartment,
    }

    impl Drop for Dialog {
        fn drop(&mut self) {
            // SAFETY: these outputs start null and belong to the caller of PrintDlgW.
            unsafe {
                if !self.native.hDC.is_null() {
                    DeleteDC(self.native.hDC);
                }
                for memory in [self.native.hDevMode, self.native.hDevNames] {
                    if !memory.is_null() {
                        GlobalFree(memory);
                    }
                }
            }
        }
    }

    fn options(owner: HWND) -> PRINTDLGW {
        // Leave PD_USEDEVMODECOPIESANDCOLLATE clear so even single-copy drivers
        // allow application-managed copies, returned in nCopies and PD_COLLATE.
        PRINTDLGW {
            lStructSize: size_of::<PRINTDLGW>() as u32,
            hwndOwner: owner,
            Flags: PD_RETURNDC | PD_NOSELECTION | PD_NOPAGENUMS | PD_HIDEPRINTTOFILE,
            nCopies: 1,
            ..Default::default()
        }
    }

    fn printer(native: &PRINTDLGW) -> Printer {
        Printer {
            dc: native.hDC,
            copies: native.nCopies.max(1),
            collated: native.Flags & PD_COLLATE != 0,
        }
    }

    /// Runs a dialog's modal loop, asking for the event loop's idle turns as menus do, so
    /// timers, polls and other windows keep going while the dialog is open.
    fn modal<R>(owner: HWND, run: impl FnOnce() -> R) -> R {
        let _turns = crate::popup_menu::turns(owner);
        run()
    }

    fn show(owner: HWND) -> Result<Option<Dialog>, String> {
        // SAFETY: initialize OLE on this window thread before calling the driver.
        unsafe { OleInitialize(None) }.map_err(|e| e.to_string())?;
        let native = options(owner);
        let mut dialog = Dialog {
            native,
            _apartment: Apartment,
        };
        // SAFETY: the owner received our message and dialog owns all outputs through rendering.
        let accepted = modal(owner, || unsafe { PrintDlgW(&mut dialog.native) }) != 0;
        if !accepted {
            // SAFETY: read on the same thread, with no other common dialog since PrintDlgW.
            return match unsafe { CommDlgExtendedError() } {
                0 => Ok(None),
                code => Err(format!("PrintDlgW failed ({code:#x})")),
            };
        }
        if dialog.native.hDC.is_null() {
            return Err("no printer context returned".into());
        }
        Ok(Some(dialog))
    }

    #[cfg(test)]
    mod tests;
}

#[cfg(test)]
mod tests;
