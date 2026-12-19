use accesskit::{Node, Role};

use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Vec2;
use beui_view::types::{CursorIcon, Key, KeyPress};

pub struct PointerLockHandle {
    pub locked: Binding<bool>,
    pub hovered: ReadSignal<bool>,
    pub focused: ReadSignal<bool>,
}

/// Takes the pointer when pressed and reports relative motion through
/// `on_motion` while `locked`. It lets go on Escape, on losing focus and when
/// removed.
///
/// It only asks (`pointer_locked` on its `Interactive`, published as
/// `WindowRequests::pointer_locked`); whoever shows the document locks the cursor.
/// A browser drops the lock itself on blur and Escape and refuses one without a
/// user gesture; the document answers by clearing focus, so the next press locks
/// again.
#[component]
pub fn PointerLock(
    locked: Binding<bool>,
    #[prop(default = CursorIcon::Default)] cursor: Prop<CursorIcon>,
    on_motion: Callback<Vec2>,
    on_key: Callback<KeyPress, bool>,
    accessibility: Option<Prop<Node>>,
    #[prop(children)] content: Option<Render<PointerLockHandle, NodeId>>,
) -> NodeId {
    let current = locked;
    let hovered = create_signal(false);
    let focused = create_signal(false);

    let accessibility = accessibility.unwrap_or_else(|| Prop::Static(Node::new(Role::Button)));
    component_accessibility(accessibility);

    let change = move |next: bool| current.set(next);

    let engage = move || change(true);
    let release = move || change(false);
    let blurred = move |next: bool| {
        focused.set(next);
        if !next {
            release();
        }
    };
    let key = move |press: KeyPress| {
        if current.get_untracked() && press.key == Key::Escape {
            if press.pressed {
                release();
            }
            return true;
        }
        on_key.call(press)
    };

    let content_node = content.map(|build| {
        build.call(PointerLockHandle {
            locked: current,
            hovered: hovered.read_only(),
            focused: focused.read_only(),
        })
    });

    let press = crate::Press::new().on_click(engage);
    view! {
        <Interactive
            focusable=true
            on_focus_change={blurred}
            on_activate={engage}
            on_key={key}
            on_motion={move |motion: Vec2| on_motion.call(motion)}
            cursor={cursor}
            pointer_locked={current}
            presses={press.presses()}
            on_pointer={press.on_pointer()}
            on_hover_change={hovered}
            children={content_node}
        />
    }
}
