use super::*;
use crate::PaletteSeed;
use rune::{Env, Runtime, color::hex};

#[test]
fn checked_hover_keeps_the_accent_under_a_legible_mark() {
    for (bg, fg, accent) in [("#ffffff", "#171717", "#2457d6"), ("#17181c", "#e8e9ed", "#e3bc63")] {
        let kit =
            Kit::from_palette(PaletteSeed { bg: hex(bg).unwrap(), fg: hex(fg).unwrap(), accent: hex(accent).unwrap() });
        let [base, _, hover, mark] = on_paint(&kit);
        assert!(hover.a > 0.0 && hover.a < 1.0);
        let env = Env::new(kit.dark, 1.0);
        let mut rt = Runtime::new(kit, |k, _| Checkbox::new(true).state(State::Hover).build(k), (40.0, 40.0), env);
        rt.set_srgb_blend(rune::theme::blends_srgb());
        rt.frame(0.0);
        let fill = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("control")).unwrap().fill;
        assert_eq!(fill, crate::over(hover, base));
        assert!(contrast(fill, mark) >= 3.0);
    }
}
