use beui_components_unstyled::LayerPolicy;
use beui_view::primitives::*;
use beui_view::reactive::KeyEvent;
use beui_view::reactive::NodeId;
use beui_view::reactive::OverlayAnchor;
use beui_view::reactive::*;
use beui_view::types::Dismiss;
use beui_view::types::Key;
use beui_view::types::KeyPhase;
use beui_view::types::LayerLevel;
use beui_view::types::Placement;
use beui_view::types::icons::Glyph;

use super::{DockState, Entry, State, TabId};

pub struct DockSwitchHandle {
    pub tabs: Memo<Vec<TabId>>,
    pub chosen: Memo<Option<TabId>>,
    pub test_key: Func<TabId, String>,
    pub title: Func<TabId, String>,
    pub icon: Func<TabId, Option<Glyph>>,
    /// Whether its window is hidden, which picking it shows.
    pub hidden: Func<TabId, bool>,
    pub pick: Callback<TabId>,
}

impl State {
    /// The tab of the document `tab` shows, which has the name and icon its editor's own tabs lack.
    pub(super) fn document_shown_by(&self, tab: TabId) -> TabId {
        let document = self
            .state
            .with(|state| state.documents_of(Entry::Tab(tab)).shown());
        self.document_tab(document).unwrap_or(tab)
    }

    fn pick_switch(&self, tab: TabId) {
        self.edit(|state| {
            state.choose_switch(tab);
            state.commit_switch();
        });
        self.give_keyboard(tab);
    }
}

#[component]
pub(super) fn DockSwitchView(dock: State) -> NodeId {
    let state = dock.state;
    let switch = create_memo(move || state.with(DockState::switch));
    let open = create_memo(move || switch.with(Option::is_some));
    let tabs = create_memo(move || {
        switch.with(|switch| {
            switch
                .as_ref()
                .map(|switch| switch.tabs.clone())
                .unwrap_or_default()
        })
    });
    let chosen =
        create_memo(move || switch.with(|switch| switch.as_ref().map(|switch| switch.chosen)));
    let body = move || match &dock.switch {
        Some(render) => render.call(DockSwitchHandle {
            tabs,
            chosen,
            test_key: Func::new(move |tab| dock.test_key(tab)),
            title: Func::new(move |tab| dock.title(dock.document_shown_by(tab))),
            icon: Func::new(move |tab| dock.icon(dock.document_shown_by(tab))),
            hidden: Func::new(move |tab| state.with(|state| state.is_tab_hidden(tab))),
            pick: Callback::new(move |tab| dock.pick_switch(tab)),
        }),
        None => view! {
            <Frame />
        },
    };
    let overlay = NodeRef::new();
    on_key(
        KeyAt::Window,
        KeyPhase::Capture,
        KeyReveal::Focus,
        move |event: KeyEvent| {
            if event.held() {
                return true;
            }
            let Some(press) = event.press() else {
                return false;
            };
            let Some(overlay) = overlay.try_get() else {
                return false;
            };
            if press.key != Key::Escape || !press.pressed || !open.get_untracked() {
                return false;
            }
            beui_components_unstyled::dismiss_layer(overlay, Dismiss::Escape);
            true
        },
    );
    // Over windows raised since it last showed.
    create_effect(move || {
        if open.get() {
            untrack(|| dock.raise_window(overlay));
        }
    });
    view! {
        <beui_components_unstyled::Overlay
            @node_ref=&overlay
            anchor={move || OverlayAnchor::Rect(dock.rect.get())}
            placement=Placement::CenterOn
            policy=LayerPolicy::Pass
            level=LayerLevel::Raised
            contains_focus=false
            open
            on_dismiss={move |_: Dismiss| dock.edit(DockState::cancel_switch)}
        >
            <Frame @test_id="dock.switch">{body()}</Frame>
        </beui_components_unstyled::Overlay>
    }
}
