use beui::Direction;
use beui::dock::Docking;
use beui::dock::{
    DockPane, DockSpecEntry, DockSpecNode, DockSplit, DockState, DockTab, DockingLayout, SplitSize,
    TabId,
};
use beui::dock_host::styled::DockHost;
use beui::reactive::*;
use beui::styled::*;

const ALPHA: TabId = TabId::new(1);
const BETA: TabId = TabId::new(2);
const GAMMA: TabId = TabId::new(3);

fn name(tab: TabId) -> &'static str {
    match tab {
        ALPHA => "Alpha",
        BETA => "Beta",
        GAMMA => "Gamma",
        _ => "?",
    }
}

fn describe(node: &DockSpecNode) -> String {
    match node {
        DockSpecNode::Pane(pane) => {
            let entries = pane.entries.iter().enumerate();
            let tabs: Vec<String> = entries
                .map(|(index, entry)| {
                    let mark = if index == pane.active { "*" } else { "" };
                    match entry {
                        DockSpecEntry::Tab(tab) => format!("{}{mark}", name(*tab)),
                        DockSpecEntry::Group { root, .. } => {
                            format!("{{{}}}{mark}", describe(root))
                        }
                    }
                })
                .collect();
            format!("[{}]", tabs.join(" "))
        }
        DockSpecNode::Split {
            direction,
            size,
            first,
            second,
            ..
        } => {
            let between = match direction {
                Direction::Horizontal => "|",
                Direction::Vertical => "/",
            };
            let size = match size {
                SplitSize::Fraction(fraction) => format!("{fraction:.1}"),
                SplitSize::First(points) => format!("{points:.0}pt<"),
                SplitSize::Second(points) => format!(">{points:.0}pt"),
            };
            format!("({} {between}{size} {})", describe(first), describe(second))
        }
    }
}

fn report(state: &DockState) -> String {
    let spec = state.spec();
    let windows = spec.windows.iter().filter_map(|window| {
        let at = window.opens.rect().min;
        let held = describe(window.root.as_ref()?);
        Some(format!("window at {:.0},{:.0} {held}", at.x, at.y))
    });
    let main = spec.main.as_ref().map(describe);
    main.into_iter()
        .chain(windows)
        .collect::<Vec<_>>()
        .join(" + ")
}

#[component]
fn Panel(tab: TabId) -> NodeId {
    let id = format!("docking.{}", name(tab).to_lowercase());
    view! {
        <Frame @test_id={id} fill=ColorRole::Surface padding=Padding::all(Space::Md)>
            <Text>{name(tab)}</Text>
        </Frame>
    }
}

#[component]
pub fn DockingFixture() -> NodeId {
    let layout = DockingLayout::<TabId>::new();
    let open = create_signal(vec![ALPHA, BETA]);
    let state = layout.state();
    let described = create_memo(move || state.with(report));
    let close = move |tab: TabId| open.update(|open| open.retain(|held| *held != tab));
    view! {
        <List spacing=Space::Md>
            <Text>{described}</Text>
            <Frame width=Size::Custom(900.0) height=Size::Custom(520.0)>
                <DockHost>
                    <Docking layout>
                        <DockSplit
                            id="root"
                            direction=Direction::Horizontal
                            size={SplitSize::Fraction(0.5)}
                        >
                            <DockPane id="left">
                                <ForEach value={open}>|tab: TabId|
                                    <DockTab
                                        id=tab
                                        title={name(tab)}
                                        may_rename=true
                                        on_close={move || close(tab)}
                                    >
                                        <Panel tab />
                                    </DockTab>
                                </ForEach>
                            </DockPane>
                            <DockPane id="right">
                                <DockTab id=GAMMA title="Gamma">
                                    <Panel tab=GAMMA />
                                </DockTab>
                            </DockPane>
                        </DockSplit>
                    </Docking>
                </DockHost>
            </Frame>
            <Spacer />
        </List>
    }
}
