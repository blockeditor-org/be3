use crate::layer_policy::LayerPolicy;
use crate::layer_stack::Overlay;
use beui_view::types::Dismiss;
use beui_view::types::icons::ICON_ELLIPSIS;
use beui_view::types::{Align, Direction};
use std::cell::RefCell;
use std::rc::Rc;

use crate as unstyled;
use crate::anchored::SheetWhen;
use crate::button::ButtonHandle;
use crate::menu::MenuItem;
use crate::menu_popup::{MenuPopup, MenuStyle};
use beui_view::primitives::*;
use beui_view::reactive::KeyAt;
use beui_view::reactive::NodeId;
use beui_view::reactive::OverlayAnchor;
use beui_view::reactive::*;
use beui_view::types::Placement;
use beui_view::types::PointerPress;
use beui_view::types::{Key, KeyPhase};
use beui_view::types::{Pos2, Rect, pos2};

#[derive(Clone, Copy)]
struct State {
    overlay: NodeRef,
    content: NodeRef,
    toolbar: NodeRef,
    more: NodeRef,
}

/// Opens a menu of `items` over its child on a secondary click (at the pointer)
/// or, with the focus inside it or on the control it belongs to, on Shift+F10 or
/// the Menu key (beneath the child); Ctrl or Alt with either is left alone. It
/// writes `at` (the press, or `None` beneath the child) and then `open`; an owner
/// opens it the same way. The menu's own keys are `MenuList`'s. Choosing a leaf
/// closes every level; a press outside closes them all.
#[component]
pub fn ContextMenu(
    #[prop(default = ComponentRef::new())] api: ComponentRef<ContextMenuApi>,
    children: NodeId,
    items: Children<MenuItem>,
    menu: MenuStyle,
    #[prop(default = 0.0)] child_grow: Prop<f32>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = false)] open: Binding<bool>,
    #[prop(default = None)] at: Binding<Option<Pos2>>,
    /// `Placement::Menu`, or `Placement::BELOW_START` for a menu that must keep clear of what it opened
    /// from, such as a bar.
    #[prop(default = Placement::Menu)]
    placement: Prop<Placement>,
    #[prop(default = None)] bounds: Prop<Option<Rect>>,
    #[prop(default = false)] selection: bool,
    #[prop(default = None)] toolbar_at: Prop<Option<Rect>>,
    #[prop(default = true)] opens_on_hold: bool,
    on_toolbar_close: Callback<()>,
) -> NodeId {
    let focusing = create_signal(true);
    let holder = NodeRef::new();
    // A menu opened by its owner focuses, as one opened by a press or a key does; only the
    // toolbar's More leaves the focus where it was.
    create_effect(move || {
        if !open.get() {
            untrack(|| focusing.set(true));
        }
    });
    on_key(
        KeyAt::Control(holder),
        KeyPhase::Bubble,
        KeyReveal::Focus,
        move |event| {
            let Some(press) = event.press() else {
                return false;
            };
            let held = press.modifiers;
            let menu_key = match press.key {
                Key::F10 => held.shift && !held.ctrl && !held.alt,
                Key::ContextMenu => !held.ctrl && !held.alt,
                _ => false,
            };
            if !menu_key || event.target.node.is_none() || disabled.get_untracked() {
                return false;
            }
            if press.pressed {
                at.set(None);
                open.set(true);
            }
            true
        },
    );
    let (overlay, content) = (NodeRef::new(), NodeRef::new());
    let (toolbar, bar, more_button) = (NodeRef::new(), NodeRef::new(), NodeRef::new());
    api.fill(ContextMenuApi(State {
        overlay,
        content,
        toolbar,
        more: more_button,
    }));

    let sheet = match selection {
        true => SheetWhen::Never,
        false => SheetWhen::Touched,
    };
    // The menu is built when it opens and dropped once its close has finished leaving, so a
    // closed context menu costs nothing but its holder.
    let built = create_signal(false);
    create_effect(move || {
        if open.get() {
            untrack(|| built.set(true));
        }
    });
    let gone = Callback::new(move |()| {
        if built.is_alive() && !open.get_untracked() {
            built.set(false);
        }
    });
    let toolbar_style = menu.toolbar();
    let has_toolbar = toolbar_style.is_some();
    let toolbar_open = create_memo(move || {
        has_toolbar && toolbar_at.with(Option::is_some) && !open.get() && !disabled.get()
    });
    let toolbar_anchor =
        create_memo(move || OverlayAnchor::Rect(toolbar_at.get().unwrap_or(Rect::NOTHING)));
    let more = Callback::new(move |point: Pos2| {
        at.set(Some(point));
        focusing.set(false);
        open.set(true);
        on_toolbar_close.call(());
    });
    create_effect(move || {
        if has_toolbar {
            return;
        }
        if let Some(rect) = toolbar_at.get() {
            more.call(pos2(rect.center().x, rect.bottom()));
        }
    });
    let choose = Callback::new(move |_: usize| on_toolbar_close.call(()));
    let items = items.into_run();
    let toolbar_items = items.clone();
    let press = crate::Press::new().on_secondary_press(move |press: PointerPress| {
        if disabled.get() || (press.touch && !opens_on_hold) {
            return;
        }
        at.set(Some(press.pos));
        open.set(true);
    });
    view! {
        <Interactive
            @node_ref=&holder
            presses={press.presses()}
            on_pointer={press.on_pointer()}
            on_press_outside={move |pos: Pos2| {
                let on_bar = bar
                    .try_get()
                    .and_then(|bar| measure(bar).get_untracked())
                    .is_some_and(|bar| bar.rect.contains(pos));
                let on_selection = toolbar_at
                    .get_untracked()
                    .is_some_and(|rect| rect.contains(pos));
                if toolbar_open.get_untracked() && !on_bar && !on_selection {
                    on_toolbar_close.call(());
                }
            }}
        >
            <List spacing=0.0>
                <ListItem grow=child_grow>{children}</ListItem>
                <Show value={built}>
                    <MenuPopup
                        overlay
                        content
                        items={items.clone()}
                        menu={menu}
                        anchor={holder}
                        open
                        at
                        placement
                        bounds
                        sheet
                        focusing
                        on_gone={gone}
                    />
                </Show>
                {toolbar_style.map(|(button, panel)| view! {
                    <Show value={toolbar_open}>
                        <Toolbar
                            @node_ref=&toolbar
                            items={toolbar_items.clone()}
                            button
                            panel
                            anchor={toolbar_anchor}
                            bar
                            more={more_button}
                            on_choose={choose}
                            on_more={more}
                            on_dismiss={move || on_toolbar_close.call(())}
                        />
                    </Show>
                })}
            </List>
        </Interactive>
    }
}

#[component]
fn Toolbar(
    items: Run<MenuItem>,
    button: RenderFn<ButtonHandle, NodeId>,
    panel: RenderFn<NodeId, NodeId>,
    anchor: Memo<OverlayAnchor>,
    bar: NodeRef,
    more: NodeRef,
    on_choose: Callback<usize>,
    on_more: Callback<Pos2>,
    on_dismiss: Callback<()>,
) -> NodeId {
    let shown = store(RefCell::new(Vec::<Rc<MenuItem>>::new()));
    let buttons = RenderFn::new(move |()| {
        items.build_each(
            shown,
            |_, item| item,
            move |index| {
                let item = shown.with(|shown| shown.borrow()[index].clone());
                match item.children.get_untracked().is_empty() {
                    true => view! {
                        <ToolbarButton item index button on_choose />
                    },
                    false => view! {
                        <List spacing=0.0 />
                    },
                }
            },
        )
    });
    view! {
        <Overlay
            anchor
            placement=Placement::ABOVE_CENTER
            policy=LayerPolicy::Pass
            contains_focus=false
            open=true
            on_dismiss={move |reason: Dismiss| {
                if reason != Dismiss::OutsidePress {
                    on_dismiss.call(());
                }
            }}
        >
            {panel.call(view! {
                <List
                    @node_ref=&bar
                    direction=Direction::Horizontal
                    align=Align::Center
                    spacing=0.0
                >
                    {buttons.call(())}
                    <unstyled::Button
                        @node_ref=&more
                        label="More"
                        glyph=ICON_ELLIPSIS
                        icon_only=true
                        tab_stop=false
                        press_focus=false
                        on_click_at={move |press: PointerPress| on_more.call(press.pos)}
                    >|handle: ButtonHandle| {
                        button.call(handle)
                    }</unstyled::Button>
                </List>
            })}
        </Overlay>
    }
}

#[component]
fn ToolbarButton(
    item: Rc<MenuItem>,
    index: usize,
    button: RenderFn<ButtonHandle, NodeId>,
    on_choose: Callback<usize>,
) -> NodeId {
    let disabled = item.disabled;
    let action = item.action.clone();
    let clicked = item.on_click;
    view! {
        <unstyled::Button
            label={item.label}
            disabled={item.disabled}
            tab_stop=false
            press_focus=false
            on_click={move || {
                if disabled.get_untracked() {
                    return;
                }
                on_choose.call(index);
                if let Some(action) = &action {
                    action.run();
                }
                clicked.call(());
            }}
        >|handle: ButtonHandle| {
            button.call(handle)
        }</unstyled::Button>
    }
}

#[derive(Clone, Copy)]
pub struct ContextMenuApi(State);

impl ContextMenuApi {
    pub fn menu(&self) -> NodeId {
        self.0.content.get()
    }

    pub fn overlay(&self) -> NodeId {
        self.0.overlay.get()
    }

    /// Whether its menu is built: only from an open until its close has finished leaving.
    pub fn built(&self) -> bool {
        self.0.overlay.try_get().is_some()
    }

    pub fn open(&self, tree: &impl Inspect) -> bool {
        self.0
            .overlay
            .try_get()
            .is_some_and(|overlay| tree.is_overlay_open(overlay))
    }

    pub fn toolbar(&self, tree: &impl Inspect) -> Option<NodeId> {
        self.0
            .toolbar
            .try_get()
            .filter(|toolbar| tree.is_overlay_open(*toolbar))
    }

    pub fn more(&self) -> NodeId {
        self.0.more.get()
    }
}
