//! Window close requests and notifications shared by native and virtual desktop windows.

use super::{App, Tx};
use crate::el::Shell;
use crate::runtime::Runtime;

pub(crate) struct CloseHooks<S> {
    pub(crate) requested: Option<fn(&mut S, &mut Tx) -> bool>,
    pub(crate) closed: Option<fn(&mut S, &mut Tx)>,
}

impl<S> Default for CloseHooks<S> {
    fn default() -> Self { Self { requested: None, closed: None } }
}

impl<S: 'static> App<S> {
    /// Decide whether this window may close. Return `true` to close normally, or `false`
    /// to keep it open without hiding it or running [`Self::on_close`].
    ///
    /// The close button, window shortcuts, [`Tx::close_window`], [`crate::AppHandle::close`]
    /// and [`crate::WindowHandle::close`] all ask first. To confirm unsaved edits, show a
    /// prompt in your state and return `false`. After saving or discarding, clear the dirty
    /// flag and call `tx.close_window()` from the prompt's handler. This hook runs again.
    ///
    /// Applies to individual windows. App quit and session shutdown bypass this hook
    /// (see [`Self::on_quit`]).
    pub fn on_close_requested(mut self, f: fn(&mut S, &mut Tx) -> bool) -> Self {
        self.close.requested = Some(f);
        self
    }

    /// Runs whenever the window closes (close button, `Tx::close_window`, `AppHandle::close`,
    /// macOS Quit from the menu, Cmd-Q or the Dock), before it goes: flush drafts, stop previews.
    /// Its `Tx::quit` quits.
    pub fn on_close(mut self, f: fn(&mut S, &mut Tx)) -> Self {
        self.close.closed = Some(f);
        self
    }
}

impl<S: 'static> CloseHooks<S> {
    pub(crate) fn allows(&self, rt: &mut Runtime<S>) -> bool {
        let Some(ask) = self.requested else { return true };
        // A native close can beat the redraw that delivers the last keystroke.
        if rt.has_pending_input() { rt.frame(0.0); }
        let mut allow = false;
        rt.update(|s, tx| allow = ask(s, tx));
        // Coalesce another close from this same turn. Quit and relaunch still win.
        if rt.shell_request == Some(Shell::Close) { rt.shell_request = None; }
        allow
    }

    pub(crate) fn notify(&self, rt: &mut Runtime<S>) {
        if let Some(f) = self.closed { rt.update(f); }
    }
}
