//! UI Automation for a window: AccessKit's adapter answers the window's `WM_GETOBJECT`.
//! It subclasses with `SetWindowSubclass`, which works at any time. Rune's host still makes it
//! before the window first shows, so no `WM_GETOBJECT` reaches the window before the adapter
//! answers it (Gold #3).

use std::cell::RefCell;

use accesskit_windows::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetFocus;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, WM_ACTIVATEAPP, WM_GETOBJECT, WM_KILLFOCUS, WM_SETFOCUS};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

use super::{Actions, Activation};

const SUBCLASS_ID: usize = 0x5255_4e41; // "RUNA"

struct State {
    adapter: accesskit_windows::Adapter,
    activation: Activation,
}

pub(super) struct Adapter {
    hwnd: isize,
    state: Box<RefCell<State>>,
}

unsafe extern "system" fn subclass(hwnd: windows_sys::Win32::Foundation::HWND, message: u32, wparam: usize, lparam: isize, _: usize, data: usize) -> isize {
    // SAFETY: `data` is the `RefCell<State>` the owner boxed; the owner removes this callback
    // before dropping it.
    let state = unsafe { &*(data as *const RefCell<State>) };
    match message {
        WM_GETOBJECT => {
            let result: Option<LRESULT> = answer(state, |s| s.adapter.handle_wm_getobject(WPARAM(wparam), LPARAM(lparam), &mut s.activation));
            if let Some(result) = result { return result.0; }
        }
        WM_SETFOCUS | WM_KILLFOCUS | WM_ACTIVATEAPP => {
            // A background thread can retain its active/focus window. When the process
            // returns, Windows can send WM_ACTIVATEAPP without a new WM_SETFOCUS.
            let focused = message != WM_KILLFOCUS && (message != WM_ACTIVATEAPP || wparam != 0) && window_focused(hwnd);
            update_focus(state, focused);
        }
        _ => {}
    }
    // SAFETY: forwarding the message this subclass received.
    unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
}

/// Builds `WM_GETOBJECT`'s answer under the borrow and converts it after the borrow ends.
/// Converting it calls `UiaReturnRawElementProvider`, which can send this window a nested
/// `WM_GETOBJECT` before it returns; that one must find `State` free, or it falls through to
/// the default proxy and UI Automation gets two providers for one window.
fn answer<S, A: Into<R>, R>(state: &RefCell<S>, build: impl FnOnce(&mut S) -> Option<A>) -> Option<R> {
    let built = state.try_borrow_mut().ok().and_then(|mut s| build(&mut s));
    built.map(Into::into)
}

/// A focus notification can synchronously reenter WM_GETOBJECT: release the borrow first.
fn update_focus(state: &RefCell<State>, focused: bool) {
    let events = state.try_borrow_mut().ok().and_then(|mut s| s.adapter.update_window_focus_state(focused));
    if let Some(events) = events { events.raise(); }
}

/// Native keyboard focus is local to an input queue; UIA keyboard focus is global.
/// Called on the window's owner thread, including its subclass callback.
fn window_focused(hwnd: windows_sys::Win32::Foundation::HWND) -> bool {
    // SAFETY: both APIs only read state; GetFocus reads this thread's input queue.
    unsafe { GetForegroundWindow() == hwnd && GetFocus() == hwnd }
}

impl Adapter {
    pub(super) fn new(window: &winit::window::Window, activation: Activation, actions: Actions) -> Option<Self> {
        let RawWindowHandle::Win32(h) = window.window_handle().ok()?.as_raw() else { return None };
        // SAFETY: winit's window is live and owned by this thread, and outlives the adapter.
        unsafe { Self::from_hwnd(h.hwnd.get(), activation, actions) }
    }

    /// # Safety
    /// `hwnd` is a live window this thread owns, and it outlives the adapter.
    unsafe fn from_hwnd(hwnd: isize, activation: Activation, actions: Actions) -> Option<Self> {
        let focused = window_focused(hwnd as _);
        let adapter = accesskit_windows::Adapter::new(HWND(hwnd as *mut _), focused, actions);
        let state = Box::new(RefCell::new(State { adapter, activation }));
        // SAFETY: the caller's window is live and owned by this thread; `state` outlives the
        // subclass, which `Drop` removes first.
        let ok = unsafe { SetWindowSubclass(hwnd as _, Some(subclass), SUBCLASS_ID, &*state as *const RefCell<State> as usize) };
        (ok != 0).then_some(Adapter { hwnd, state })
    }

    /// Announces what UIA events from AccessKit don't: children added, removed or reordered
    /// (`EVENT_OBJECT_REORDER`) and boxes moved by a scroll (`EVENT_OBJECT_LOCATIONCHANGE`), on
    /// the window's client object, as Win32 controls do.
    pub(super) fn notify(&self, changes: crate::runtime::a11y_tree::Changes) {
        use windows_sys::Win32::UI::Accessibility::NotifyWinEvent;
        use windows_sys::Win32::UI::WindowsAndMessaging::{CHILDID_SELF, EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_REORDER, OBJID_CLIENT};
        // SAFETY: plain notifications about a live window this thread owns.
        unsafe {
            if changes.structure { NotifyWinEvent(EVENT_OBJECT_REORDER, self.hwnd as _, OBJID_CLIENT, CHILDID_SELF as i32); }
            if changes.moved { NotifyWinEvent(EVENT_OBJECT_LOCATIONCHANGE, self.hwnd as _, OBJID_CLIENT, CHILDID_SELF as i32); }
        }
    }

    pub(super) fn update(&mut self, update: accesskit::TreeUpdate) {
        // Raised after the borrow ends: raising may bring a nested WM_GETOBJECT.
        // Reconcile after any nested native message that could not borrow the adapter.
        update_focus(&self.state, window_focused(self.hwnd as _));
        let events = self.state.try_borrow_mut().ok().and_then(|mut s| s.adapter.update_if_active(|| update));
        if let Some(events) = events { events.raise(); }
    }
}

impl Drop for Adapter {
    fn drop(&mut self) {
        // SAFETY: removes the callback installed in `new` before its state goes.
        unsafe { RemoveWindowSubclass(self.hwnd as _, Some(subclass), SUBCLASS_ID); }
    }
}

#[cfg(test)]
#[path = "windows_tests.rs"]
mod tests;
