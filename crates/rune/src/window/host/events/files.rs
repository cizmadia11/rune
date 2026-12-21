use super::{ActiveEventLoop, Host};
use crate::window::file_drop::{FileDrop, FileStep};

impl Host {
    /// Hands the runtime the file drag winit reported since the last pass, in order: the files
    /// that entered, as one drag, and those dropped, as one drop, each at a fresh pointer
    /// sample; and, while the drag is over the window, a new sample, which redraws only when it
    /// changes the drop target. Runs even while the window is covered, as queued input does.
    pub(in crate::window) fn flush_files(&mut self, event_loop: &ActiveEventLoop) {
        #[cfg(target_os = "macos")]
        let native = self
            .win
            .as_ref()
            .map(|l| crate::platform::macos::drop::take(&l.window))
            .unwrap_or_default();
        #[cfg(target_os = "windows")]
        let native = self
            .win
            .as_ref()
            .map(|l| crate::platform::win32::drop_target::take(&l.window))
            .unwrap_or_default();
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let native: Vec<FileStep> = Vec::new();
        let Some(l) = self.win.as_ref().filter(|_| self.life.shown()) else {
            self.files = FileDrop::default();
            return;
        };
        let f = &mut self.files;
        let rt = self.app.rt_mut();
        let zoom = rt.zoom();
        let view_at = |(x, y): (f32, f32)| (x / zoom, y / zoom);
        let mut queued = false;
        // Native drop targets (AppKit, Win32 OLE) report each step in window points; winit's
        // fallback events omit the position, so the host samples the pointer for them.
        for step in native.into_iter().chain(std::mem::take(&mut f.steps)) {
            queued |= match step {
                FileStep::Enter(paths, Some(p)) => {
                    rt.drag_files(paths, Some(view_at(p)));
                    true
                }
                FileStep::Enter(paths, None) => {
                    let pointer = crate::input::drop_pointer::DropPointer::new();
                    f.at = pointer.sample(&l.window, zoom).or_else(|| rt.pointer());
                    f.pointer = Some(pointer);
                    rt.drag_files(paths, f.at);
                    true
                }
                FileStep::Move(p) => rt.drag_files_to(Some(view_at(p))),
                FileStep::Drop(paths, Some(p)) => {
                    rt.drop_files(paths, Some(view_at(p)));
                    true
                }
                #[cfg(windows)]
                FileStep::ReadFailed(p) => {
                    rt.drop_read_error(Some(view_at(p)));
                    true
                }
                FileStep::Drop(paths, None) => {
                    // A drop with no drag before it (Windows' WM_DROPFILES) samples too.
                    // On X11 only new() connects to the display for sampling.
                    let pointer = match f.pointer.take() {
                        Some(pointer) => pointer,
                        None => crate::input::drop_pointer::DropPointer::new(),
                    };
                    let at = pointer
                        .sample(&l.window, zoom)
                        .or(f.at.take())
                        .or_else(|| rt.pointer());
                    rt.drop_files(paths, at);
                    true
                }
                FileStep::Leave => {
                    f.pointer = None;
                    f.at = None;
                    rt.drag_files_leave();
                    true
                }
            };
        }
        // Sampled even when still, which also notices a target that unmounted under the drag.
        if !queued && let Some(at) = f.pointer.as_ref().and_then(|p| p.sample(&l.window, zoom)) {
            f.at = Some(at);
            queued = rt.drag_files_to(Some(at));
        }
        if !queued {
            return;
        }
        if !self.life.covered() && !l.minimized() {
            l.request_redraw();
        } else {
            self.covered_frame();
            self.shell(event_loop);
        }
    }
}
