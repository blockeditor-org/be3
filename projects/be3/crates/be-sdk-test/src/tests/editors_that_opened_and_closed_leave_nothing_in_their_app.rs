use std::sync::atomic::{AtomicIsize, Ordering};

use be_sdk_api::{
    EditorInstanceId, HelloAccepted, OpenBlock, Opening, OpeningKind, ScreenId, ScreenRequest,
    SurfaceFormat, SurfaceSpec, View, ViewportMetrics,
};
use be_sdk_beui::headless::HeadlessApp;

use super::*;

/// What the process holds, for the test alone: each runs in a process of its own.
static HELD: AtomicIsize = AtomicIsize::new(0);

struct Counting;

// unsafe(memory)
unsafe impl std::alloc::GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        HELD.fetch_add(layout.size() as isize, Ordering::Relaxed);
        unsafe { std::alloc::System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: std::alloc::Layout) {
        HELD.fetch_sub(layout.size() as isize, Ordering::Relaxed);
        unsafe { std::alloc::System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

struct Lines;

#[component]
impl BeuiRoot for Lines {
    #[component]
    fn View(_editor: Editor) -> Root {
        view! {
            <Root>
                <Frame />
            </Root>
        }
    }

    #[component]
    fn Preview(_editor: Editor) -> beui::NodeId {
        view! {
            <beui::styled::List spacing=beui::styled::Space::None>
                <Text>"Line 0 of what it shows"</Text>
                <Text>"Line 1 of what it shows"</Text>
                <Text>"Line 2 of what it shows"</Text>
                <Text>"Line 3 of what it shows"</Text>
                <Text>"Line 4 of what it shows"</Text>
                <Text>"Line 5 of what it shows"</Text>
                <Text>"Line 6 of what it shows"</Text>
                <Text>"Line 7 of what it shows"</Text>
            </beui::styled::List>
        }
    }
}

fn opened_and_closed(app: &mut HeadlessApp, instance: EditorInstanceId) {
    app.adopt::<Lines>(instance, Host::default(), None);
    let id = Uuid::from_u128(instance.0.into());
    app.open(Opening {
        instance,
        editor: id,
        account_id: id,
        organization_id: id,
        client_id: id,
        settings: Vec::new(),
        offers_share: true,
        kind: OpeningKind::Block(OpenBlock {
            block_id: id,
            block_type: id,
            view_block: None,
            page_origin: String::new(),
            host_palette: false,
        }),
        context: Default::default(),
    })
    .unwrap();
    app.screens(vec![ScreenRequest {
        screen: ScreenId(instance.0),
        instance,
        view: View::PREVIEW.id,
        placement: View::PREVIEW.placement,
        metrics: ViewportMetrics {
            logical: be_sdk_api::Vec2 { x: 320.0, y: 240.0 },
            visible: be_sdk_api::Pos2::ZERO,
            pixel_width: 320,
            pixel_height: 240,
            scale_factor: 1.0,
            raster: 1.0,
        },
        frame: None,
        windows: false,
        host_place: None,
        origin: None,
        docked: false,
        anchor_space: None,
        fit: false,
        shown: Default::default(),
        insets: Default::default(),
        effects: Default::default(),
    }])
    .unwrap();
    for _ in 0..3 {
        app.draw();
        app.outbound();
        app.take_frames();
    }
    app.close(instance).unwrap();
    app.screens(Vec::new()).unwrap();
    app.draw();
    app.outbound();
    app.take_frames();
}

/// An app's memory never shrinks, so what a closed editor leaves is lost to every other: one that
/// draws a picture of each block of a long page would run out.
#[test]
fn editors_that_opened_and_closed_leave_nothing_in_their_app() {
    let mut app = HeadlessApp::new("lines", "Lines", "1");
    app.accept(HelloAccepted {
        host_name: "test".to_owned(),
        surface: Some(SurfaceSpec {
            format: SurfaceFormat::Rgba8Unorm,
            render: true,
        }),
        surroundings: be_sdk_api::Surroundings::default(),
    })
    .unwrap();
    let mut held = Vec::new();
    for turn in 0..60 {
        opened_and_closed(&mut app, EditorInstanceId(turn + 1));
        held.push(HELD.load(Ordering::Relaxed));
    }
    let grown = held[59] - held[29];
    assert!(
        grown < 30 * 1024,
        "{grown} bytes more for 30 editors: {held:?}"
    );
}
