use be_sdk_beui::beui::accesskit::Role;
use be_sdk_beui::{BlockInfo, Preferences, ThemeKind};

use super::*;

/// It stands there for as long as the document is open, in words and with nothing to dismiss it,
/// and only over a document of such a kind.
#[test]
fn a_document_an_update_loses_says_so_above_it() {
    const SAYS: &str = "This note will be lost when the app updates.";
    let phone = Vec2::new(390.0, 800.0);
    for (named, size, theme) in [
        ("", WIDE, ThemeKind::Dark),
        ("_in_a_light_theme", WIDE, ThemeKind::Light),
        ("_on_e_paper", WIDE, ThemeKind::EPaper),
        ("_on_a_phone", phone, ThemeKind::Dark),
    ] {
        let (mut fixture, kept) = editor_sized(Some(size));
        fixture.test.catalog(early_catalog());
        fixture.test.set_preferences(Preferences {
            theme,
            ..Preferences::default()
        });
        let store = fixture.test.store();
        let mut info = BlockInfo::new(kept, SHOWN_TYPE, BlockParent::Root);
        info.set_name("Minutes");
        store.add_block(info);
        show(&mut fixture, kept, None);
        assert!(!fixture.says("will be lost"), "a text is kept");

        let block = Uuid::new_v4();
        let mut info = BlockInfo::new(block, TEMPLATE_TYPE, BlockParent::Root);
        info.set_name("Plan");
        fixture.test.store().add_block(info);
        let shown = be_sdk_beui::ShowRequest::Block(be_sdk_beui::ShowBlock {
            open: be_sdk_beui::OpenRequest::of(block, TEMPLATE_TYPE),
            from: None,
        });
        fixture.host.request(be_sdk_beui::ShellRequest::Show(shown));
        fixture.settle();
        fixture.test.settle();
        assert!(fixture.says(SAYS));
        let document = fixture.test.document();
        let tree = document.accessibility_view().expect("it is read out");
        assert!(tree.nodes().all(|node| node.role() != Role::Alert));
        drop(tree);
        drop(document);
        fixture
            .test
            .snapshot(&format!("a_document_an_update_loses{named}"));
    }
}
