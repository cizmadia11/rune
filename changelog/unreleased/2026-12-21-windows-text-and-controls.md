- **Windows text is as sharp and dark as the system's, and small controls read clearly.** An opaque
  window on Windows whose app doesn't call `App::font_smoothing` now draws subpixel text
  (`FontSmoothing::WindfoilRgb`) while the user has ClearType on, where it drew grayscale and
  regular weights looked thin and washed out at 100% to 150% scale. Transparent windows, text
  inside layers and GPUs without dual-source blending stay grayscale; other platforms don't change.
  Call `App::font_smoothing(FontSmoothing::WindfoilChromium)` to keep the old look. A `single_line`
  field centres its value, placeholder, caret and selection in a box taller than its line, where
  they sat at the top: an app that padded the top to centre the line by hand can drop that padding.
  In the kit, a checked or indeterminate `Checkbox` and a ticked Markdown task fill with the accent, a light palette's
  `Switch` has a white knob instead of a near-black one, and the neutral light `Switch` shows its
  track while off.
