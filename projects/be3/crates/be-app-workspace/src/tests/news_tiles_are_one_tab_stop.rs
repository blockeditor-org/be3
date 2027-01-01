use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_beui::{BlockParent, ChildContent};

use super::*;

#[test]
fn news_tiles_are_one_tab_stop() {
    let (mut fixture, _) = editor();
    fixture.test.catalog(catalog());
    let work = BlockParent::Block(places(&mut fixture).work);
    let beside = fixture;
    let press = |keys: &[Key]| {
        let mut fixture = picking(&beside, making_in(work), BlockParent::Unfiled);
        for key in keys {
            fixture.test.key(*key, Modifiers::NONE);
            fixture.settle();
        }
        fixture
    };
    // A folder, a file to import, then the first document.
    let made = press(&[Key::Tab, Key::ArrowRight, Key::ArrowRight, Key::Enter]);
    let children = made.test.children();
    let made = |placed: &be_sdk_beui::ChildPlacement| matches!(&placed.content, ChildContent::Creation { template, .. } if template == "main");
    assert!(children.iter().any(made), "the arrows walk the tiles");
    let mut past = press(&[Key::Tab, Key::Tab, Key::Enter]);
    past.test.settle();
    assert!(past.test.shown("picker.search"), "Tab goes past them all");
}
