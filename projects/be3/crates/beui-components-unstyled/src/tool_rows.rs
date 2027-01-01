use std::hash::Hash;
use std::time::Duration;

use accesskit::{Node, Role};
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{KeyPress, Rect, Vec2, pos2};

use crate::anchored::PopupHandle;
use crate::context_menu::ContextMenu;
use crate::floating::{Edge, Floating};
use crate::menu_popup::MenuPopup;
use crate::roving::{
    CompositeEntry, CompositeEntryHandle, ItemMenu, ItemsWhile, Navigation, Roving, RovingLayout,
    RovingOptions,
};

struct ToolRowsRoot<K: 'static>(Roving<K>);

impl<K> Clone for ToolRowsRoot<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for ToolRowsRoot<K> {}

/// Rows that are read rather than pressed (a conversation's messages, a log's entries), each a
/// [`ToolRow`] somewhere in `children` with what can be done with it.
///
/// One Tab stop: the row last gone to, else the `first` one. Up and Down go through the rows
/// `keys` names, with Home, End and the pages, and Tab from a row goes on to what it holds and its
/// tools.
#[component]
pub fn ToolRows<K>(
    keys: Prop<Vec<K>>,
    /// The row Tab goes to before the person went to any, else the first of them.
    #[prop(default = None)]
    first: Prop<Option<K>>,
    label: Prop<String>,
    #[prop(children)] children: Build<NodeId>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    provide_context(ToolRowsRoot(Roving::new(
        keys.memo(),
        first.memo(),
        RovingOptions::default(),
    )));
    let label = label.memo();
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::List);
        node.set_label(label.get());
        node
    }));
    children.call()
}

/// What a [`ToolRow`]'s face shows of it.
#[derive(Clone, Copy)]
pub struct ToolRowHandle {
    /// Whether its tools hang over it.
    pub shown: Memo<bool>,
    pub focused: ReadSignal<bool>,
}

/// A row of [`ToolRows`], whose `tools` hang over its top end corner, `overhang` past it, while the
/// mouse is over it or the keyboard in it. Nothing in the row moves for them: they are in a layer,
/// at the top of what is in sight of the row. A finger held on the row opens its `menu` instead, as
/// does a secondary press, Shift+F10 or the Menu key.
///
/// A press leaves the focus where it was, so what is being typed beside the rows goes on.
#[component]
pub fn ToolRow<K>(
    item_key: K,
    label: Prop<String>,
    /// Whether there is anything to do with it: it has no tools and no menu otherwise.
    #[prop(default = true)]
    acts: Prop<bool>,
    overhang: f32,
    /// How far in from the row's end its tools end.
    inset: f32,
    menu: ItemMenu,
    popup: RenderFn<PopupHandle, NodeId>,
    tools: BuildFn<NodeId>,
    #[prop(children)] face: Render<ToolRowHandle, NodeId>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let ToolRowsRoot(roving) =
        use_context::<ToolRowsRoot<K>>().expect("a `ToolRow` is in `ToolRows` of its keys");
    let acts = acts.memo();
    let (row, bar) = (NodeRef::new(), NodeRef::new());
    let (over_row, over_bar) = (create_signal(false), create_signal(false));
    let (in_row, in_bar) = (holds_focus(row), holds_focus(bar));
    let keyed = focus_ring(create_memo(move || in_row.get() || in_bar.get()));
    let window = use_viewport_size();
    // A browser says that the mouse left the row before it says that it is over the tools, and a
    // tool may put others in its place, which take the focus once it is gone.
    let at_hand = create_signal(false);
    let left = create_timer(move || {
        at_hand.set(false);
        None
    });
    create_effect(
        move || match over_row.get() || over_bar.get() || keyed.get() {
            true => {
                left.stop();
                at_hand.set(true);
            }
            false => left.start(Duration::ZERO),
        },
    );
    let built = create_signal(false);
    let shown = create_memo(move || acts.get() && !built.get() && at_hand.get());
    let key = item_key.clone();
    let on_key =
        move |press: KeyPress| roving.navigate(&key, &press, Navigation::new(RovingLayout::Column));
    view! {
        <ContextMenu
            items={view! {
                <ItemsWhile built menu />
            }}
            built
            disabled={move || !acts.get()}
        >||
            <List spacing=0.0>
                <Interactive
                    @node_ref=&row
                    press_focus=false
                    touch_target=false
                    on_hover_change={over_row}
                >
                    <CompositeEntry
                        roving
                        item_key={item_key}
                        role=Role::ListItem
                        label
                        press_clicks=false
                        on_key
                    >|entry: CompositeEntryHandle| {
                        face.call(ToolRowHandle {
                            shown,
                            focused: entry.focused,
                        })
                    }</CompositeEntry>
                </Interactive>
                <Show value={shown}>|| {
                    let anchor = create_memo(move || {
                        let room = hung_over(row, overhang, inset, window.get());
                        OverlayAnchor::Rect(room)
                    });
                    view! {
                        <Floating anchor edge=Edge::TopEnd>||
                            <Interactive
                                @node_ref=&bar
                                press_focus=false
                                touch_target=false
                                on_hover_change={over_bar}
                            >
                                {tools.call()}
                            </Interactive>
                        </Floating>
                    }
                }</Show>
                <MenuPopup face=popup />
            </List>
        </ContextMenu>
    }
}

/// Where the tools of `row` have room, from their top end corner: `overhang` over the row's top,
/// or, where that has scrolled away or is under what covers the scroll, at the top of what is in
/// sight.
fn hung_over(row: NodeRef, overhang: f32, inset: f32, window: Vec2) -> Rect {
    let Some(node) = row.try_get() else {
        return Rect::NOTHING;
    };
    let Some(rect) = follow_window_rect(node) else {
        return Rect::NOTHING;
    };
    let covered = node
        .enclosing_scroll()
        .map_or(0.0, |scroll| scroll.covered.0);
    let cut = visible_rect(node)
        .map(|seen| seen.top())
        .filter(|top| *top > rect.top());
    let clear = cut.map_or(covered, |top| top.max(covered));
    let top = (rect.top() - overhang).max(clear);
    Rect::from_min_max(
        pos2(rect.left(), top),
        pos2(rect.right() - inset, window.y.max(top)),
    )
}
