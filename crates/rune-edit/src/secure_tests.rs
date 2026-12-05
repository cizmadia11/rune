use super::*;

#[test]
fn masking_reads_the_secure_setting_the_reveal_toggle_and_the_line_mode() {
    let hidden = Masking::Hidden { multiline: false };
    assert_eq!(TextEdit::new("pw").masking(), Masking::Plain);
    assert_eq!(TextEdit::new("pw").secure().masking(), hidden, "a field not yet mounted is single-line");
    assert_eq!(TextEdit::new("pw").secure().revealed(true).masking(), Masking::Shown);

    // The toggle is kept on a plain field, so builders may set it before `secure`.
    let mut e = TextEdit::new("pw").revealed(true);
    assert_eq!((e.masking(), e.display().0.as_str()), (Masking::Plain, "pw"));
    e.set_secure(true);
    assert_eq!(e.masking(), Masking::Shown);
    e.set_secure(false);
    e.set_secure(true);
    assert_eq!(e.masking(), Masking::Shown, "turning secure off and on keeps the toggle");

    e.set_revealed(false);
    e.set_single_line(false);
    assert_eq!(e.masking(), Masking::Hidden { multiline: true });
    assert!(e.is_masked() && e.is_hidden_multiline());
    e.set_single_line(true);
    assert!(e.is_masked() && !e.is_hidden_multiline());
}

#[test]
fn conceal_keeps_exactly_the_mask_the_hidden_field_drew() {
    for (single, text) in [(true, "hé🙂"), (false, "two\nlines"), (true, ""), (false, "")] {
        let mut e = TextEdit::new(text).secure();
        e.set_single_line(single);
        let drawn = e.display().0;
        e.set_revealed(true);
        e.conceal();
        assert_eq!(e.masking(), Masking::Hidden { multiline: !single });
        assert_eq!((e.text.as_str(), e.display().0), (drawn.as_str(), drawn.clone()));
    }
    let mut plain = TextEdit::new("kept").revealed(true);
    plain.conceal();
    assert_eq!((plain.text.as_str(), plain.is_revealed()), ("kept", true), "a plain field has nothing to conceal");
}

#[test]
fn a_hidden_field_maps_a_caret_left_inside_a_character_to_its_start() {
    // An app replaced `text` and left the caret where the old text had a boundary.
    let mut e = TextEdit::new("🙂é").secure();
    e.anchor = 1;
    e.focus = 5;
    assert_eq!(e.display_index(1), 0, "inside the emoji: before its bullet");
    assert_eq!(e.display_index(5), '•'.len_utf8(), "inside the é: after the emoji's bullet");
    assert_eq!(e.display_selection_range(e.anchor, e.focus), (0, '•'.len_utf8()));
    assert_eq!(e.display_index(99), 2 * '•'.len_utf8(), "past the end: after the last bullet");
}
