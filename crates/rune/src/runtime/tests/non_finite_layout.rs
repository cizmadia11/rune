use super::*;
use crate::el::{row, text};

/// An app's size arithmetic can divide by zero: a `NaN` gap or margin, an infinite width or
/// padding. Taffy turns those into `NaN` positions and sizes; every element still lands at a
/// finite rect, so it hit-tests, paints and reports finite bounds to assistive technology.
#[test]
fn non_finite_lengths_lay_out_at_finite_rects_and_bounds() {
    fn view(_: &(), _: &mut Cx<()>) -> El {
        col().key("root").size(200.0, 200.0).gap(f32::NAN).children([
            row().key("wide").w(f32::INFINITY).h(10.0).focusable(true).label("wide"),
            row().key("margin").mt(f32::NAN).ml(f32::NAN).h(10.0).focusable(true).label("margin"),
            col().key("padded").padding(f32::INFINITY).focusable(true).label("padded").child(text("inside").key("inside")),
            row().key("after").h(10.0).focusable(true).label("after"),
        ])
    }
    let mut rt = Runtime::new((), view, (200.0, 200.0), Env::new(true, 1.0));
    rt.frame(0.0);
    let elements = rt.elements();
    for key in ["root", "wide", "margin", "padded", "inside", "after"] {
        let e = elements.iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("{key} is drawn"));
        assert!(e.rect.iter().all(|v| v.is_finite()), "{key} at {:?}", e.rect);
    }
    let after = elements.iter().find(|e| e.key.as_deref() == Some("after")).unwrap();
    assert_eq!(after.rect[2..], [200.0, 10.0], "a finite sibling keeps its size");
    let tree = rt.accessibility_tree();
    for (id, node) in &tree.nodes {
        if let Some(b) = node.bounds() {
            assert!([b.x0, b.y0, b.x1, b.y1].iter().all(|v| v.is_finite()), "{id:?} bounds {b:?}");
        }
    }
}
