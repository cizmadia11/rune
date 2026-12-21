//! What a window's text takes from Windows' ClearType settings.
use super::cleartype;
use crate::FontSmoothing;

#[test]
fn opaque_windows_draw_subpixel_text_while_cleartype_is_on() {
    let (on, cleartype_kind, rgb) = (Some(1), Some(2), Some(1));
    assert_eq!(
        cleartype(false, || [Some(2), cleartype_kind, rgb]),
        Some(FontSmoothing::WindfoilRgb),
        "any nonzero BOOL enables smoothing"
    );
    assert_eq!(
        cleartype(false, || [on, cleartype_kind, rgb]),
        Some(FontSmoothing::WindfoilRgb)
    );
    assert_eq!(
        cleartype(true, || panic!(
            "transparent windows must skip system settings"
        )),
        None,
        "a transparent window"
    );
    assert_eq!(
        cleartype(false, || [Some(0), cleartype_kind, rgb]),
        None,
        "smoothing off"
    );
    assert_eq!(
        cleartype(false, || [on, Some(1), rgb]),
        None,
        "standard smoothing"
    );
    assert_eq!(
        cleartype(false, || [on, cleartype_kind, Some(0)]),
        None,
        "a blue-to-red panel"
    );
    assert_eq!(
        cleartype(false, || [None; 3]),
        None,
        "settings that can't be read"
    );
}
