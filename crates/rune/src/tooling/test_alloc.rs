//! The lib test binary's allocator: the system one, counting this thread's allocations,
//! so a test can assert what a call allocates.

#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counting;
thread_local! {
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
}
fn track(allocs: usize) {
    ALLOCS.try_with(|c| c.set(c.get() + allocs)).ok();
}
// SAFETY: forwards to the system allocator, counting calls on this thread.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        track(1);
        // SAFETY: caller upholds `GlobalAlloc::alloc` preconditions (`l` has non-zero size).
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        // SAFETY: caller upholds `GlobalAlloc::dealloc` preconditions (`p` came from `alloc` with `l`).
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        track(1);
        // SAFETY: caller upholds `GlobalAlloc::realloc` preconditions (`p`/`l` live, `n` non-zero).
        unsafe { System.realloc(p, l, n) }
    }
}
#[global_allocator]
static COUNTING: Counting = Counting;

/// Allocations made on this thread so far.
pub(crate) fn allocs() -> usize { ALLOCS.with(Cell::get) }
