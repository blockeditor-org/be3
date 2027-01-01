use super::*;
use be_sdk_beui::testing::{Host, open};
use beui::dock::styled::{DockBarGrip, DockBarSurface};
use beui::dock::{DockBar, DockBarPlacement as Placement, DockEdge as Edge};
use beui::dock::{DockPane, DockSplit, DockTab, Docking, SplitSize};

const LISTING_TYPE: Uuid = Uuid::from_u128(0x0b69);
const WIDTH: f32 = 200.0;

struct ListingRoot;

#[component]
impl BeuiRoot for ListingRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        let _ = editor;
        view! {
            <Root>
                <Docking>
                    <DockSplit id="main" size={SplitSize::Second(WIDTH)}>
                        <DockPane stage=true>
                            <DockTab id=1u64>
                                <Frame @test_id="stage" width=Length::FILL height=Length::FILL />
                            </DockTab>
                        </DockPane>
                        <DockSplit id="side" direction=beui::Direction::Vertical>
                            <DockPane id="notes">
                                <DockTab id=2u64 title="Notes">
                                    <Text @test_id="notes">"Notes"</Text>
                                </DockTab>
                            </DockPane>
                            <DockPane id="history">
                                <DockTab id=3u64 title="History" starts_shown=false>
                                    <Text @test_id="history">"History"</Text>
                                </DockTab>
                            </DockPane>
                        </DockSplit>
                    </DockSplit>
                    <DockBar
                        id=4u64
                        title="Notes"
                        placement={Placement::Over(Edge::Top, beui::dock::DockAlign::Center)}
                    >
                        <DockBarSurface label="Tools" @test_id="tools">||
                            <Frame @test_id="tools.grip">
                                <DockBarGrip />
                            </Frame>
                        </DockBarSurface>
                    </DockBar>
                    <DockBar
                        id=5u64
                        placement={Placement::Over(Edge::Bottom, beui::dock::DockAlign::Center)}
                    >
                        <DockBarSurface label="Unnamed" @test_id="unnamed">||
                            <Frame @test_id="unnamed.grip">
                                <DockBarGrip />
                            </Frame>
                        </DockBarSurface>
                    </DockBar>
                    <DockBar
                        id=6u64
                        title="Extras"
                        starts_shown=false
                        placement={Placement::Over(Edge::Bottom, beui::dock::DockAlign::End)}
                    >
                        <DockBarSurface label="Extras" @test_id="extras">||
                            <Frame @test_id="extras.grip">
                                <DockBarGrip />
                            </Frame>
                        </DockBarSurface>
                    </DockBar>
                </Docking>
            </Root>
        }
    }
}

fn listing(display: DisplaySettingsContent) -> (BeuiTest<ListingRoot>, Uuid) {
    let host = Host::default();
    host.set_editable(true);
    host.set_block_type(LISTING_TYPE);
    let mut test = BeuiTest::<ListingRoot>::new(open(&host, Uuid::new_v4())).with_top_bar();
    let held = settings_here(&mut test, display);
    test.settle();
    (test, held)
}

#[test]
fn what_the_frames_menu_turned_off_is_kept_and_every_instance_follows_it() {
    let (mut first, display) = listing(DisplaySettingsContent::default());
    let listed = first.menu_ids();
    let listed: Vec<&str> = listed
        .iter()
        .filter_map(|id| id.strip_prefix("dock.show."))
        .collect();
    assert_eq!(
        listed,
        ["2", "3", "4", "6"],
        "the panes and then the bars, without the stage and the bar with no name"
    );
    let label = |id: &str| first.menu_entry(id).label;
    assert_eq!(
        [label("dock.show.2"), label("dock.show.4")],
        ["Notes", "Notes bar"],
        "a pane and a bar of one name are told apart"
    );
    assert!(first.shown("notes") && !first.shown("history"));
    assert!(!first.shown("extras"), "a bar that starts turned off");
    for (grip, hides) in [("tools.grip", true), ("unnamed.grip", false)] {
        first.click(grip);
        first.settle();
        assert!(first.shown("grip.dock.bar.over.bottom") || first.shown("grip.dock.bar.pop-out"));
        assert_eq!(
            first.shown("grip.dock.bar.hide"),
            hides,
            "only one the menu shows again is hidden from its grip, {grip}"
        );
        first.key(be_sdk_api::Key::Escape, be_sdk_api::Modifiers::NONE);
        first.settle();
    }
    let narrow = first.rect_of("stage").width();

    // The person drags the side pane wider, then turns it off.
    let edge = beui::Pos2::new(narrow, first.rect().center().y);
    first.drag(edge, edge - beui::Vec2::new(120.0, 0.0));
    first.settle();
    let dragged = first.rect_of("stage");
    assert!(
        (narrow - dragged.width() - 120.0).abs() < 2.0,
        "{dragged:?}"
    );
    first.run_action("dock.show.2");
    first.run_action("dock.show.4");
    first.run_action("dock.show.6");
    first.settle();
    assert_eq!(first.rect_of("stage").width(), first.rect().width());
    assert!(!first.shown("tools") && first.shown("unnamed") && first.shown("extras"));
    let (key, off) = kept_dock(&first, display);

    let kept = first.content::<DisplaySettingsContent>(Some(display));
    let (mut second, held) = listing(kept);
    assert!(!second.shown("notes") && !second.shown("tools") && second.shown("extras"));
    assert_eq!(second.rect_of("stage").width(), second.rect().width());

    first.run_action("dock.show.2");
    first.run_action("dock.show.3");
    first.run_action("dock.show.4");
    first.settle();
    assert!(first.shown("notes") && first.shown("history") && first.shown("tools"));
    assert_eq!(
        first.rect_of("stage"),
        dragged,
        "it comes back as wide as it was dragged"
    );
    let (_, on) = kept_dock(&first, display);
    assert_ne!(on, off);
    second.edit::<DisplaySettingsContent>(
        Some(held),
        &DisplaySettings::set_dock_layout(&key, Some(on)),
    );
    second.settle();
    assert!(second.shown("notes") && second.shown("history") && second.shown("tools"));
    assert_eq!(second.rect_of("stage"), dragged);

    first.click("dock.tab.3.close");
    first.settle();
    assert!(
        !first.shown("history") && first.menu_entry("dock.show.3").checked == Some(false),
        "closing one that starts hidden turns it off"
    );
}

test_editor!(ListingRoot);
