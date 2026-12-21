//! One native dialog at a time over each window. The Print dialog runs a modal loop on the
//! window's thread and a file dialog runs on its own thread, so neither knows of the other and
//! both could open over one window, each disabling and then enabling it under the other.

use std::cell::RefCell;

use windows_sys::Win32::Foundation::HWND;

thread_local! {
    /// The windows of this thread with a dialog open or queued.
    static OWNERS: RefCell<Vec<HWND>> = const { RefCell::new(Vec::new()) };
}

/// A window's one native dialog, until dropped.
pub(crate) struct OwnerClaim(HWND);

/// Hold a shared borrow so an unexpected claim in an idle turn fails the test.
#[cfg(test)]
pub(crate) fn with_borrowed_owners(f: impl FnOnce()) {
    OWNERS.with_borrow(|_| f());
}

impl Drop for OwnerClaim {
    fn drop(&mut self) {
        OWNERS
            .try_with(|owners| owners.borrow_mut().retain(|o| *o != self.0))
            .ok();
    }
}

/// Claims `owner` for a dialog about to open, or `None` while it has one.
pub(crate) fn claim(owner: HWND) -> Option<OwnerClaim> {
    OWNERS.with_borrow_mut(|owners| {
        if owners.contains(&owner) {
            return None;
        }
        owners.push(owner);
        Some(OwnerClaim(owner))
    })
}
