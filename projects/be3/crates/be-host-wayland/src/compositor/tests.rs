use std::collections::HashMap;

use be_lib_ui_types::input::KeyChord;

use super::*;

mod a_bell_rung_on_a_window_reaches_the_shell;
mod a_button_beyond_the_five_reaches_the_window_with_its_own_code;
mod a_cancel_lets_go_of_everything_held_on_a_window;
mod a_click_on_the_ui_dismisses_a_grabbed_popup;
mod a_client_cursor_surface_reaches_the_platform_as_a_cursor_image;
mod a_closed_window_leaves_the_list;
mod a_confined_pointer_stays_in_its_region_until_another_window_is_pressed;
mod a_cursor_shape_a_client_names_is_shown_over_its_window;
mod a_cursor_surface_without_a_buffer_hides_the_pointer;
mod a_dmabuf_window_samples_the_clients_pixels;
mod a_drag_begun_by_a_finger_drops_onto_the_window_under_it;
mod a_drag_does_not_drop_onto_a_window_a_modal_dialog_blocks;
mod a_drag_reaches_a_popup_past_its_windows_edge;
mod a_drawn_window_is_listed_and_fitted_to_where_it_is_shown;
mod a_fifo_commit_waits_for_the_flip_that_shows_the_one_before;
mod a_file_dropped_from_outside_reaches_the_window_under_the_pointer;
mod a_file_taken_back_outside_leaves_the_window_without_a_drop;
mod a_finger_held_on_a_window_stays_on_it_past_its_edge;
mod a_finger_on_a_window_that_takes_no_touch_moves_and_presses_its_pointer;
mod a_frame_callback_waits_for_the_flip_of_the_screen_the_window_is_on;
mod a_fullscreen_window_covers_only_its_own_screen;
mod a_key_an_action_takes_from_a_window_makes_the_keyboard_leave_and_enter_it_again;
mod a_key_held_while_the_keyboard_moves_to_another_window_is_released_there;
mod a_key_held_while_the_window_that_heard_it_goes_is_let_go_of;
mod a_launched_program_is_given_a_token_that_brings_a_window_forward;
mod a_locked_pointer_holds_still_and_moves_by_the_platforms_raw_motion_until_the_host_loses_focus;
mod a_locked_session_gives_no_window_the_keyboard_or_the_pointer;
mod a_maximized_window_keeps_its_place_and_is_told_it_is_maximized;
mod a_menubar_moving_to_its_next_menu_keeps_the_keyboard_on_it;
mod a_modal_dialog_keeps_presses_and_keys_from_its_parent;
mod a_move_asked_from_a_finger_held_on_the_window_begins_one;
mod a_move_asked_from_a_pen_held_on_a_window_that_takes_tablets_begins_one;
mod a_pen_over_a_window_reaches_it_as_a_tablet_tool_with_its_pressure;
mod a_pen_over_a_window_that_takes_no_tablets_moves_and_presses_its_pointer;
mod a_placeholder_commit_is_not_a_size_the_window_picked;
mod a_popup_reaching_past_its_window_keeps_its_size_and_is_shown_outside_it;
mod a_press_held_past_its_window_moves_in_its_own_windows_pixels;
mod a_press_held_when_a_dialog_turns_modal_is_still_released;
mod a_press_on_a_window_reports_it_raised_even_when_it_has_the_keyboard;
mod a_process_the_compositor_launched_can_be_ended;
mod a_program_inhibits_shortcuts_until_they_are_taken_back;
mod a_program_that_is_not_found_is_reported;
mod a_programs_move_resize_menu_and_minimize_requests_reach_the_shell;
mod a_repositioned_popup_is_configured_again;
mod a_resized_window_shows_unscaled_until_it_commits_the_new_size;
mod a_shown_dmabuf_is_released_once_a_newer_one_is_painted;
mod a_shown_window_that_inhibits_idle_keeps_the_session_awake;
mod a_single_pixel_buffer_fills_its_window_with_one_color;
mod a_stale_or_foreign_token_does_not_take_the_focus;
mod a_surfaces_alpha_multiplier_fades_it;
mod a_timed_commit_is_applied_on_the_first_frame_at_its_time;
mod a_token_from_a_click_in_the_focused_window_brings_another_window_forward;
mod a_token_is_lost_once_the_keyboard_leaves_its_window;
mod a_turned_wheel_reaches_a_window_as_wheel_notches_and_a_trackpad_as_a_slide;
mod a_wake_from_the_host_counts_as_activity;
mod a_window_a_host_shows_zoomed_keeps_its_popups_on_the_screen_as_it_shows_there;
mod a_window_asked_fullscreen_on_an_output_fills_that_monitor;
mod a_window_asking_for_fullscreen_before_it_is_shown_is_answered;
mod a_window_asking_for_fullscreen_covers_the_screen;
mod a_window_brought_forward_while_it_is_not_shown_is_reported_raised;
mod a_window_dragged_from_drops_onto_the_window_under_the_pointer;
mod a_window_given_a_parent_after_its_first_commit_becomes_its_dialog;
mod a_window_is_asked_for_the_fractional_scale_of_the_monitor_it_is_on;
mod a_window_is_told_to_draw_again_on_the_frame_clock_while_nothing_presents_the_host;
mod a_window_let_go_of_lets_go_of_the_keyboard;
mod a_window_let_go_of_lets_go_of_what_presses_on_it;
mod a_window_no_shell_owns_gets_no_input_and_is_still_pinged;
mod a_window_on_no_screen_has_its_presentation_discarded;
mod a_window_placed_nowhere_is_suspended_until_placed_again;
mod a_window_that_copies_keeps_its_own_selection;
mod a_window_that_moves_without_resizing_is_not_configured_again;
mod a_window_that_picks_its_own_size_reports_it_and_is_told_the_size_it_is_placed_at;
mod a_window_that_stops_answering_pings_is_not_responding_until_it_answers;
mod a_window_that_unmaps_leaves_the_list_until_it_maps_again;
mod a_window_whose_parent_is_not_shown_is_a_window_of_its_own;
mod a_window_whose_text_field_is_enabled_asks_for_the_keyboard_and_takes_typed_text;
mod a_windows_surfaces_are_drawn_back_to_front;
mod activating_a_window_with_a_modal_dialog_raises_the_dialog;
mod an_image_a_program_copies_reaches_the_host;
mod an_inhibitor_on_a_window_that_is_not_shown_does_not_keep_the_session_awake;
mod an_output_lists_only_its_current_mode_in_pixels;
mod closing_a_window_frees_its_texture;
mod closing_a_window_that_is_not_responding_asks_it_and_closing_it_again_ends_it;
mod each_monitor_is_an_output_and_a_window_enters_the_one_it_is_on;
mod every_format_the_host_copies_is_offered_to_programs;
mod files_dropped_on_a_window_are_its_own_though_the_pointer_moves_on_in_the_same_frame;
mod fingers_lifted_off_a_trackpad_stop_the_windows_scroll;
mod idle_notifications_tell_clients_when_the_user_idles_and_resumes;
mod keys_follow_the_focus_between_the_ui_and_a_window;
mod keys_typed_without_a_place_are_found_in_the_active_layout;
mod leaving_fullscreen_returns_the_window_to_where_it_was_shown;
mod only_an_input_idle_notification_ignores_inhibitors;
mod presentation_feedback_carries_the_flip_time;
mod switching_middle_click_paste_on_again_keeps_the_selection;
mod switching_the_layout_reaches_programs_and_keys_typed_without_a_place;
mod taking_back_a_locked_pointer_lasts_until_its_window_is_clicked;
mod text_a_program_copies_is_offered_to_x11_programs;
mod text_a_program_copies_reaches_the_host;
mod text_a_program_copies_while_the_hosts_clipboard_is_read_stays_its_own;
mod text_an_x11_program_copies_reaches_the_host_and_programs;
mod text_copied_outside_replaces_a_programs_selection_once_the_host_is_focused;
mod text_copied_outside_the_host_is_offered_to_programs;
mod text_the_host_copies_is_offered_to_programs;
mod text_the_host_copies_is_offered_to_x11_programs;
mod the_pointer_shows_the_cursor_surface_a_client_sets_over_its_window;
mod the_seat_offers_touch_only_while_a_touchscreen_is_attached;
mod the_session_idles_from_its_last_input;
mod the_toplevel_list_follows_windows_opening_retitled_and_closing;
mod the_ui_can_make_a_window_fullscreen_and_take_it_back;
mod touchpad_gestures_and_pointer_motion_over_a_window_reach_it;
mod two_fingers_on_a_window_reach_it_as_two_touch_points;
mod uploads_are_submitted_while_nothing_is_painted;
mod with_middle_click_paste_off_a_selection_stays_its_owners_and_is_offered_to_no_one;
mod with_middle_click_paste_off_x11_keeps_its_primary_selection_to_itself;
mod with_middle_click_paste_on_a_selection_is_offered_until_it_is_switched_off;
mod with_middle_click_paste_on_x11_and_wayland_programs_share_the_primary_selection;

use be_lib_input_router::{HitTest, Routed, Router};
use be_lib_window_system::event::FileDrag;
use be_lib_window_system::window::WindowSize;
use beui::native::{Document, FrameOutput, enter};
use beui::{Input, Key, Keystroke, pos2};
use beui_host::native::testing::Stepped;
use smithay::wayland::selection::SelectionTarget;

use crate::Placed;
use crate::test_client::{Heard, TestClient, TestWindow};

const SCREEN: Vec2 = Vec2::new(1000.0, 700.0);
const SHOWN: Vec2 = Vec2::new(400.0, 300.0);
/// Where the shell shows UI of its own, over the windows.
const BAR: Rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(SCREEN.x, 40.0));

/// A desktop as small as one can be, which shows the compositor's windows as be-host's root
/// does: it places them, stacked down from the bar, and hands each what a router finds is for it.
struct Shell {
    compositor: Compositor,
    /// What the compositor's window store lives in.
    _document: Document,
    copy: Option<be_lib_window_system::clip::Clip>,
    /// What files dragged from outside did since the last frame, whether they are still carried,
    /// and the window they are over.
    files: Vec<FileDrag>,
    carrying: bool,
    files_over: Option<WindowId>,
    input: Vec<(Input, Instant)>,
    router: Router<Target>,
    /// Each window it places, with how many times it was raised, which gives it the keyboard.
    shown: Vec<(WindowId, u64)>,
    /// Where it shows a window it was told to place (`Harness::place`).
    placed: HashMap<WindowId, Option<Placed>>,
    /// How many times it took Alt+Tab.
    switched: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Shell,
    Window(WindowId),
}

/// An input for a window, with the other window the pointer is over.
type Delivery = (WindowId, Option<WindowId>, (Input, Instant));

/// What the shell shows as input lands on it: the bar over everything while the session is
/// locked, and the areas each window and its popups take, the topmost first.
struct Hits {
    locked: bool,
    areas: Vec<(WindowId, Rect)>,
    windows: Windows,
}

impl HitTest for Hits {
    type Target = Target;

    fn hit(&self, at: Pos2) -> Option<Target> {
        if self.locked || BAR.contains(at) {
            return Some(Target::Shell);
        }
        let window = self.areas.iter().find_map(|(id, area)| {
            let local = self.local(Target::Window(*id), at)?;
            area.contains(local).then_some(*id)
        })?;
        Some(Target::Window(window))
    }

    fn local(&self, target: Target, at: Pos2) -> Option<Pos2> {
        match target {
            Target::Shell => Some(at),
            Target::Window(id) => Some(self.windows.placed(id)?.to_host.inverse()?.apply(at)),
        }
    }

    fn placer(&self, target: Target) -> Option<Target> {
        matches!(target, Target::Window(_)).then_some(Target::Shell)
    }

    fn grants_gestures(&self, _target: Target, _at: Pos2) -> bool {
        false
    }

    fn takes_focus(&self, _target: Target, _at: Pos2) -> bool {
        true
    }
}

impl beui::native::Program for Shell {
    fn update(&mut self, context: &Context, rect: Rect) {
        self.compositor.before(context, rect);
        self.place();
        self.route();
        if let Some(clip) = self.copy.take() {
            context.requests().copy(clip);
        }
        self.compositor.after(context);
        self.show_pointer(context);
    }

    fn input(
        &mut self,
        _window: beui::WindowId,
        input: &Input,
        _scale: f32,
        time: Option<Instant>,
    ) -> bool {
        if matches!(input, Input::Focus(true)) {
            self.compositor.windows().refocused();
        }
        self.input
            .push((input.clone(), time.unwrap_or_else(Instant::now)));
        true
    }

    fn file_drag(&mut self, _window: beui::WindowId, drag: &FileDrag) -> bool {
        self.files.push(drag.clone());
        true
    }
}

impl Shell {
    fn place(&mut self) {
        let windows = self.compositor.windows();
        let mut below = BAR.max.y;
        let mut shown = Vec::new();
        for info in windows.list().get_untracked() {
            let area = info.fullscreen.unwrap_or_else(|| {
                let area = Rect::from_min_size(pos2(0.0, below), SHOWN);
                below = area.max.y;
                area
            });
            let placed = self.placed.get(&info.id).copied();
            let placed = placed.unwrap_or(Some(Placed::upright(area)));
            windows.place(info.id, placed);
            if placed.is_some() {
                shown.push((info.id, windows.raised(info.id)));
            }
        }
        let before = std::mem::replace(&mut self.shown, shown);
        for (id, _) in &before {
            if !self.shown.iter().any(|(shown, _)| shown == id) {
                self.router.forget(Target::Window(*id));
            }
        }
        if self.compositor.locked() {
            return;
        }
        let raised = self.shown.iter().filter(|shown| !before.contains(shown));
        if let Some((id, _)) = raised.last() {
            self.focus(Target::Window(*id));
        }
    }

    fn hits(&self) -> Hits {
        let windows = self.compositor.windows();
        let own = |id: &WindowId| {
            let size = windows.rect(*id).expect("a shown window is placed").size();
            Rect::from_min_size(Pos2::ZERO, size)
        };
        let popups = self.shown.iter().filter_map(|(id, _)| {
            let picture = windows.picture(*id)?;
            let areas = picture.surfaces().filter(|surface| surface.popup);
            Some(areas.map(|surface| (*id, surface.rect)).collect::<Vec<_>>())
        });
        Hits {
            locked: self.compositor.locked(),
            areas: (popups.flatten())
                .chain(self.shown.iter().rev().map(|(id, _)| (*id, own(id))))
                .collect(),
            windows,
        }
    }

    fn route(&mut self) {
        let hits = self.hits();
        let mut delivered: Vec<Delivery> = Vec::new();
        for (input, time) in std::mem::take(&mut self.input) {
            let at = position(&input);
            let mut routed = self.router.route(&hits, input);
            if let [
                Routed::Input {
                    target: Target::Shell,
                    input: Input::Key(stroke),
                },
            ] = routed.as_slice()
                && stroke.pressed
                && let Some(focused @ Target::Window(_)) = self.router.focused()
            {
                self.switched += 1;
                routed = vec![Routed::Input {
                    target: focused,
                    input: Input::InterceptedKey {
                        key: stroke.key.expect("a chord names its key"),
                        pressed: true,
                        repeat: false,
                    },
                }];
            }
            for routed in routed {
                let Routed::Input {
                    target: Target::Window(id),
                    input,
                } = routed
                else {
                    continue;
                };
                // A window a press holds while the pointer is over another hears which.
                let over = at.and_then(|at| match hits.hit(at)? {
                    Target::Window(over) if over != id => Some(over),
                    _ => None,
                });
                delivered.push((id, over, (input, time)));
            }
        }
        self.deliver(delivered);
        self.drag_files();
    }

    /// Tells the window under the pointer what the files carried from outside do over it.
    fn drag_files(&mut self) {
        let windows = self.compositor.windows();
        let drags = std::mem::take(&mut self.files);
        self.carrying |= drags.contains(&FileDrag::Hovered);
        let over = match self.router.hovered() {
            Some(Target::Window(id)) if self.carrying => Some(id),
            _ => None,
        };
        let was = std::mem::replace(&mut self.files_over, over);
        if was != over {
            if let Some(was) = was {
                windows.drag_files(was, vec![FileDrag::Cancelled]);
            }
            if let Some(over) = over {
                windows.drag_files(over, vec![FileDrag::Hovered]);
            }
        }
        let ended: Vec<FileDrag> = drags
            .into_iter()
            .filter(|drag| *drag != FileDrag::Hovered)
            .collect();
        if !ended.is_empty() {
            self.carrying = false;
            if let Some(over) = self.files_over.take() {
                windows.drag_files(over, ended);
            }
        }
    }

    /// Hands each window each run of what is for it, in order.
    fn deliver(&mut self, delivered: Vec<Delivery>) {
        let windows = self.compositor.windows();
        for run in delivered.chunk_by(|left, right| (left.0, left.1) == (right.0, right.1)) {
            let (id, over, _) = run[0];
            windows.deliver(id, run.iter().map(|(_, _, input)| input.clone()), over);
        }
    }

    fn focus(&mut self, target: Target) {
        let now = Instant::now();
        let routed = self.router.focus(Some(target));
        let delivered = routed.into_iter().filter_map(|routed| match routed {
            Routed::Input {
                target: Target::Window(id),
                input,
            } => Some((id, None, (input, now))),
            _ => None,
        });
        self.deliver(delivered.collect());
    }

    /// The cursor and the lock of the window the pointer is on.
    fn show_pointer(&mut self, context: &Context) {
        let windows = self.compositor.windows();
        if let Some(Target::Window(_)) = self.router.hovered() {
            context.cursor().set_icon(windows.cursor().get_untracked());
            context
                .cursor()
                .set_image(windows.cursor_image().get_untracked());
        }
        let locked = windows.list().get_untracked().into_iter().find(|info| {
            info.pointer == Some(crate::HeldPointer::Locked)
                && self.router.focused() == Some(Target::Window(info.id))
        });
        match &locked {
            Some(info) => drop(self.router.lock(Target::Window(info.id))),
            None => drop(self.router.unlock()),
        }
        context.cursor().set_locked(locked.is_some());
    }
}

/// Where the mouse or pen is, whose presses hear which window they are over (`Delivery`).
fn position(input: &Input) -> Option<Pos2> {
    match input {
        Input::PointerMoved(at)
        | Input::PointerButton { pos: at, .. }
        | Input::Pen { pos: at, .. }
        | Input::Touch { pos: at, .. } => Some(*at),
        _ => None,
    }
}

struct Harness {
    stepped: Stepped<Shell>,
    client: TestClient,
    output: Option<FrameOutput>,
}

impl Harness {
    fn new() -> Self {
        Self::started(None)
    }

    fn with_gpu() -> (Self, wgpu::Device, wgpu::Queue) {
        let (device, queue) = crate::test_client::vulkan_device();
        let harness = Self::started(Some((device.clone(), queue.clone())));
        (harness, device, queue)
    }

    fn started(gpu: Option<(wgpu::Device, wgpu::Queue)>) -> Self {
        let mut document = Document::new();
        let windows = enter(&mut document, Windows::new);
        let server = Server::headless().expect("a headless display starts");
        let mut compositor = Compositor::new(server, windows);
        if let Some((device, queue)) = gpu {
            compositor.start(
                device,
                queue,
                wgpu::TextureFormat::Bgra8Unorm,
                Waker::new(|| {}),
            );
        }
        let client = TestClient::connect(compositor.server());
        let mut router = Router::new(Target::Shell);
        router.intercept(vec![KeyChord::new(Key::Tab, beui::Modifiers::ALT)]);
        let shell = Shell {
            compositor,
            _document: document,
            copy: None,
            files: Vec::new(),
            carrying: false,
            files_over: None,
            input: Vec::new(),
            router,
            shown: Vec::new(),
            placed: HashMap::new(),
            switched: 0,
        };
        let screen = WindowSize {
            size: SCREEN,
            scale: 1.0,
        };
        Self {
            stepped: Stepped::new(beui_host::native::context(), shell, screen, None),
            client,
            output: None,
        }
    }

    /// Shows `id` as `placed` says from now on, rather than where the shell stacks it.
    fn place(&mut self, id: WindowId, placed: Option<Placed>) {
        self.stepped.program_mut().placed.insert(id, placed);
        self.settle();
    }

    /// The windows shown are drawn, and what the frame drew with is let go of.
    fn paint(&mut self) {
        let windows = self.compositor().windows();
        for (id, _) in &self.stepped.program_mut().shown {
            if let Some(picture) = windows.picture(*id) {
                picture.painted();
            }
        }
    }

    fn compositor(&mut self) -> &mut Compositor {
        &mut self.stepped.program_mut().compositor
    }

    fn context(&self) -> &Context {
        self.stepped.context()
    }

    fn frame(&mut self, inputs: Vec<Input>) {
        self.client.flush();
        if !inputs.is_empty() {
            self.compositor().used();
        }
        self.output = Some(self.stepped.frame(inputs));
        self.client.receive();
    }

    fn frame_at(&mut self, at: std::time::Instant) {
        let next = self.context().clock().now() + beui_host::native::testing::FRAME_INTERVAL;
        self.context().clock().advance(at - next);
        self.frame(Vec::new());
    }

    fn lock(&mut self, locked: bool) {
        self.compositor().set_locked(locked);
        if locked {
            self.stepped.program_mut().focus(Target::Shell);
        }
        self.settle();
    }

    fn attach_touchscreen(&mut self, attached: bool) {
        self.context().set_touchscreen_attached(attached);
        self.settle();
    }

    fn settle(&mut self) {
        for _ in 0..3 {
            self.frame(Vec::new());
        }
    }

    fn open(&mut self) -> (TestWindow, WindowId) {
        let window = self.client.toplevel();
        self.settle();
        let id = *self
            .compositor()
            .server()
            .state
            .windows()
            .last()
            .expect("the toplevel opened a window");
        let serial = self
            .client
            .received
            .configured
            .take()
            .expect("the window was configured");
        window.xdg_surface.ack_configure(serial);
        let (width, height) = match self.client.received.size {
            Some((width, height)) if width > 0 && height > 0 => (width, height),
            _ => (300, 200),
        };
        self.client.attach_unsent(&window, width, height);
        self.settle();
        (window, id)
    }

    fn window(&mut self, id: WindowId) -> Rect {
        let windows = self.compositor().windows();
        windows.rect(id).expect("the window is shown")
    }

    fn acknowledge(&mut self, window: &TestWindow) {
        if let Some(serial) = self.client.received.configured.take() {
            window.xdg_surface.ack_configure(serial);
        }
        self.settle();
    }

    fn click(&mut self, id: WindowId) {
        let center = self.window(id).center();
        self.click_at(center);
    }

    fn click_ui(&mut self) {
        self.click_at(BAR.center());
    }

    fn click_at(&mut self, center: Pos2) {
        self.frame(vec![
            Input::PointerMoved(center),
            Input::PointerButton {
                pos: center,
                button: PointerButton::Primary,
                pressed: true,
            },
            Input::PointerButton {
                pos: center,
                button: PointerButton::Primary,
                pressed: false,
            },
        ]);
        self.settle();
    }

    /// The host took `key` for itself while `id` had the keyboard.
    fn take_key(&mut self, id: WindowId, key: Key) {
        let taken = Input::InterceptedKey {
            key,
            pressed: true,
            repeat: false,
        };
        let windows = self.compositor().windows();
        windows.deliver(id, [(taken, Instant::now())], None);
    }

    fn key(&mut self, code: u32) {
        self.frame(vec![physical(code, true), physical(code, false)]);
        self.settle();
    }

    fn responding(&mut self, id: WindowId) -> bool {
        self.compositor()
            .windows()
            .list()
            .get_untracked()
            .iter()
            .find(|info| info.id == id)
            .expect("the window is listed")
            .responding
    }
}

fn flip(seconds: u64) -> crate::presentation::Presented {
    crate::presentation::Presented {
        time: std::time::Duration::from_secs(seconds),
        refresh: std::time::Duration::from_nanos(16_666_667),
        sequence: seconds,
        vsync: true,
        hardware_clock: true,
    }
}

const KEY_LEFTALT: u32 = 56;
const KEY_TAB: u32 = 15;

fn stroke(key: Option<Key>, code: u32, pressed: bool) -> Input {
    Input::Key(Keystroke {
        key,
        pressed,
        repeat: false,
        evdev: Some(code),
        text: None,
    })
}

fn physical(code: u32, pressed: bool) -> Input {
    stroke(None, code, pressed)
}

fn finger(finger: u64, phase: beui::TouchPhase, pos: Pos2) -> Input {
    Input::Touch {
        id: beui::TouchId { device: 0, finger },
        phase,
        pos,
        force: None,
    }
}

fn outside() -> Pos2 {
    pos2(-10.0, -10.0)
}

fn monitors(rects: &[Rect]) -> Vec<Monitor> {
    rects
        .iter()
        .enumerate()
        .map(|(index, rect)| Monitor {
            id: format!("monitor {index}"),
            name: format!("Monitor {index}"),
            rect: *rect,
            scale: 1.0,
        })
        .collect()
}

fn copy_in_the_host(harness: &mut Harness, text: &str) {
    harness.stepped.program_mut().copy = Some(be_lib_window_system::clip::Clip::text(text));
    harness.frame(Vec::new());
}

fn paste_in_x11(harness: &mut Harness, target: SelectionTarget, mime_type: &str) -> String {
    let (read, write) = rustix::pipe::pipe().expect("a pipe opens");
    harness
        .compositor()
        .server
        .state
        .x11_paste(target, mime_type.to_owned(), write);
    harness.settle();
    crate::selection::client::answer(read)
}

fn copy_in_x11(harness: &mut Harness, target: SelectionTarget, mime_types: &[&str]) {
    let mime_types = mime_types.iter().map(|mime| (*mime).to_owned()).collect();
    harness
        .compositor()
        .server
        .state
        .x11_selected(target, mime_types);
}

fn answer_x11(harness: &mut Harness, text: &str) -> (SelectionTarget, String) {
    let (target, mime_type, fd) = harness
        .compositor()
        .server
        .state
        .xwayland
        .asked
        .pop()
        .expect("X11 is asked for its selection");
    std::io::Write::write_all(&mut std::fs::File::from(fd), text.as_bytes())
        .expect("the answer is written");
    (target, mime_type)
}
