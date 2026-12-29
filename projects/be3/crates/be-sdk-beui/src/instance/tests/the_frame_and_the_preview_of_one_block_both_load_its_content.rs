use super::*;
use crate::EditorExt;
use be_block_content::ObjectId;
use be_sdk::testing::HostContent;
use be_type_presentation::PresentationContent;
use beui::reactive::*;
use beui::styled::*;

thread_local! {
    static SEEN: RefCell<Vec<Memo<Option<usize>>>> = const { RefCell::new(Vec::new()) };
}

struct CountingRoot;

fn count(editor: crate::Editor) -> beui::NodeId {
    let content = editor.content_signal::<PresentationContent>(editor.block_id());
    let slides = content.project(|deck| deck.root().slides.len());
    let seen = beui::reactive::create_memo(move || content.ready().ok().map(|()| slides.get()));
    SEEN.with(|held| held.borrow_mut().push(seen));
    Frame().build()
}

#[component]
impl crate::BeuiRoot for CountingRoot {
    #[component]
    fn View(editor: crate::Editor) -> beui::styled::Root {
        let node = { count(editor) };
        view! {
            <beui::styled::Root>{node}</beui::styled::Root>
        }
    }

    #[component]
    fn Preview(editor: crate::Editor) -> beui::NodeId {
        count(editor)
    }
}

fn screen(shown: View, screen: u32) -> (ScreenPlacement, ScreenRequest) {
    let placement = ScreenPlacement {
        screen: ScreenId(screen.into()),
        instance: EditorInstanceId(0),
        view: shown.id,
        surface: screen + 1,
        width: 400,
        height: 300,
        scale_factor: 1.0,
        raster: 1.0,
    };
    let request = ScreenRequest {
        screen: ScreenId(screen.into()),
        instance: EditorInstanceId(0),
        view: shown.id,
        placement: shown.placement,
        metrics: ViewportMetrics {
            logical: be_sdk_api::Vec2 { x: 400.0, y: 300.0 },
            visible: be_sdk_api::Pos2::ZERO,
            pixel_width: 400,
            pixel_height: 300,
            scale_factor: 1.0,
            raster: 1.0,
        },
        frame: shown.is_main().then(FrameSpec::default),
        windows: false,
        host_place: None,
        origin: None,
        docked: false,
        anchor_space: None,
        fit: false,
        shown: be_sdk_api::EditorShown::default(),
        insets: Default::default(),
        effects: Default::default(),
    };
    (placement, request)
}

#[test]
fn the_frame_and_the_preview_of_one_block_both_load_its_content() {
    let mut session = session::<CountingRoot>(Uuid::new_v4());
    let (frame, frame_request) = screen(View::MAIN, 0);
    let (preview, preview_request) = screen(View::PREVIEW, 1);
    session.place(&[frame, preview], &[frame_request, preview_request]);
    let mut deck = PresentationContent::default();
    let edit = deck.root().insert(ObjectId::new(), 0, Uuid::new_v4());
    deck.apply(&edit);
    session.host().set_block_content(HostContent::of(&deck));

    session.frame(&[ViewId::MAIN, ViewId::PREVIEW]);

    let seen: Vec<_> = SEEN.with(|held| {
        held.borrow()
            .iter()
            .map(|seen| seen.get_untracked())
            .collect()
    });
    assert_eq!(seen, [Some(1), Some(1)]);
}
