use doggeboot_core::menu::{Countdown, Menu};

#[test]
fn moves_and_wraps() {
    let mut m = Menu::new(3, 0);
    m.down();
    assert_eq!(m.selected(), 1);
    m.down();
    m.down();
    assert_eq!(m.selected(), 0);
    m.up();
    assert_eq!(m.selected(), 2);
}

#[test]
fn clamps_initial_selection() {
    assert_eq!(Menu::new(2, 5).selected(), 1);
}

#[test]
fn empty_menu_does_not_panic() {
    let mut m = Menu::new(0, 0);
    m.up();
    m.down();
    assert_eq!(m.selected(), 0);
}

#[test]
fn countdown_ticks_to_zero_and_stops_on_cancel() {
    let mut c = Countdown::new(2);
    assert_eq!(c.remaining(), Some(2));
    assert!(!c.tick());
    assert!(c.tick());
    assert!(c.tick());

    let mut c = Countdown::new(5);
    c.cancel();
    assert_eq!(c.remaining(), None);
    assert!(!c.tick());
}

#[test]
fn zero_timeout_means_wait_forever() {
    let mut c = Countdown::new(0);
    assert_eq!(c.remaining(), None);
    assert!(!c.tick());
}
