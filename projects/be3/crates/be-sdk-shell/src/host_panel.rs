use be_sdk_beui::beui::dock::TabId;
use be_sdk_beui::beui::icons::Glyph;
use be_sdk_beui::beui::icons::{ICON_GAUGE, ICON_LAYERS, ICON_MENU, ICON_PUZZLE};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::{NodeId, Vec2, vec2};
use be_sdk_beui::{ChildMode, Editor, HostPanel, Subregion, SubregionContent};

const PANEL_TABS: u64 = 1 << 40;

pub(crate) fn panel_tab(panel: HostPanel) -> TabId {
    let index = HostPanel::ALL
        .iter()
        .position(|listed| *listed == panel)
        .unwrap_or_default();
    TabId::new(PANEL_TABS + index as u64)
}

pub(crate) fn tab_panel(tab: TabId) -> Option<HostPanel> {
    let index = tab.value().checked_sub(PANEL_TABS)?;
    HostPanel::ALL.get(usize::try_from(index).ok()?).copied()
}

pub(crate) fn panel_icon(panel: HostPanel) -> Glyph {
    match panel {
        HostPanel::BlockStack => ICON_LAYERS,
        HostPanel::Performance => ICON_GAUGE,
        HostPanel::Apps => ICON_PUZZLE,
        HostPanel::Menu => ICON_MENU,
    }
}

pub(crate) fn panel_size(panel: HostPanel) -> Vec2 {
    match panel {
        HostPanel::BlockStack => vec2(760.0, 600.0),
        HostPanel::Performance => vec2(520.0, 420.0),
        HostPanel::Apps => vec2(560.0, 440.0),
        HostPanel::Menu => vec2(280.0, 360.0),
    }
}

#[component]
pub(crate) fn HostPanelView(editor: Editor, panel: HostPanel) -> NodeId {
    view! {
        <Subregion
            editor={editor}
            placed={Some(SubregionContent::Host(panel))}
            mode=ChildMode::Live
            @test_id={"workspace.host-panel"}
        />
    }
}
