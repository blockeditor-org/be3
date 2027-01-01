use std::cell::Cell;
use std::rc::Rc;

use crate::types::{KeyAt, KeyEvent, KeyPhase, KeyReveal, NodeId, NodeRef};
use beui_tree::reactive::*;

use beui_core::document::Document;
use beui_core::node::NodeOf;
use beui_types::Vec2;

pub(crate) use beui_core::timer::{
    Timer, create_timer, input_time, now, pin_wall_clock, utc_offset, wall_clock,
    wall_clock_is_pinned,
};

pub(crate) use beui_core::current::{
    close_keyboard, request_typed_paste, toggle_keyboard, try_with_document, type_events,
    with_document,
};

/// Sets `prop` on `node`, now and each time it changes. A fixed prop is set once, with no binding
/// made to find that out.
pub(crate) fn bind_prop<N: 'static, T: Clone + 'static>(
    node: NodeOf<N>,
    prop: Prop<T>,
    set: fn(&mut Document, NodeOf<N>, T),
) {
    match prop {
        Prop::Static(value) => with_document(|document| set(document, node, value)),
        Prop::Dynamic(read) => {
            create_binding(move || {
                let value = read.get();
                with_document(|document| set(document, node, value));
            });
        }
    }
}

pub(crate) fn copy(clip: be_lib_window_system::clip::Clip) {
    with_document(|document| document.requests().copy(clip));
}

pub(crate) fn share(clip: be_lib_window_system::clip::Clip) {
    with_document(|document| document.requests().share(clip));
}

pub(crate) fn open_link(link: be_lib_window_system::links::LinkOpen) {
    with_document(|document| document.requests().open_link(link));
}

pub(crate) fn use_share_sheet() -> ReadSignal<bool> {
    with_document(|document| document.requests().watch_share_sheet())
}

pub(crate) fn request_paste() {
    with_document(|document| document.requests().request_paste());
}

pub(crate) fn paste_asked() -> bool {
    with_document(|document| document.paste_asked())
}

pub(crate) fn pixels_per_point() -> ReadSignal<f32> {
    with_document(|document| document.watch_pixels_per_point())
}

pub(crate) fn use_viewport_size() -> ReadSignal<Vec2> {
    with_document(|document| document.watch_viewport_size())
}

pub(crate) fn use_fullscreen() -> ReadSignal<bool> {
    with_document(|document| document.windows().watch_fullscreen())
}

pub(crate) fn keys_at_hand() -> bool {
    try_with_document(|document| document.input().keys_at_hand()).unwrap_or(false)
}

pub(crate) fn touched_by_finger() -> bool {
    try_with_document(|document| document.input().touched_by_finger()).unwrap_or(false)
}

pub(crate) fn use_document_keyboard() -> ReadSignal<bool> {
    with_document(|document| document.input().watch_keyboard())
}

pub(crate) fn use_window_keyboard(node: impl Fn() -> Option<NodeId> + 'static) -> Memo<bool> {
    let keyboard = use_document_keyboard();
    let window = with_document(|document| document.input().watch_keyboard_window());
    create_memo(move || {
        keyboard.track();
        window.track();
        let node = node();
        try_with_document(|document| match node {
            Some(node) => document.window_has_keyboard(document.window_of(node)),
            None => document.input().has_keyboard(),
        })
        .unwrap_or(false)
    })
}

pub(crate) fn focus_ring(focused: Prop<bool>) -> Memo<bool> {
    let visible = with_document(|document| document.input().watch_focus_visible());
    let keyboard = with_document(|document| document.input().watch_keyboard());
    create_memo(move || focused.get() && visible.get() && keyboard.get())
}

pub(crate) fn focus_visible() -> bool {
    with_document(|document| {
        document.input().watch_focus_visible().get_untracked()
            && document.input().watch_keyboard().get_untracked()
    })
}

pub(crate) fn focus_held() -> Memo<bool> {
    let focused = with_document(|document| document.input().watch_focused());
    create_memo(move || focused.get().is_some())
}

pub(crate) fn holds_focus(node: NodeRef) -> Memo<bool> {
    let focused = with_document(|document| document.input().watch_focused());
    create_memo(move || {
        focused.get().is_some()
            && with_document(|document| {
                node.try_get()
                    .is_some_and(|node| document.focus_is_within(node))
            })
    })
}

pub(crate) fn on_key(
    at: KeyAt,
    phase: KeyPhase,
    reveal: KeyReveal,
    handler: impl Fn(KeyEvent) -> bool + 'static,
) {
    listen(at, phase, reveal == KeyReveal::Focus, handler);
}

pub(crate) fn on_paste(
    at: crate::types::NodeRef,
    formats: Prop<Vec<String>>,
    handler: impl Fn(beui_types::ClipItem) + 'static,
) {
    let listener = Rc::new(beui_core::paste::PasteListener {
        node: at,
        formats: std::cell::RefCell::new(Vec::new()),
        on_paste: beui_tree::callback::Callback::new(handler),
    });
    let held = Rc::clone(&listener);
    create_binding(move || {
        let formats = formats.get();
        *held.formats.borrow_mut() = formats;
    });
    with_document(|document| document.pastes().listen(Rc::downgrade(&listener)));
    on_cleanup(move || drop(listener));
}

pub(crate) fn takes_secret(secret: crate::reactive::Memo<bool>) {
    let fields = with_document(|document| document.masked_fields());
    let counted = Rc::new(std::cell::Cell::new(false));
    let count = Rc::clone(&fields);
    let counts = Rc::clone(&counted);
    create_binding(move || {
        if secret.get() && !counts.replace(true) {
            count.set(count.get() + 1);
        }
    });
    on_cleanup(move || fields.set(fields.get() - usize::from(counted.get())));
}

fn listen(at: KeyAt, phase: KeyPhase, reveal: bool, handler: impl Fn(KeyEvent) -> bool + 'static) {
    let handler: Rc<beui_types::keys::KeyHandler> = Rc::new(handler);
    let window = crate::window::use_opened_window().map(|window| window.id);
    with_document(|document| {
        document
            .keys()
            .listen(at, phase, reveal, Rc::downgrade(&handler), window)
    });
    on_cleanup(move || drop(handler));
}

pub(crate) fn keep_clear(node: NodeId, rects: Prop<Vec<crate::types::Rect>>) {
    create_effect(move || {
        let rects = rects.get();
        with_document(|document| document.set_kept_clear(node, Some(rects)));
    });
    on_cleanup(move || {
        try_with_document(|document| document.set_kept_clear(node, None));
    });
}

pub(crate) fn above_embeds(node: NodeId, above: Prop<Option<crate::types::AboveEmbeds>>) {
    create_effect(move || {
        let above = above.get();
        with_document(|document| document.set_above_embeds(node, above));
    });
    on_cleanup(move || {
        try_with_document(|document| document.set_above_embeds(node, None));
    });
}

pub(crate) fn to_host(window: crate::types::WindowId) -> Option<crate::types::HostTransform> {
    try_with_document(|document| Some(document.layer_space(window)?.to_host)).flatten()
}

pub(crate) fn held_modifiers() -> ReadSignal<beui_types::Modifiers> {
    with_document(|document| document.input().watch_modifiers())
}

pub(crate) fn on_finger_tap(tap: impl Fn(usize) -> bool + 'static) {
    let tap: Rc<beui_core::document_input::FingerTap> = Rc::new(tap);
    let window = crate::window::use_window().map_or(beui_types::WindowId::MAIN, |window| window.id);
    with_document(|document| {
        let input = document.input();
        input.register_finger_tap(window, Rc::downgrade(&tap));
    });
    on_cleanup(move || drop(tap));
}

pub(crate) fn on_finger_refused(refused: impl Fn() + 'static) {
    let refused: Rc<beui_core::document_input::FingerRefused> = Rc::new(refused);
    let window = crate::window::use_window().map_or(beui_types::WindowId::MAIN, |window| window.id);
    with_document(|document| {
        let input = document.input();
        input.register_finger_refused(window, Rc::downgrade(&refused));
    });
    on_cleanup(move || drop(refused));
}

pub(crate) fn fingers_tapped() -> bool {
    with_document(|document| document.fingers_tapped())
}

pub(crate) fn after_input(after: impl FnOnce() + 'static) {
    with_document(|document| document.after_input(after));
}

pub(crate) fn focus_takes_text() -> bool {
    with_document(|document| document.focus_takes_text())
}

pub(crate) fn bind(node: NodeId, effect: impl FnMut() + 'static) {
    let owner = with_document(|document| document.arena.owner(node));
    match owner.filter(ScopeContext::is_alive) {
        Some(owner) => owner.run(|| create_effect(effect)),
        None => create_effect(effect),
    };
}

pub(crate) fn bind_test_id(node: NodeId, test_id: Prop<String>) {
    let reading = match test_id {
        Prop::Static(value) => {
            with_document(|document| document.set_test_id(node, value));
            return;
        }
        Prop::Dynamic(reading) => reading,
    };
    let published: Cell<Option<String>> = Cell::new(None);
    bind(node, move || {
        let next = reading.get();
        let previous = published.replace(Some(next.clone()));
        with_document(|document| {
            if let Some(previous) = previous
                && previous != next
            {
                document.clear_test_id(node, &previous);
            }
            document.set_test_id(node, next);
        });
    });
}

pub(crate) fn bind_description(node: NodeId, description: Prop<String>) {
    bind(node, move || {
        let description = Some(description.get()).filter(|description| !description.is_empty());
        with_document(|document| document.set_description(node, description));
    });
}

pub(crate) use crate::core::nodes::{
    focus_ancestry, focused_node, kept_focus_within, opener_of, set_focus, stacked_at, tree_local,
    use_font_changes, use_main_pointer, use_preference_layer, use_preferences, use_text_scale,
    window_of,
};

pub(crate) fn use_preference_layers() -> Memo<beui_types::PreferenceLayers> {
    let layers = crate::core::nodes::use_preference_layers();
    create_memo(move || layers.get())
}
