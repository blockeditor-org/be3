pub use beui_tree::reactive::*;

use std::cell::Cell;
use std::time::{Duration, Instant};

use crate::core::reactive as core;
use crate::types::Key;
use crate::types::{
    Color, Direction, KeyPhase, MainPointer, Modifiers, Outline, Pos2, PreferenceLayer,
    PreferenceLayers, PreferenceSource, Preferences, TextScale, Vec2, WindowId,
};

pub use crate::animation::{
    Animation, AnimationFrame, Easing, Fling, Motion, create_animation, motion, tween,
};
pub use crate::colors::{define_colors, define_palette, resolve_color};
pub use crate::component_ref::ComponentRef;
pub use crate::components::list::ListItem;
pub use crate::file_picker::{
    FileFilter, FilePick, FilePicker, FileSource, create_file_picker, pick_file,
};
pub use crate::file_saver::{FileSave, SavedFile, save_file};
pub use crate::measure::{
    LineBox, TextGeometry, TextGeometrySignal, follow_window_rect, lay_out_text, measure,
    measure_text, report_size, visible_rect, window_rect, window_scale,
};
pub use crate::nodes::{Inspect, TreeNode, sort_in_document_order};
pub use crate::painter::{Draw, Painter, TextBlock};
pub use crate::types::ClipItem;
pub use crate::types::clipboard::formats;
pub use crate::types::keys::{KeyAt, KeyEvent, KeyInput, KeyReveal};
pub use crate::types::layer::OverlayAnchor;
pub use crate::types::node::{BuildsNode, ImeCursor, NamesNode, NodeId, NodeRef, create_host};
pub use crate::types::tree::{BareChild, FromPlaced, ParentKind, Placed};
pub use be_lib_window_system::opened::{Opened, OpenedWith};

pub type Child = NodeId;

/// What `@test_id` names: a node, control flow that builds at most one (`NamesNode`),
/// and a value child (`ChoiceItem`, `MenuItem`) whose parent binds the id on the row it
/// builds for it.
#[diagnostic::on_unimplemented(
    message = "a `{Self}` is no node, so `@test_id` has nothing to name",
    label = "a run of children has no node of its own: put `@test_id` on a tag inside each row, or on a tag around the run"
)]
pub trait TakesTestId: Sized {
    type Named;

    fn take_test_id(self, test_id: Prop<String>) -> Self::Named;
}

impl<T: NamesNode> TakesTestId for T {
    type Named = T::Named;

    fn take_test_id(self, test_id: Prop<String>) -> T::Named {
        let (named, node) = self.name_node();
        bind_test_id(node, test_id);
        named
    }
}

pub fn test_id<T: TakesTestId, M1>(
    built: T,
    value: impl IntoPropValue<Prop<String>, M1>,
) -> T::Named {
    built.take_test_id(value.into_prop_value())
}

pub fn node_ref<T: NamesNode>(built: T, reference: &NodeRef) -> T::Named {
    let (named, node) = built.name_node();
    reference.fill(node);
    named
}

/// Owned by the reactive scope that created it; calling it after that scope is gone does
/// nothing.
#[derive(Clone, Copy)]
pub struct Timer {
    timer: core::Timer,
    paused: Option<Stored<PausedTimer>>,
}

/// A timer made under `pause_while`, and when it was due as that paused it.
struct PausedTimer {
    paused: Memo<bool>,
    due: Cell<Option<Instant>>,
}

impl Timer {
    /// Keeps an earlier deadline if one is set; `restart` replaces it.
    pub fn start(&self, delay: Duration) {
        let held = self.paused.and_then(|held| held.try_value());
        match held.filter(|held| held.paused.get_untracked()) {
            Some(held) => {
                let due = now() + delay;
                let earlier = held.due.get().filter(|held| *held <= due);
                held.due.set(earlier.or(Some(due)));
            }
            None => self.timer.start(delay),
        }
    }

    pub fn restart(&self, delay: Duration) {
        self.stop();
        self.start(delay);
    }

    pub fn stop(&self) {
        self.timer.stop();
        if let Some(held) = self.paused.and_then(|held| held.try_value()) {
            held.due.set(None);
        }
    }

    pub fn running(&self) -> bool {
        let held = self.paused.and_then(|held| held.try_value());
        self.timer.due().is_some() || held.is_some_and(|held| held.due.get().is_some())
    }
}

#[derive(Clone, Copy)]
struct Paused(Memo<bool>);

/// While `paused`, nothing made under the current scope moves: its timers wait, each firing once
/// that ends if it was due meanwhile, and its animations finish at once. For what nobody sees,
/// such as the views of a hidden tab, so that it asks for no frames.
pub fn pause_while(paused: Memo<bool>) {
    provide_context(Paused(paused));
}

/// Whether what is made under the current scope is paused (`pause_while`); `None` where nothing
/// pauses it.
pub fn paused() -> Option<Memo<bool>> {
    use_context::<Paused>().map(|Paused(paused)| paused)
}

/// beui has no per-frame hook: anything that depends on time asks for it here. Due timers
/// run at the top of a frame and the document asks for a repaint at the next deadline, so
/// nothing is drawn while none is due. `work` returns `Some(delay)` to run again and
/// `None` once settled. A program settles for `drive` only once no frame is asked for
/// immediately, so endless motion (an indeterminate progress bar) should ask for its next
/// step a frame's time later (`Some(Duration::from_millis(16))`), not `Duration::ZERO`.
pub fn create_timer(work: impl Fn() -> Option<Duration> + 'static) -> Timer {
    let timer = core::create_timer(work);
    let paused = paused().map(|paused| {
        let held = store(PausedTimer {
            paused,
            due: Cell::new(None),
        });
        create_effect(move || {
            let held = held.value();
            if held.paused.get() {
                if let Some(due) = timer.due() {
                    held.due.set(Some(due));
                    timer.stop();
                }
            } else if let Some(due) = held.due.take() {
                timer.start(due.saturating_duration_since(now()));
            }
        });
        held
    });
    Timer { timer, paused }
}

/// The frame clock: tests stop and step it, so read time here, never `Instant::now()`.
pub fn now() -> Instant {
    core::now()
}

/// When the input being handled happened, as its platform says, which a gesture's speed is read
/// by: several may come in one frame, and a slow frame says nothing of the finger. Outside an
/// input it is `now`.
pub fn input_time() -> Instant {
    core::input_time()
}

pub fn wall_clock() -> Duration {
    core::wall_clock()
}

/// How far the local time is ahead of UTC, in seconds, read tracked: what is drawn by
/// it is drawn again as the device goes to another time zone.
pub fn utc_offset() -> i32 {
    core::utc_offset()
}

pub fn pin_wall_clock(at: Option<(Instant, Duration)>) {
    core::pin_wall_clock(at);
}

/// Whether the wall clock is pinned, as tests pin it.
pub fn wall_clock_is_pinned() -> bool {
    core::wall_clock_is_pinned()
}

pub fn after_input(after: impl FnOnce() + 'static) {
    core::after_input(after);
}

pub fn component_node() -> NodeRef {
    crate::core::tree::component_node()
}

pub fn component_placed() -> Reader<bool> {
    crate::core::tree::component_placed()
}

pub fn accessibility_reference(node: NodeId) -> accesskit::NodeId {
    crate::core::tree::accessibility_reference(node)
}

pub fn component_accessibility<M1>(node: impl IntoPropValue<Prop<accesskit::Node>, M1>) {
    crate::core::tree::component_accessibility(node.into_prop_value());
}

pub fn bind(node: NodeId, effect: impl FnMut() + 'static) {
    core::bind(node, effect);
}

pub fn bind_test_id(node: NodeId, test_id: Prop<String>) {
    core::bind_test_id(node, test_id);
}

/// Describes the first node at or within `node` that has accessibility of its own to
/// assistive technology with `description` (none while it is empty), where that gives no
/// description and another label: a tooltip describes the control it wraps so. The described
/// node is found each time the description changes, so one that appears within `node` later
/// is not described until then.
pub fn bind_description<M1>(node: NodeId, description: impl IntoPropValue<Prop<String>, M1>) {
    core::bind_description(node, description.into_prop_value());
}

pub fn tree_local<T: Clone + 'static>(make: impl FnOnce() -> T) -> T {
    core::tree_local(make)
}

/// Puts `clip` on the clipboard: `Clip::text` for plain text, or several
/// representations of the same content, richest first.
pub fn copy(clip: be_lib_window_system::clip::Clip) {
    COPIED.set(Some(now()));
    core::copy(clip);
}

thread_local! {
    static COPIED: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// When something was last copied (`copy`) with nothing pasted or typed since (`copy_used`), by
/// any document of the program.
pub fn copied_at() -> Option<Instant> {
    COPIED.get()
}

/// Notes that a text was changed since the last copy, which is not to be offered any more.
pub fn copy_used() {
    COPIED.set(None);
}

/// Hands `clip` to the platform's share sheet (the web's `navigator.share`, Android's send
/// intent), from the press that asks for it: a browser shares only within a user gesture.
/// Does nothing where `use_share_sheet` says the platform has none.
pub fn share(clip: be_lib_window_system::clip::Clip) {
    core::share(clip);
}

/// Opens `url`, a page of the web, in the person's browser, from the press that asks for it: a
/// browser opens a tab only within a user gesture.
pub fn open_link(url: impl Into<String>) {
    let url = url.into();
    let asked = url.clone();
    core::open_link(be_lib_window_system::links::LinkOpen::new(
        url,
        move |opened| {
            if let Err(why) = opened {
                eprintln!("beui: {asked} did not open: {why}");
            }
        },
    ));
}

/// Calls `opened` with what the program is opened with (a link, files, a notification of its own
/// pressed, or nothing where it was only started again), from before this was called on too, for as
/// long as the view this is called in lives. What an app of a host is opened with its host hears.
pub fn on_opened(opened: impl Fn(Opened) + 'static) {
    let waiting = create_signal(Vec::new());
    let hearing = be_lib_window_system::opened::hear(move |opened| {
        waiting.update(|waiting| waiting.push(opened));
    });
    create_effect(move || {
        if waiting.with(Vec::is_empty) {
            return;
        }
        for each in waiting.update(std::mem::take) {
            untrack(|| opened(each));
        }
    });
    on_cleanup(move || drop(hearing));
}

/// Whether the platform has a share sheet for `share`: show a Share control only while it does.
pub fn use_share_sheet() -> ReadSignal<bool> {
    core::use_share_sheet()
}

pub fn request_paste() {
    core::request_paste();
}

/// Whether the paste being handled (`on_paste`) is one asked for with `request_paste`, not one the
/// person typed.
pub fn paste_asked() -> bool {
    core::paste_asked()
}

pub fn type_events(events: Vec<crate::types::Input>) {
    core::type_events(events);
}

pub fn request_typed_paste() {
    core::request_typed_paste();
}

pub fn toggle_keyboard() {
    core::toggle_keyboard();
}

pub fn close_keyboard() {
    core::close_keyboard();
}

pub fn window_of(node: NodeId) -> WindowId {
    core::window_of(node)
}

pub fn opener_of(node: NodeId) -> NodeId {
    core::opener_of(node)
}

pub fn stacked_at(nodes: &[NodeId], window: WindowId, pos: Pos2) -> Vec<NodeId> {
    core::stacked_at(nodes, window, pos)
}

pub fn focused_node() -> Option<NodeId> {
    core::focused_node()
}

/// The node within `root` that `root`'s window holds the focus at: the focused one while the
/// keyboard is in that window, else the one the window kept when the keyboard went to another of
/// the document's windows, which it gets back when the keyboard returns.
pub fn kept_focus_within(root: NodeId) -> Option<NodeId> {
    core::kept_focus_within(root)
}

pub fn set_focus(node: Option<NodeId>) {
    core::set_focus(node);
}

pub fn focus_ancestry() -> Vec<NodeId> {
    core::focus_ancestry()
}

pub fn focus_takes_text() -> bool {
    core::focus_takes_text()
}

pub fn focus_ring<M1>(focused: impl IntoPropValue<Prop<bool>, M1>) -> Memo<bool> {
    core::focus_ring(focused.into_prop_value())
}

pub fn focus_visible() -> bool {
    core::focus_visible()
}

pub fn holds_focus(node: NodeRef) -> Memo<bool> {
    core::holds_focus(node)
}

/// Whether any node of the document has the focus.
pub fn focus_held() -> Memo<bool> {
    core::focus_held()
}

pub fn focus_outline<M1, M2>(
    focused: impl IntoPropValue<Prop<bool>, M1>,
    color: impl IntoPropValue<Prop<Color>, M2>,
    width: f32,
    offset: f32,
) -> Memo<Option<Outline>> {
    let ring = focus_ring(focused);
    let color = color.into_prop_value();
    create_memo(move || {
        ring.get()
            .then(|| Outline::new(color.get(), width).offset(offset))
    })
}

/// Says that what lies over its page, as a canvas's camera and the notices at the window's foot,
/// keeps clear of `kept` of `node`.
pub fn keep_clear<M1>(node: NodeId, kept: impl IntoPropValue<Prop<crate::types::KeptClear>, M1>) {
    core::keep_clear(node, kept.into_prop_value());
}

/// Keeps `node` above embeds painted before it: see `AboveEmbeds`.
pub fn above_embeds<M1>(
    node: NodeId,
    above: impl IntoPropValue<Prop<Option<crate::types::AboveEmbeds>>, M1>,
) {
    core::above_embeds(node, above.into_prop_value());
}

/// Where `pos` of `from` is in `to`'s points, where one host shows both (`to_host`). It never goes
/// by where windows lie on the screen, as the pointer does (`Windows::point`).
pub fn window_point(pos: Pos2, from: WindowId, to: WindowId) -> Option<Pos2> {
    match from == to {
        true => Some(pos),
        false => Some(to_host(to)?.inverse_point(to_host(from)?.point(pos))),
    }
}

pub fn to_host(window: WindowId) -> Option<crate::types::HostTransform> {
    core::to_host(window)
}

/// Moves the focus through what Tab stops at in `row` with the arrow keys along `direction`, Home
/// and End. It goes on from a control that was disabled while it held the focus.
pub fn arrow_focus<M1>(row: NodeRef, direction: impl IntoPropValue<Prop<Direction>, M1>) {
    let direction = direction.into_prop_value();
    on_key(
        KeyAt::Node(row),
        KeyPhase::Bubble,
        KeyReveal::Focus,
        move |event| {
            let Some(press) = event.press() else {
                return false;
            };
            let (back, forth) = match direction.get_untracked() {
                Direction::Horizontal => (Key::ArrowLeft, Key::ArrowRight),
                Direction::Vertical => (Key::ArrowUp, Key::ArrowDown),
            };
            if press.modifiers.ctrl || press.modifiers.alt || press.modifiers.shift {
                return false;
            }
            let Some(row) = row.try_get() else {
                return false;
            };
            let within = row.focusables_within();
            let Some(at) =
                focused_node().and_then(|focused| within.iter().position(|node| *node == focused))
            else {
                return false;
            };
            let stops = row.tab_stops_within();
            let stop = |node: &&NodeId| stops.contains(node);
            let to = match press.key {
                key if key == back => within[..at].iter().rfind(stop),
                key if key == forth => within[at + 1..].iter().find(stop),
                Key::Home => stops.first(),
                Key::End => stops.last(),
                _ => None,
            };
            let Some(to) = to else {
                return false;
            };
            if press.pressed {
                set_focus(Some(*to));
            }
            true
        },
    );
}

pub fn held_modifiers() -> ReadSignal<Modifiers> {
    core::held_modifiers()
}

pub fn on_key(
    at: KeyAt,
    phase: KeyPhase,
    reveal: KeyReveal,
    handler: impl Fn(KeyEvent) -> bool + 'static,
) {
    core::on_key(at, phase, reveal, handler);
}

/// Takes pastes while the focus is on `at` or inside it: the paste travels the focus path as a
/// key does, and the nearest listener whose `formats` (preferred first) include the clip's
/// hears it (projects/be3/guides/beui_keyboard.md). A collection listens once and pastes into its focused
/// item; `OnPaste` wraps a view in one.
pub fn on_paste<M1>(
    at: NodeRef,
    formats: impl IntoPropValue<Prop<Vec<String>>, M1>,
    handler: impl Fn(crate::types::ClipItem) + 'static,
) {
    core::on_paste(at, formats.into_prop_value(), handler);
}

/// Says a secret is typed in the view asking, from when `secret` says so until it is gone, which its
/// document's window asks say from the frame it appears in (`WindowRequests::masked`). A text input
/// that masks what is typed does; a view whose field shows a secret as typed (a link, a recovery
/// phrase) says so itself.
pub fn takes_secret(secret: crate::reactive::Memo<bool>) {
    core::takes_secret(secret);
}

/// Whether the input being handled ended a tap by several fingers, which who hears it
/// (`on_finger_tap`) is told after what waits for the input's end (`after_input`).
pub fn fingers_tapped() -> bool {
    core::fingers_tapped()
}

/// Has `tap` hear a tap by several fingers together, by how many, in the window it is asked in, until
/// one that hears it says it took it.
pub fn on_finger_tap(tap: impl Fn(usize) -> bool + 'static) {
    core::on_finger_tap(tap);
}

/// Has `refused` hear each finger that lands, in the window it is asked in, where one draws and does
/// nothing there, as canvas touch is off (`Preferences::canvas_touch`).
pub fn on_finger_refused(refused: impl Fn() + 'static) {
    core::on_finger_refused(refused);
}

/// Whether what was last pressed was a mouse's button or a key, so there are keys to hold with it:
/// a finger, a pen and a screen reader come without.
pub fn keys_at_hand() -> bool {
    core::keys_at_hand()
}

pub fn touched_by_finger() -> bool {
    core::touched_by_finger()
}

/// Whether the document has the keyboard; in an app, true while any of the app's views has it.
/// An editor asks `Editor::has_keyboard` whether one of its own views has it.
pub fn use_document_keyboard() -> ReadSignal<bool> {
    core::use_document_keyboard()
}

/// Whether the window holding the node `node` names has the keyboard
/// (`Document::window_has_keyboard`): the document has it, and where its host places its
/// windows, the host says it is that window. Another window of the document (a dialog of the same
/// app) taking the keyboard is not this one's. While `node` names none, as the document's.
pub fn use_window_keyboard(node: impl Fn() -> Option<NodeId> + 'static) -> Memo<bool> {
    core::use_window_keyboard(node)
}

pub fn use_fullscreen() -> ReadSignal<bool> {
    core::use_fullscreen()
}

/// The pixels per point the window something is built in is laid out at: its display's, and any
/// zoom.
pub fn pixels_per_point() -> Memo<f32> {
    let shared = core::pixels_per_point();
    let window = crate::window::use_window();
    create_memo(move || {
        let own = window.and_then(|window| window.pixels_per_point.get());
        own.unwrap_or_else(|| shared.get())
    })
}

pub fn use_viewport_size() -> Memo<Vec2> {
    let viewport = core::use_viewport_size();
    let window = crate::window::use_window();
    create_memo(move || match window.filter(|window| window.is_window()) {
        Some(window) => window.size.get(),
        None => viewport.get(),
    })
}

/// Notified when the document's fonts change, so text laid out outside the tree
/// (`lay_out_text`) is measured again.
pub fn use_font_changes() -> Trigger {
    core::use_font_changes()
}

pub fn use_preferences() -> Memo<Preferences> {
    core::use_preferences()
}

/// How finely the device's main pointer points (`Preferences::pointer`), the document's one signal
/// of it. What a finger presses has 48 points, whatever the window's size: a tablet lays out as a
/// desktop does, and a narrow window on a desktop is still pressed with a mouse.
pub fn use_main_pointer() -> ReadSignal<MainPointer> {
    core::use_main_pointer()
}

#[derive(Clone, Copy)]
struct TextScaleWithin(ReadSignal<TextScale>);

/// How much larger than drawn text is shown: the document's one signal of what the person has
/// their system show (`Preferences::text_scale`), or what `provide_text_scale` says within it.
/// Every text reads it.
pub fn use_text_scale() -> ReadSignal<TextScale> {
    match use_context::<TextScaleWithin>() {
        Some(TextScaleWithin(scale)) => scale,
        None => core::use_text_scale(),
    }
}

/// Has the text on this scope shown `scale` times as large, whatever the person's own size: for
/// what everyone must see the same amount of, such as what lies on a canvas.
pub fn provide_text_scale(scale: ReadSignal<TextScale>) {
    provide_context(TextScaleWithin(scale));
}

pub fn use_preference_layers() -> Memo<PreferenceLayers> {
    core::use_preference_layers()
}

pub fn use_preference_layer(source: PreferenceSource) -> Binding<PreferenceLayer> {
    core::use_preference_layer(source)
}
