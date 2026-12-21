use super::*;

#[test]
fn reconversion_uses_byte_offsets_and_utf16_lengths() {
    let text = ImeText {
        text: "a🐟本".into(),
        start: 7,
        selection: 0..0,
    };
    assert_eq!(reconversion_range(&text, 2, 2), Some(8..12));
    assert_eq!(reconversion_range(&text, 6, 1), Some(12..15));
    for (off, len) in [(1, 1), (2, 1), (4, 1), (6, u32::MAX)] {
        assert_eq!(reconversion_range(&text, off, len), None);
    }
}
