use super::*;
use windows::Win32::UI::Shell::{ILCreateFromPathW, ILFree, SHCreateShellItemArrayFromIDLists};

#[test]
fn multi_select_uses_filesystem_items_without_showing_the_dialog() {
    let _apartment = Apartment::enter().unwrap();
    let options = FileDialogOptions {
        title: "Add PDFs".into(),
        directory: Some(std::env::temp_dir()),
        ..Default::default()
    }
    .filter("PDF", &["pdf"]);
    let dialog = open_dialog(&options).unwrap();
    // SAFETY: the dialog belongs to this thread's apartment and has never been shown.
    unsafe {
        let flags = dialog.GetOptions().unwrap();
        assert!(flags.contains(FOS_ALLOWMULTISELECT | FOS_FORCEFILESYSTEM));
        assert!(dialog.GetResults().is_err());
    }
}

#[test]
fn shell_item_array_preserves_order_and_unicode() {
    let _apartment = Apartment::enter().unwrap();
    let dir = std::env::temp_dir().join(format!("rune-files-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let expected = ["z.pdf", "文件 📄.pdf", "a.pdf"].map(|name| dir.join(name));
    for path in &expected {
        std::fs::write(path, []).unwrap();
    }
    // SAFETY: the shell copies the PIDLs into the array. Free our copies after the call.
    let items = unsafe {
        let ids = expected
            .each_ref()
            .map(|path| ILCreateFromPathW(&HSTRING::from(path.as_os_str())).cast_const());
        let items = if ids.iter().any(|id| id.is_null()) {
            Err(E_POINTER.into())
        } else {
            SHCreateShellItemArrayFromIDLists(&ids)
        };
        for id in ids {
            if !id.is_null() {
                ILFree(Some(id));
            }
        }
        items
    };
    let actual = items.and_then(|items| paths(&items));
    for path in &expected {
        std::fs::remove_file(path).unwrap();
    }
    std::fs::remove_dir(dir).unwrap();
    assert_eq!(actual.unwrap(), expected);
}
