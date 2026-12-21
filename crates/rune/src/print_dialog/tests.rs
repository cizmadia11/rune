use super::*;

#[test]
fn headless_window_never_opens_a_printer_or_renders() {
    assert!(
        WindowHandle::new("headless")
            .print_dialog(|_| panic!("unexpected printer"))
            .is_err()
    );
}
