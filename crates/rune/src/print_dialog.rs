//! Owned native print dialog. The application supplies the document renderer.

use crate::WindowHandle;

impl WindowHandle {
    /// Show the modal Windows Print dialog for a whole document on the window thread.
    /// Call outside frame and input callbacks, since the dialog runs a nested message loop.
    /// On acceptance, render receives the selected printer's borrowed HDC. It owns the
    /// StartDoc/EndDoc sequence and must neither delete nor retain the HDC. The driver
    /// handles copies and collation. Cancellation returns Ok(None). Other platforms
    /// and headless windows return an error without invoking the renderer.
    pub fn print_dialog<R>(
        &self,
        render: impl FnOnce(*mut std::ffi::c_void) -> R,
    ) -> Result<Option<R>, String> {
        #[cfg(windows)]
        {
            self.with_raw_handle(|handle| {
                let winit::raw_window_handle::RawWindowHandle::Win32(win) = handle.as_raw() else {
                    return Err("expected a Windows owner".into());
                };
                win32::show(win.hwnd.get() as _, render)
            })?
        }
        #[cfg(not(windows))]
        {
            let _ = render;
            Err("native printing is unavailable on this platform".into())
        }
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod win32 {
    use windows_sys::Win32::Foundation::{GlobalFree, HWND};
    use windows_sys::Win32::Graphics::Gdi::{DeleteDC, HDC};
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::Controls::Dialogs::{
        CommDlgExtendedError, PD_HIDEPRINTTOFILE, PD_NOPAGENUMS, PD_NOSELECTION, PD_RETURNDC,
        PD_USEDEVMODECOPIESANDCOLLATE, PRINTDLGW, PrintDlgW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

    struct Dialog(PRINTDLGW);

    impl Drop for Dialog {
        fn drop(&mut self) {
            // SAFETY: these outputs start null and belong to the caller of PrintDlgW.
            unsafe {
                if !self.0.hDC.is_null() {
                    DeleteDC(self.0.hDC);
                }
                for memory in [self.0.hDevMode, self.0.hDevNames] {
                    if !memory.is_null() {
                        GlobalFree(memory);
                    }
                }
            }
        }
    }

    pub(super) fn show<R>(owner: HWND, render: impl FnOnce(HDC) -> R) -> Result<Option<R>, String> {
        // SAFETY: the window handle is borrowed for this call. No process ID is requested.
        if unsafe { GetWindowThreadProcessId(owner, std::ptr::null_mut()) != GetCurrentThreadId() }
        {
            return Err("show the print dialog on the window thread".into());
        }
        let mut dialog = Dialog(PRINTDLGW {
            lStructSize: size_of::<PRINTDLGW>() as u32,
            hwndOwner: owner,
            Flags: PD_RETURNDC
                | PD_NOSELECTION
                | PD_NOPAGENUMS
                | PD_HIDEPRINTTOFILE
                | PD_USEDEVMODECOPIESANDCOLLATE,
            nCopies: 1,
            ..Default::default()
        });
        // SAFETY: dialog owns the initialized structure and all outputs through rendering.
        if unsafe { PrintDlgW(&mut dialog.0) } == 0 {
            // SAFETY: read on the same thread immediately after PrintDlgW.
            return match unsafe { CommDlgExtendedError() } {
                0 => Ok(None),
                code => Err(format!("PrintDlgW failed ({code:#x})")),
            };
        }
        if dialog.0.hDC.is_null() {
            return Err("no printer context returned".into());
        }
        Ok(Some(render(dialog.0.hDC)))
    }
}

#[cfg(test)]
#[test]
fn headless_window_never_opens_a_printer_or_renders() {
    assert!(
        WindowHandle::new("headless")
            .print_dialog(|_| panic!("unexpected printer"))
            .is_err()
    );
}
