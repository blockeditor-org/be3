use super::*;
use thumbnails::{Thumb, Turn};

/// Nothing a hidden page places is painted, so a render for it would hold its turn until that ran out.
#[test]
fn a_preview_takes_no_turn_while_nothing_shows_its_page() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let child = queued(1);
        let page = running("files", &[7]);
        let placing = EditorInstanceId(7);
        *child.editor.placer.borrow_mut() = Some((page.clone(), placing));
        let shows = |hidden| {
            let shown = EditorShown {
                hidden,
                ..EditorShown::default()
            };
            page.set_placed(placing, shown);
        };
        let next = || thumbnails::next_turn(&child, be_lib_geometry::vec2(100.0, 100.0), true);
        let picture = || Some(picture((384.0, 384.0)));

        shows(true);
        assert_eq!(next(), Turn::Hide);
        for thumb in [
            Thumb::Unseen { stale: picture() },
            Thumb::Kept(picture().unwrap()),
            Thumb::Asking { stale: None },
        ] {
            *child.editor.thumbnail.borrow_mut() = thumb;
            assert_eq!(next(), Turn::Stay, "nor is its block drawn live there");
        }

        let of = Rc::new(thumbnails::Contents {
            empty: true,
            ..thumbnails::Contents::default()
        });
        *child.editor.thumbnail.borrow_mut() = Thumb::Kept(thumbnails::Picture {
            of,
            ..picture().unwrap()
        });
        assert_eq!(next(), Turn::Stay);
        thumbnails::previewed_at(be_wasm_stack_api::PreviewedHeads {
            heads: vec![be_wasm_stack_api::PreviewedHead {
                block: Uuid::from_bytes([1; 16]),
                head: vec![2],
            }],
            ..Default::default()
        });
        assert_eq!(next(), Turn::Hide, "it has something to picture, maybe");

        shows(false);
        assert_eq!(next(), Turn::Open);
        *child.editor.thumbnail.borrow_mut() = Thumb::Unseen { stale: picture() };
        assert_eq!(next(), Turn::Ask);

        shows(true);
        super::shows(&child, &page, EditorInstanceId(8));
        assert_eq!(
            next(),
            Turn::Hide,
            "its editor was opening as it was hidden"
        );
    });
}
