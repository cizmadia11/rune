//! A checked checkbox fills with the accent, its mark legible on it.
use rune::{Color, Cx, El, Env, Runtime, color::hex};
use rune_kit::{Checkbox, Kit, PaletteSeed};

struct App {
    kit: Kit,
    on: bool,
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    rune::row().child(Checkbox::new(s.on).label("Include").build(&s.kit))
}

/// The box's fill and its mark's ink.
fn drawn(kit: Kit, on: bool) -> (Color, Color) {
    let mut rt = Runtime::new(App { kit, on }, view, (200.0, 60.0), Env::new(false, 1.0));
    rt.frame(0.0);
    let control = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("control")).expect("the box");
    let mark = rt
        .instances
        .iter()
        .find(|i| i.params[1] == rune::render::KIND_GLYPH && i.rect[0] < control.rect[0] + control.rect[2]);
    let ink = mark.map_or(Color::TRANSPARENT, |i| {
        let [r, g, b] = [0, 1, 2].map(|c| rune::theme::srgb_decode(i.fill[c]));
        Color { r, g, b, a: i.fill[3] }
    });
    (control.fill, ink)
}

#[test]
fn a_checked_box_fills_with_the_accent_under_a_legible_mark() {
    let luminance = |c: Color| c.luminance() + 0.05;
    for (bg, fg, accent) in
        [("#ffffff", "#171717", "#2457d6"), ("#17181c", "#e8e9ed", "#e3bc63"), ("#ffffff", "#171717", "#ffd84d")]
    {
        let accent = hex(accent).unwrap();
        let kit = Kit::from_palette(PaletteSeed { bg: hex(bg).unwrap(), fg: hex(fg).unwrap(), accent });
        let (fill, mark) = drawn(kit.clone(), true);
        assert_eq!(fill.hex(), accent.hex());
        let (a, b) = (luminance(fill), luminance(mark));
        assert!(a.max(b) / a.min(b) >= 3.0, "{} on {}", mark.hex(), fill.hex());
        assert_ne!(drawn(kit, false).0.hex(), accent.hex(), "an empty box stays empty");
    }
}
