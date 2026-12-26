use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::{BackEdge, BackGesture, Input, TouchId, TouchPhase, pos2};
use be_sdk_beui::{BlockInfo, BlockParent};
use be_type_workspace::FolderContent;

use super::*;

/// Going back up from a folder, another is tapped before the page is gone, with the finger lifted
/// before and after that: the files are zoomed into it, not back up from it.
#[test]
fn a_folder_tapped_as_the_one_above_slides_in_is_zoomed_into() {
    let files = MY_FILES;
    let (projects, travel) = (Uuid::from_u128(2), Uuid::from_u128(3));
    let folder = |id, name: &str| {
        let mut info = BlockInfo::new(id, FolderContent::CONTENT_TYPE, BlockParent::Block(files));
        info.set_intrinsic_name(name.to_owned());
        info
    };
    for held in [2, 20] {
        let mut fixture = phone();
        containers_hold_blocks(&mut fixture);
        my_files(
            &mut fixture,
            vec![folder(projects, "Projects"), folder(travel, "Travel")],
        );
        fixture.settle();
        fixture.test.click(format!("file-tree.{files}.row"));
        fixture.settle();
        fixture.test.click(format!("file-tree.{projects}.row"));
        fixture.settle();
        let row = format!("file-tree.{travel}.row");
        assert!(!fixture.test.shown(&row));

        fixture.test.step(vec![
            Input::Back(BackGesture::Started {
                edge: BackEdge::Left,
            }),
            Input::Back(BackGesture::Progressed(1.0)),
        ]);
        fixture.test.step(vec![Input::Back(BackGesture::Invoked)]);
        let at = pos2(60.0, fixture.row(travel).center().y);
        let touch = |phase, across: f32| {
            vec![Input::Touch {
                id: TouchId {
                    device: 0,
                    finger: 1,
                },
                phase,
                pos: pos2(at.x + across, at.y),
                force: None,
            }]
        };
        fixture.test.step(touch(TouchPhase::Start, 0.0));
        fixture.test.step(touch(TouchPhase::Move, 2.0));
        for _ in 0..held {
            fixture.test.step(Vec::new());
        }
        fixture.test.step(touch(TouchPhase::End, 2.0));
        fixture.settle();
        fixture.test.settle();
        assert!(
            !fixture.test.shown(&row),
            "zoomed out of the files, held {held}"
        );
        assert!(
            fixture.says("Travel"),
            "zoomed into the folder tapped, held {held}"
        );
        fixture.test.click("file-tree.back");
        fixture.settle();
        assert!(fixture.test.shown(&row), "one level up from it again");
    }
}
