- **Dictated text, printing and missing fonts hold up in the cases that broke them.**
  On Windows, text another program types (`SendInput` with `VK_PACKET`: dictation, text expanders)
  now arrives whatever modifiers are held, where Ctrl or the Windows key used to drop it, and its
  line breaks and tabs reach the field as text; Alt with a dictated space no longer opens the
  window menu. Timers, polls and other windows keep going while the Print dialog is open. A window
  has one native dialog at a time: `WindowHandle::print_dialog` answers `a modal request is already
  active` while the window's file dialog is open, and a file dialog asked for during printing opens
  when that is done. On every platform, switching the font families (`Tx::set_font_families`) to one
  that isn't installed no longer makes text vanish where the system has no symbol font to fall back
  on, and a letter only one of the app's own fonts has draws from it in both the sans and mono
  slots, where the other slot drew a missing glyph. On Linux, debug builds no longer allocate twice
  on every update to read the scheduler's wait time.
