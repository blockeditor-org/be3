use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{ChildMode, OpenRequest, Preferences, ShellRequest, ShowRequest, ThemeKind};

use super::*;

const WIDTHS: [(&str, Vec2); 3] = [
    ("wide", Vec2::new(1100.0, 600.0)),
    ("medium", Vec2::new(820.0, 600.0)),
    ("phone", Vec2::new(390.0, 600.0)),
];

/// The blocks shown, by where they end, and which child shows each.
fn shown(fixture: &Fixture) -> Vec<(Uuid, ChildId)> {
    let children = fixture.test.children();
    let shown = children
        .iter()
        .filter(|placed| placed.mode != ChildMode::Hidden);
    let mut shown: Vec<_> = shown.collect();
    shown.sort_by(|a, b| a.rect.right().total_cmp(&b.rect.right()));
    let blocks = shown.into_iter();
    let blocks = blocks.filter_map(|placed| Some((placed.content.block_id()?, placed.child)));
    blocks.collect()
}

fn goes_into(fixture: &mut Fixture, block: Uuid, block_type: Uuid, from: Option<ChildId>) {
    let show = ShowRequest::Block(OpenRequest {
        from,
        ..OpenRequest::of(block, block_type)
    });
    fixture.host.request(ShellRequest::Show(show));
    fixture.settle();
    fixture.test.settle();
}

fn sized(fixture: &mut Fixture, size: Vec2) {
    fixture.test.set_size(size);
    fixture.settle();
    fixture.test.settle();
}

#[test]
fn the_files_stand_beside_the_tabs_or_behind_a_button_or_beneath_my_files_by_the_width() {
    let [(_, wide), (_, medium), _] = WIDTHS;
    let (mut fixture, _) = profiled_sized(Some(wide), None);
    fixture.test.catalog(catalog());
    let places = places(&mut fixture);
    let (organization, account) = {
        let editor = fixture.test.editor();
        (editor.organization_id(), editor.account_id())
    };
    let mine = be_sdk_beui::be_block::my_files(organization, account);
    let mut info =
        be_sdk_beui::BlockInfo::new(mine, WorkspaceContent::CONTENT_TYPE, BlockParent::Root);
    info.set_name("My files");
    fixture.test.store().add_block(info);
    fixture.settle();
    fixture.test.settle();
    let [(files, home), (own, page)] = shown(&fixture)[..] else {
        panic!("My files show beside the files: {:?}", shown(&fixture));
    };
    assert_eq!(own, mine);
    for (name, size) in WIDTHS {
        sized(&mut fixture, size);
        fixture
            .test
            .snapshot(&format!("the_files_with_nothing_open_{name}"));
    }
    assert_eq!(
        shown(&fixture),
        [(files, home)],
        "one of the two on a phone"
    );
    sized(&mut fixture, medium);
    assert_eq!(shown(&fixture), [(mine, page)]);
    fixture.test.click("dock.editors.beside");
    fixture.settle();
    fixture.test.settle();
    assert_eq!(shown(&fixture), [(files, home), (mine, page)]);
    fixture.test.snapshot("the_files_laid_over_a_page");
    for (name, theme) in [
        ("in_a_light_theme", ThemeKind::Light),
        ("on_e_paper", ThemeKind::EPaper),
    ] {
        fixture.test.set_preferences(Preferences {
            theme,
            ..Preferences::default()
        });
        fixture.test.settle();
        fixture
            .test
            .snapshot(&format!("the_files_laid_over_a_page_{name}"));
    }
    fixture.test.set_preferences(Preferences::default());

    let folder = FolderContent::CONTENT_TYPE;
    goes_into(&mut fixture, places.work, folder, Some(home));
    let [(work, gone_into)] = shown(&fixture)[..] else {
        panic!("what opens from the files closes them");
    };
    assert_eq!(work, places.work);
    for (name, size) in WIDTHS {
        sized(&mut fixture, size);
        fixture.test.snapshot(&format!("a_folder_gone_into_{name}"));
    }
    assert_eq!(shown(&fixture), [(work, gone_into)]);
    fixture.test.back();
    fixture.settle();
    fixture.test.settle();
    assert_eq!(shown(&fixture), [(files, home)]);

    // Somebody opened it, so it is a page to go back from.
    goes_into(
        &mut fixture,
        mine,
        WorkspaceContent::CONTENT_TYPE,
        Some(home),
    );
    assert_eq!(shown(&fixture), [(mine, page)]);
    fixture.test.back();
    fixture.settle();
    fixture.test.settle();
    assert_eq!(shown(&fixture), [(files, home)]);

    // From a page over it, it is gone back to.
    goes_into(&mut fixture, places.work, folder, Some(home));
    let there = shown(&fixture);
    goes_into(
        &mut fixture,
        mine,
        WorkspaceContent::CONTENT_TYPE,
        Some(there[0].1),
    );
    assert_eq!(shown(&fixture), [(mine, page)]);
    fixture.test.back();
    fixture.settle();
    fixture.test.settle();
    assert_eq!(shown(&fixture), [(files, home)]);

    // From a document, that is what Back shows.
    goes_into(&mut fixture, places.minutes, SHOWN_TYPE, Some(home));
    let document = shown(&fixture);
    goes_into(
        &mut fixture,
        mine,
        WorkspaceContent::CONTENT_TYPE,
        Some(document[0].1),
    );
    assert_eq!(shown(&fixture), [(mine, page)]);
    fixture.test.back();
    fixture.settle();
    fixture.test.settle();
    assert_eq!(shown(&fixture), document);
    sized(&mut fixture, wide);
    assert_eq!(shown(&fixture), [(files, home), document[0]]);
}
