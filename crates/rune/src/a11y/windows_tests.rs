use std::cell::RefCell;

use super::answer;

/// Stands in for AccessKit's answer: converting it re-enters the window as
/// `UiaReturnRawElementProvider` can, and reports whether the nested message found the state free.
struct Reenters<'a>(&'a RefCell<u32>);

struct Nested(Option<u32>);

impl From<Reenters<'_>> for Nested {
    fn from(r: Reenters<'_>) -> Self {
        Nested(r.0.try_borrow_mut().ok().map(|mut v| {
            *v += 1;
            *v
        }))
    }
}

#[test]
fn the_answer_converts_after_the_borrow_ends() {
    let state = RefCell::new(0);
    let nested: Option<Nested> = answer(&state, |v| {
        *v = 1;
        Some(Reenters(&state))
    });
    assert_eq!(nested.map(|n| n.0), Some(Some(2)), "a nested WM_GETOBJECT during the conversion finds the state free");
    assert!(state.try_borrow_mut().is_ok(), "nothing stays borrowed");
}

#[test]
fn a_message_nested_in_the_build_falls_through_without_panicking() {
    let state = RefCell::new(0);
    let outer: Option<Option<u32>> = answer(&state, |_| Some(answer::<u32, u32, u32>(&state, |v| Some(*v))));
    assert_eq!(outer, Some(None), "the nested message finds the state borrowed and gets no answer");
}
