use super::*;
use be_sdk_api::DockMessage;
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use beui::dock::{DockPane, DockTab, Docking, DockingLayout};

const LATE_TYPE: Uuid = Uuid::from_u128(0x0b46);

thread_local! {
    /// Whether the editor shows its dock yet, which the test sets: what it waits on outlives a
    /// build of its frame, as a block's loaded content does.
    static SHOWS: std::cell::Cell<Option<Signal<bool>>> = const { std::cell::Cell::new(None) };
}

struct LateRoot;

test_editor!(LateRoot);

#[component]
impl BeuiRoot for LateRoot {
    #[component]
    fn View(_editor: Editor) -> Root {
        let shows = SHOWS
            .with(|cell| cell.get())
            .expect("the test says whether the editor shows its dock");
        view! {
            <Root>
                <Layers>
                    <Show value={move || shows.get()}>
                        <Late />
                    </Show>
                </Layers>
            </Root>
        }
    }
}

#[component]
fn Late() -> NodeId {
    let layout = DockingLayout::<u64>::new();
    view! {
        <Docking layout>
            <DockPane id="stage" bare=true>
                <DockTab id=1u64 title="Stage">
                    <Frame />
                </DockTab>
            </DockPane>
        </Docking>
    }
}

fn declares(messages: &[DockMessage]) -> bool {
    messages.iter().any(
        |message| matches!(message, DockMessage::Declare(declare) if declare.declaration.is_some()),
    )
}

#[test]
fn an_editor_whose_dock_comes_after_it_was_docked_joins_with_it() {
    // An editor laid out undocked with no dock yet (its block still loading, say), then docked
    // by its host, and only then showing its dock: the dock it shows is the joined one, built
    // docked, which declares itself to the host, not one in the frame it first laid out.
    let _root = beui::reactive::RootScope::new();
    let shows = create_signal(false);
    SHOWS.with(|cell| cell.set(Some(shows)));
    let host = Host::default();
    host.set_editable(true);
    host.set_block_type(LATE_TYPE);
    let mut test = BeuiTest::<LateRoot>::new(open(&host, Uuid::new_v4()));
    test.run();
    test = test.docked();
    test.take_dock_messages();
    shows.set(true);
    test.run();
    let messages = test.take_dock_messages();
    assert!(
        declares(&messages),
        "the dock shown once docked declares itself: {messages:?}"
    );
}
