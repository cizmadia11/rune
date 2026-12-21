use super::*;
use crate::{
    Cx, El, Env, PhysicalInput, PhysicalKeyCode, Runtime, TextEdit, TextStyle, text_input,
};

#[derive(Default)]
struct Field {
    edit: TextEdit,
    opened: bool,
}

fn field(s: &Field, _: &mut Cx<Field>) -> El {
    text_input(&s.edit, TextStyle::new(14.0, 400.0))
        .key("reply")
        .size(200.0, 40.0)
        .on_edit(|s: &mut Field| &mut s.edit)
}

#[test]
fn dvorak_shift_command_o_reaches_the_app_with_a_field_focused() {
    let mut rt = Runtime::new(Field::default(), field, (200.0, 40.0), Env::new(true, 1.0));
    rt.on_key = Some(|s, ev, _| {
        if ev.key == Key::Command('o') && ev.mods.shift {
            s.opened = true;
            return true;
        }
        false
    });
    rt.frame(0.0);
    let (x, y) = rt.find("reply").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    // Dvorak O lives on ANSI S; the logical chord must win over that position.
    let command = if cfg!(target_os = "macos") {
        ModifiersState::SUPER
    } else {
        ModifiersState::CONTROL
    };
    let logical = map_key(
        &WKey::Character("O".into()),
        command | ModifiersState::SHIFT,
    )
    .unwrap();
    rt.physical_with_fallback(
        PhysicalInput::Key {
            key: PhysicalKeyCode::KeyS,
            mods: logical.mods,
            pressed: true,
            repeat: false,
        },
        Some(logical),
    );
    rt.frame(0.0);
    assert!(rt.state.opened);
    assert!(
        rt.state.edit.text.is_empty(),
        "the chord did not type into the field"
    );
}

#[test]
fn dvorak_paste_uses_the_logical_character_not_the_physical_period() {
    let mut rt = Runtime::new(Field::default(), field, (200.0, 40.0), Env::new(true, 1.0));
    rt.frame(0.0);
    let (x, y) = rt.find("reply").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    // macOS supplies charactersIgnoringModifiers="v" at ANSI Period (47)
    // on Dvorak, including a synthesized Command-V from a dictation app.
    let command = if cfg!(target_os = "macos") {
        ModifiersState::SUPER
    } else {
        ModifiersState::CONTROL
    };
    let logical = map_key(&WKey::Character("v".into()), command).unwrap();
    assert_eq!(logical.key, Key::Command('v'));
    rt.physical_with_fallback(
        PhysicalInput::Key {
            key: PhysicalKeyCode::Period,
            mods: logical.mods,
            pressed: true,
            repeat: false,
        },
        Some(logical),
    );
    rt.frame(0.0);
    let target = rt
        .edit
        .paste_request
        .take()
        .expect("Dvorak Command-V requests the clipboard");
    rt.paste_result(target, crate::ClipboardContent::new("Dictated reply"));
    rt.frame(0.0);
    assert_eq!(rt.state.edit.text, "Dictated reply");
}

#[cfg(windows)]
#[test]
fn windows_text_and_ime_survive_select_copy_cut_undo_redo_and_paste() {
    let mut rt = Runtime::new(Field::default(), field, (200.0, 40.0), Env::new(true, 1.0));
    rt.frame(0.0);
    let (x, y) = rt.find("reply").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    let fallback = WKey::Character("a".into());
    let dictated = "a 🐟 café";
    assert!(committed_text(&fallback, Some("a"), ModifiersState::CONTROL).is_none());
    rt.key(committed_text(&fallback, Some(dictated), ModifiersState::empty()).unwrap());
    rt.frame(0.0);
    rt.ime(crate::Ime::Commit("日本".into()));
    rt.frame(0.0);
    let expected = "a 🐟 café日本";
    assert_eq!(rt.state.edit.text, expected);
    let command = |rt: &mut Runtime<Field>, key, letter: &str| {
        let logical = map_key(&WKey::Character(letter.into()), ModifiersState::CONTROL).unwrap();
        rt.physical_with_fallback(
            PhysicalInput::Key {
                key,
                mods: logical.mods,
                pressed: true,
                repeat: false,
            },
            Some(logical),
        );
        rt.frame(0.0);
    };
    command(&mut rt, PhysicalKeyCode::KeyA, "a");
    assert_eq!(rt.state.edit.selected(), expected);
    command(&mut rt, PhysicalKeyCode::KeyC, "c");
    assert_eq!(rt.copy_request.as_ref().unwrap().content().text(), expected);
    command(&mut rt, PhysicalKeyCode::KeyX, "x");
    assert!(rt.state.edit.text.is_empty());
    command(&mut rt, PhysicalKeyCode::KeyZ, "z");
    assert_eq!(rt.state.edit.text, expected);
    command(&mut rt, PhysicalKeyCode::KeyY, "y");
    assert!(rt.state.edit.text.is_empty());
    command(&mut rt, PhysicalKeyCode::KeyV, "v");
    let target = rt.edit.paste_request.take().expect("paste request");
    rt.paste_result(target, crate::ClipboardContent::new(expected));
    rt.frame(0.0);
    assert_eq!(rt.state.edit.text, expected);
}

#[cfg(windows)]
#[test]
fn packet_line_breaks_normalize_crlf_and_bare_cr_once() {
    use winit::keyboard::{NativeKeyCode, PhysicalKey};
    let packet = PhysicalKey::Unidentified(NativeKeyCode::Unidentified);
    for text in ["a\r\nb", "a\rb", "a\nb"] {
        let ev = packet_text(packet, Some(text)).unwrap();
        assert_eq!(ev.key, Key::Text("a\nb".into()));
    }
}

#[cfg(windows)]
#[test]
fn packets_type_their_text_and_line_breaks_whatever_is_held() {
    use winit::keyboard::{KeyCode, NativeKeyCode, PhysicalKey};
    let packet = PhysicalKey::Unidentified(NativeKeyCode::Unidentified);
    let mut rt = Runtime::new(Field::default(), field, (200.0, 40.0), Env::new(true, 1.0));
    rt.frame(0.0);
    let (x, y) = rt.find("reply").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    for text in ["one", " ", "🐟", "\n", "two", "\r", "\t", "three"] {
        let ev = packet_text(packet, Some(text)).unwrap();
        // The dictation hotkey's modifiers never make a chord of it, or open the window menu.
        assert_eq!(ev.mods, Mods::default());
        rt.key(ev);
        rt.frame(0.0);
    }
    assert_eq!(rt.state.edit.text, "one 🐟\ntwo\n\tthree");
    for (key, text) in [
        (packet, None),
        (packet, Some("")),
        (packet, Some("\u{8}")),
        (PhysicalKey::Code(KeyCode::KeyA), Some("a")),
        (
            PhysicalKey::Unidentified(NativeKeyCode::Windows(0xe0)),
            Some("a"),
        ),
    ] {
        assert!(packet_text(key, text).is_none(), "{key:?} {text:?}");
    }
}
