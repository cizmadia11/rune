use super::*;
use std::cell::Cell;
use std::rc::Rc;
use windows_sys::Win32::UI::Controls::Dialogs::PD_USEDEVMODECOPIESANDCOLLATE;

#[test]
fn dispatch_is_deferred_once_and_modal_through_completion() {
    let shown = Rc::new(Cell::new(None));
    let result = shown.clone();
    let id = reserve(move |open| {
        assert!(reserve(|_| {}).is_err());
        result.set(Some(open));
    })
    .unwrap();
    assert_eq!(shown.get(), None);
    assert!(take(id.wrapping_add(1)).is_none());
    assert!(reserve(|_| {}).is_err());
    (take(id).unwrap().run)(true);
    assert_eq!(shown.get(), Some(true));
    assert!(take(id).is_none());
    let id = reserve(|open| assert!(!open)).unwrap();
    (take(id).unwrap().run)(false);
}

#[test]
fn failed_post_releases_modal_guard_without_opening() {
    let id = reserve(|_| panic!("post failed")).unwrap();
    drop(take(id));
    assert!(crate::popup_menu::enter_menu_loop().is_some());
}

#[test]
fn renderer_gets_application_copy_count_and_collation() {
    let mut native = options(std::ptr::null_mut());
    assert_eq!(native.Flags & PD_USEDEVMODECOPIESANDCOLLATE, 0);
    assert_ne!(native.Flags & PD_RETURNDC, 0);
    native.nCopies = 4;
    for collate in [false, true] {
        if collate {
            native.Flags |= PD_COLLATE;
        }
        let selected = printer(&native);
        let context = PrintContext(&selected);
        assert_eq!((context.copies(), context.collated()), (4, collate));
    }
}
