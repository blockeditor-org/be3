use be_sdk_beui::{BlockParent, Failure, FileFilter, FileKind, ImportedBlock, PickedBlock};
use be_sdk_test::HostCall;

use super::*;

/// Nothing is asked before the system's own chooser, and the picker behind it stays as it was: a
/// file not chosen or not read leaves the list, and one read is the block picked.
#[test]
fn a_kind_made_of_a_file_asks_for_one_of_its_files_at_once() {
    let files = FileFilter::new("Images", &["png"], &["image/*"]);
    let mut types = catalog();
    types.templates[0].file = Some(files.clone());
    let (mut fixture, _) = editor();
    fixture.test.catalog(types);
    let parent = Uuid::new_v4();
    let mut fixture = picking(&fixture, filter(), BlockParent::Block(parent));
    fixture.settle();
    fixture.test.take_requests();
    let row = format!("picker.new.{TEMPLATE_EDITOR}/main");
    let press = |fixture: &mut Fixture<_>| {
        fixture.test.click(row.clone());
        fixture.settle();
        let asked = fixture.test.take_requests().into_iter();
        let mut asked = asked.filter_map(|call| match call {
            HostCall::ImportBlocks {
                reply,
                parent,
                kind,
            } => Some((reply, parent, kind)),
            _ => None,
        });
        let first = asked.next().expect("pressing it asks for a file");
        assert!(asked.next().is_none(), "one file is asked for");
        first
    };

    let (request, place, kind) = press(&mut fixture);
    let asked = FileKind {
        block_type: TEMPLATE_TYPE,
        files,
    };
    assert_eq!((place, kind), (BlockParent::Block(parent), Some(asked)));
    assert!(fixture.says("Importing\u{2026}"));
    assert!(fixture.says("Import a file\u{2026}"), "its own row waits");
    assert!(
        fixture.test.take_child_commits().is_empty(),
        "no editor is opened to make it"
    );

    fixture.test.answer(request, Ok(None));
    fixture.settle();
    assert!(fixture.test.shown(&row) && fixture.says("Note"));
    assert!(fixture.test.take_picked().is_empty());

    let (request, ..) = press(&mut fixture);
    let unread = "this is no image".to_owned();
    fixture
        .test
        .answer(request, Err(Failure::Failed(unread.clone())));
    fixture.settle();
    assert!(fixture.says(&unread));
    fixture.click_text("Dismiss");
    fixture.settle();
    assert!(fixture.test.shown(&row));

    let (request, ..) = press(&mut fixture);
    let made = Uuid::new_v4();
    fixture.test.answer(
        request,
        Ok(Some(ImportedBlock {
            block_id: made,
            block_type: TEMPLATE_TYPE,
            name: Some("holiday".to_owned()),
        })),
    );
    fixture.settle();
    assert_eq!(
        fixture.test.take_picked(),
        [Ok(Some(PickedBlock {
            block_id: made,
            block_type: TEMPLATE_TYPE,
            linked: false,
            name: Some("holiday".to_owned()),
            placed: None,
            at: None,
        }))]
    );
}
