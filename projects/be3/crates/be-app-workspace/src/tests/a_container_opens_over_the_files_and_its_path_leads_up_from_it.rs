use be_sdk_beui::be_block::FILES_EDITOR;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{ChildMode, OpenRequest, PagePlace};

use super::*;

/// The blocks of the files' pages that show, and the view each is shown through.
fn pages(fixture: &Fixture) -> Vec<(Uuid, Option<Uuid>)> {
    let children = fixture.test.children();
    let shown = children
        .iter()
        .filter(|placed| placed.mode != ChildMode::Hidden);
    let pages = shown.filter_map(|placed| match placed.content {
        ChildContent::Block {
            block_id,
            view_block,
            editor: Some(FILES_EDITOR),
            ..
        } => Some((block_id, view_block)),
        _ => None,
    });
    pages.collect()
}

fn open(fixture: &mut Fixture, folder: Uuid, page: Option<PagePlace>) {
    let editor = page.map(|_| FILES_EDITOR);
    fixture.host.request(be_sdk_beui::ShellRequest::Show(
        be_sdk_beui::ShowRequest::Block(be_sdk_beui::ShowBlock {
            open: OpenRequest {
                editor,
                page,
                ..OpenRequest::of(folder, FolderContent::CONTENT_TYPE)
            },
            from: None,
        }),
    ));
    fixture.settle();
    fixture.test.settle();
}

/// A container has no editor (projects/be3/guides/blocks/workspaces.md): opened from Ctrl+K or a
/// card it is a page over the files, and the document shown stays the one the person is in.
#[test]
fn a_container_opens_over_the_files_and_its_path_leads_up_from_it() {
    let (mut fixture, _) = profiled_sized(Some(Vec2::new(1100.0, 720.0)), None);
    fixture.test.catalog(catalog());
    let places = places(&mut fixture);
    show(&mut fixture, places.minutes, None);
    let [(files, Some(view))] = pages(&fixture)[..] else {
        panic!("the files show");
    };
    assert_eq!(view, files, "the files are shown as their view");

    for _ in 0..2 {
        open(&mut fixture, places.work, None);
        assert_eq!(pages(&fixture), [(places.work, Some(files))]);
    }
    assert_eq!(fixture.focused(), Some(places.minutes));
    assert_eq!(recent(&mut fixture), [vec![places.minutes]]);
    fixture.test.click("dock.files.back");
    fixture.settle();
    fixture.test.settle();
    assert_eq!(pages(&fixture), [(files, Some(files))]);

    // In a tab of its own, whose row has room for its path.
    open(&mut fixture, places.q4, Some(PagePlace::Tab));
    let [_, (shown, own)] = pages(&fixture)[..] else {
        panic!("it shows beside the files");
    };
    assert_eq!(shown, places.q4);
    assert_ne!(own, Some(files), "with a view of its own");
    fixture
        .test
        .snapshot("a_container_in_a_tab_of_its_own_tells_its_path");
    fixture.test.click("dock.editors.place.1");
    fixture.settle();
    fixture.test.settle();
    let over = pages(&fixture);
    assert_eq!(
        over,
        [(files, Some(files)), (places.work, own)],
        "a place of its path opens over it"
    );
}
