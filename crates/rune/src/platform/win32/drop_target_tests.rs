use super::read_batch;
use std::os::windows::ffi::OsStrExt;

#[test]
fn only_a_non_null_global_medium_is_a_drop() {
    use super::{Medium, STGMEDIUM, TYMED_HGLOBAL};
    assert!(Medium(STGMEDIUM::default()).hdrop().is_none());
    let null = STGMEDIUM {
        tymed: TYMED_HGLOBAL.0 as u32,
        ..Default::default()
    };
    assert!(Medium(null).hdrop().is_none());
}

#[test]
fn native_names_survive_in_shell_order() {
    let long = format!(r"\\?\C:\{}文 🐟.txt ", "two words\\".repeat(40));
    let mut odd: Vec<_> = r"C:\a".encode_utf16().collect();
    odd.push(0xd800);
    let names = [long.encode_utf16().collect::<Vec<_>>(), odd];
    let paths = read_batch(2, |i, buf| {
        let name = &names[i as usize];
        if !buf.is_empty() {
            buf[..name.len()].copy_from_slice(name);
            buf[name.len()] = 0;
        }
        name.len() as u32
    })
    .unwrap();
    assert_eq!(paths.len(), names.len());
    for (path, name) in paths.iter().zip(names) {
        assert_eq!(path.as_os_str().encode_wide().collect::<Vec<_>>(), name);
    }
}

#[test]
fn one_failed_or_changed_read_rejects_every_name() {
    for result in [0, 1, 3] {
        assert!(
            read_batch(3, |i, buf| {
                if buf.is_empty() {
                    return 2;
                }
                buf[..3].copy_from_slice(&[65, 66, 0]);
                if i == 1 { result } else { 2 }
            })
            .is_none()
        );
    }
    assert!(read_batch(1, |_, _| 0).is_none());
    assert!(read_batch(1, |_, _| 2).is_none());
}
