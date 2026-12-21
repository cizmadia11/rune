use super::*;
use crate::platform::win32::native_dialog::claim;
use std::cell::Cell;
use std::rc::Rc;
use windows_sys::Win32::UI::Controls::Dialogs::PD_USEDEVMODECOPIESANDCOLLATE;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, HWND_MESSAGE, PM_REMOVE, PeekMessageW,
};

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

/// A message-only window: never visible, and never focused.
struct Owner(HWND);

impl Owner {
    fn new() -> Self {
        let class = windows_sys::core::w!("STATIC");
        // SAFETY: a predefined class; the window belongs to this thread and `Owner` destroys it.
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class,
                std::ptr::null(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        };
        assert!(!hwnd.is_null());
        Self(hwnd)
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        // SAFETY: this thread's own window.
        unsafe { DestroyWindow(self.0) };
    }
}

#[test]
fn print_waits_its_turn_behind_the_owners_file_dialog() {
    let owner = Owner::new();
    let busy = Err("a modal request is already active".to_owned());
    let file = claim(owner.0).unwrap();
    assert_eq!(post(owner.0, |_| panic!("opened over it")), busy);
    drop(file);
    // The refusal left nothing reserved.
    let answered = Rc::new(Cell::new(false));
    let answer = answered.clone();
    post(owner.0, move |result| {
        answer.set(matches!(result, Ok(None)));
    })
    .unwrap();
    assert!(claim(owner.0).is_none(), "queued print holds the window");
    let hwnd = owner.0;
    drop(owner); // Destroyed before the message dispatches, so no dialog opens.
    assert!(answered.get());
    assert!(claim(hwnd).is_some());
}

#[test]
fn the_event_loop_keeps_turning_while_the_dialog_is_open() {
    let turned = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let turn = turned.clone();
    crate::popup_menu::start(std::sync::Arc::new(move || {
        turn.store(true, Ordering::Relaxed);
    }));
    let owner = Owner::new();
    modal(owner.0, || {
        // What a dialog's modal loop does with its thread's messages.
        let deadline = crate::time::now() + std::time::Duration::from_secs(2);
        while !turned.load(Ordering::Relaxed) && crate::time::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(5));
            // SAFETY: pumps this test thread's own queue.
            unsafe {
                let mut msg = std::mem::zeroed();
                while PeekMessageW(&mut msg, owner.0, 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&msg);
                }
            }
        }
    });
    assert!(turned.load(Ordering::Relaxed));
}
