//! Windows multi-select. Keep shell paths as UTF-16, including unpaired surrogates.
#![allow(unsafe_code)]

use super::{FileDialogError, FileDialogOptions, OpenFilesResult};
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use windows::Win32::Foundation::{E_POINTER, ERROR_CANCELLED, HWND};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_ALLOWMULTISELECT, FOS_FORCEFILESYSTEM, FileOpenDialog, IFileOpenDialog, IShellItem,
    IShellItemArray, SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
};
use windows::core::{HSTRING, PCWSTR, Result};

pub(super) fn open_files(
    window: &winit::window::Window,
    options: FileDialogOptions,
) -> impl Future<Output = OpenFilesResult> + 'static {
    let owner = crate::platform::win32::hwnd(window).map(|hwnd| hwnd as isize);
    async move {
        let owner = owner.ok_or_else(|| FileDialogError("missing file dialog owner".into()))?;
        let (send, receive) = futures_channel::oneshot::channel();
        std::thread::Builder::new()
            .name("rune-open-files".into())
            .spawn(move || {
                let result =
                    show(HWND(owner as _), &options).map_err(|e| FileDialogError(e.to_string()));
                // Hiding or closing the owner drops the receiver.
                send.send(result).ok();
            })
            .map_err(|e| FileDialogError(e.to_string()))?;
        receive
            .await
            .map_err(|_| FileDialogError("file dialog worker stopped".into()))?
    }
}

struct Apartment;

impl Apartment {
    fn enter() -> Result<Self> {
        // SAFETY: each successful initialization is balanced on this thread by Drop.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: balances Apartment::enter after all shell objects have dropped.
        unsafe { CoUninitialize() }
    }
}

fn show(owner: HWND, options: &FileDialogOptions) -> Result<Option<Vec<PathBuf>>> {
    let _apartment = Apartment::enter()?;
    let dialog = open_dialog(options)?;
    // SAFETY: only the owner handle crosses threads. All shell objects stay in this STA.
    unsafe {
        if let Err(e) = dialog.Show(Some(owner)) {
            if e.code() == ERROR_CANCELLED.to_hresult() {
                return Ok(None);
            }
            return Err(e);
        }
        let chosen = paths(&dialog.GetResults()?)?;
        Ok((!chosen.is_empty()).then_some(chosen))
    }
}

fn open_dialog(options: &FileDialogOptions) -> Result<IFileOpenDialog> {
    // SAFETY: the caller initialized COM. Filter strings live through SetFileTypes.
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetOptions(dialog.GetOptions()? | FOS_ALLOWMULTISELECT | FOS_FORCEFILESYSTEM)?;
        if !options.title.is_empty() {
            dialog.SetTitle(&HSTRING::from(&options.title))?;
        }
        if let Some(name) = &options.file_name {
            dialog.SetFileName(&HSTRING::from(name))?;
        }
        if let Some(dir) = &options.directory
            && let Ok(folder) = SHCreateItemFromParsingName::<_, _, IShellItem>(
                &HSTRING::from(dir.as_os_str()),
                None,
            )
        {
            dialog.SetFolder(&folder)?;
        }
        let filters: Vec<_> = options
            .filters
            .iter()
            .filter(|(_, extensions)| !extensions.is_empty())
            .map(|(name, extensions)| {
                let pattern = format!("*.{}", extensions.join(";*."));
                (HSTRING::from(name), HSTRING::from(pattern))
            })
            .collect();
        if !filters.is_empty() {
            let specs: Vec<_> = filters
                .iter()
                .map(|(name, pattern)| COMDLG_FILTERSPEC {
                    pszName: PCWSTR(name.as_ptr()),
                    pszSpec: PCWSTR(pattern.as_ptr()),
                })
                .collect();
            dialog.SetFileTypes(&specs)?;
        }
        Ok(dialog)
    }
}

fn paths(items: &IShellItemArray) -> Result<Vec<PathBuf>> {
    // SAFETY: the COM wrappers release each interface on drop. GetDisplayName returns
    // a task-allocated, NUL-terminated string that we copy before freeing it.
    unsafe {
        let mut paths = Vec::new();
        for index in 0..items.GetCount()? {
            let item = items.GetItemAt(index)?;
            let name = item.GetDisplayName(SIGDN_FILESYSPATH)?;
            if name.is_null() {
                return Err(E_POINTER.into());
            }
            let path = OsString::from_wide(name.as_wide());
            CoTaskMemFree(Some(name.0.cast()));
            paths.push(PathBuf::from(path));
        }
        Ok(paths)
    }
}

#[cfg(test)]
mod tests;
