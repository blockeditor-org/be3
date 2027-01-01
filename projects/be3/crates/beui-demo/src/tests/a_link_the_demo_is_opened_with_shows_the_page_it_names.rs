use super::*;
use beui::reactive::{Opened, OpenedWith};

#[test]
fn a_link_the_demo_is_opened_with_shows_the_page_it_names() {
    let link = |page: &str| Opened {
        window: None,
        with: vec![OpenedWith::Link(format!("https://example.com/demo#{page}"))],
    };
    // What opens it as it starts waits for its document.
    be_lib_window_system::opened::tell(link("text-nodes"));
    let mut test = demo(WIDE);
    test.settle();
    assert!(Pages::tab_of(Page::TextNodes).is_some());

    assert!(Pages::tab_of(Page::Menus).is_none());
    be_lib_window_system::opened::tell(link("menus"));
    be_lib_window_system::opened::tell(link("no-such-page"));
    test.settle();
    assert!(Pages::tab_of(Page::Menus).is_some());
}
