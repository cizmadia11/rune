use std::cell::RefCell;

use windows_sys::Win32::UI::Accessibility::UiaRootObjectId;
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, IsWindowVisible, SendMessageW, WM_GETOBJECT};

use super::{answer, Adapter};
use crate::a11y::{AccessibilityLink, Actions, Activation};

/// Stands in for AccessKit's answer: converting it re-enters the window as
/// `UiaReturnRawElementProvider` can, and reports whether the nested message found the state free.
struct Reenters<'a>(&'a RefCell<u32>);

struct Nested(Option<u32>);

impl From<Reenters<'_>> for Nested {
    fn from(r: Reenters<'_>) -> Self {
        Nested(r.0.try_borrow_mut().ok().map(|mut v| {
            *v += 1;
            *v
        }))
    }
}

#[test]
fn the_answer_converts_after_the_borrow_ends() {
    let state = RefCell::new(0);
    let nested: Option<Nested> = answer(&state, |v| {
        *v = 1;
        Some(Reenters(&state))
    });
    assert_eq!(nested.map(|n| n.0), Some(Some(2)), "a nested WM_GETOBJECT during the conversion finds the state free");
    assert!(state.try_borrow_mut().is_ok(), "nothing stays borrowed");
}

#[test]
fn a_message_nested_in_the_build_falls_through_without_panicking() {
    let state = RefCell::new(0);
    let outer: Option<Option<u32>> = answer(&state, |_| Some(answer::<u32, u32, u32>(&state, |v| Some(*v))));
    assert_eq!(outer, Some(None), "the nested message finds the state borrowed and gets no answer");
}

/// Gold #3: the host shows its window only after making the adapter, so UI Automation's first
/// `WM_GETOBJECT` must already find it. The adapter answers a window that has never shown.
#[test]
fn the_adapter_answers_a_window_that_has_not_shown() {
    let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
    // SAFETY: a plain hidden STATIC window on this thread, destroyed below.
    let hwnd = unsafe { CreateWindowExW(0, class.as_ptr(), std::ptr::null(), 0, 0, 0, 100, 100, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null()) };
    assert!(!hwnd.is_null(), "the test window opens");
    // SAFETY: asks the live window this thread owns for its UI Automation root.
    let ask = || unsafe { SendMessageW(hwnd, WM_GETOBJECT, 0, UiaRootObjectId as isize) };
    assert_eq!(ask(), 0, "without the adapter, the window itself has no provider to give");
    let link = AccessibilityLink::new();
    // SAFETY: `hwnd` is live, owned by this thread, and destroyed after the adapter drops.
    let adapter = unsafe { Adapter::from_hwnd(hwnd as isize, Activation(link.shared.clone()), Actions(link.shared.clone())) };
    assert!(adapter.is_some(), "the adapter subclasses the hidden window");
    assert_ne!(ask(), 0, "the adapter answers UI Automation before the window shows");
    // SAFETY: reads a flag of the live window.
    assert_eq!(unsafe { IsWindowVisible(hwnd) }, 0, "answering did not show the window");
    drop(adapter);
    // SAFETY: the window this test created, on its own thread.
    unsafe { DestroyWindow(hwnd) };
}
