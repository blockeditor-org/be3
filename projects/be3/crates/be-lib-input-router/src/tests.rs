use be_lib_geometry::{Rect, pos2};
use be_lib_ui_types::input::{Keystroke, TouchpadGesture};

use super::*;

/// Surfaces as rects in z-order (bottom first), each placed by another, granting its placer
/// gestures over `gestures`.
#[derive(Default)]
struct Rects {
    surfaces: Vec<Surface>,
    /// Where a press pans the camera rather than pressing anything.
    pans: Option<Rect>,
}

struct Surface {
    id: u32,
    rect: Rect,
    placer: Option<u32>,
    gestures: Option<Rect>,
    /// Where it claims presses while these modifiers are held (`HitTest::claims`).
    claims: Option<(Modifiers, Rect)>,
    focus: bool,
    captures: bool,
    /// Whether a drag on it keeps its finger (`HitTest::keeps_finger`).
    keeps_finger: bool,
    /// Its own units a window point covers (`HitTest::scale`).
    scale: f32,
}

impl Rects {
    fn with(mut self, id: u32, rect: Rect, placer: Option<u32>) -> Self {
        self.surfaces.push(Surface {
            id,
            rect,
            placer,
            gestures: None,
            claims: None,
            focus: true,
            captures: false,
            keeps_finger: false,
            scale: 1.0,
        });
        self
    }

    fn get(&self, id: u32) -> Option<&Surface> {
        self.surfaces.iter().find(|surface| surface.id == id)
    }

    fn last(&mut self) -> &mut Surface {
        self.surfaces.last_mut().expect("a surface")
    }
}

impl HitTest for Rects {
    type Target = u32;

    fn hit(&self, at: Pos2) -> Option<u32> {
        for surface in self.surfaces.iter().rev() {
            if surface.rect.contains(at) {
                return Some(surface.id);
            }
            if surface.captures {
                return surface.placer;
            }
        }
        None
    }

    fn local(&self, target: u32, at: Pos2) -> Option<Pos2> {
        let rect = self.get(target)?.rect;
        Some(pos2(at.x - rect.min.x, at.y - rect.min.y))
    }

    fn placer(&self, target: u32) -> Option<u32> {
        self.get(target)?.placer
    }

    fn grants_gestures(&self, target: u32, at: Pos2) -> bool {
        self.get(target)
            .and_then(|surface| surface.gestures)
            .is_some_and(|area| area.contains(at))
    }

    fn claims(&self, target: u32, at: Pos2, held: Modifiers, _button: PointerButton) -> bool {
        self.get(target)
            .and_then(|surface| surface.claims)
            .is_some_and(|(modifiers, area)| held.holds(modifiers) && area.contains(at))
    }

    fn keeps_finger(&self, target: u32) -> bool {
        self.get(target).is_some_and(|surface| surface.keeps_finger)
    }

    fn takes_focus(&self, target: u32, _at: Pos2, _focused: Option<u32>) -> bool {
        self.get(target).is_some_and(|surface| surface.focus)
    }

    fn pans(&self, at: Pos2) -> bool {
        self.pans.is_some_and(|area| area.contains(at))
    }

    fn scale(&self, target: u32) -> f32 {
        self.get(target).map_or(1.0, |surface| surface.scale)
    }
}

const ROOT: u32 = 0;
const CANVAS: u32 = 1;
const EDITOR: u32 = 2;

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::from_min_max(pos2(x, y), pos2(x + width, y + height))
}

/// The compositor's surface under a canvas it places, with an editor the canvas places on it.
fn canvas_with_editor() -> Rects {
    Rects::default()
        .with(ROOT, rect(0.0, 0.0, 1000.0, 1000.0), None)
        .with(CANVAS, rect(100.0, 100.0, 600.0, 600.0), Some(ROOT))
        .with(EDITOR, rect(200.0, 200.0, 200.0, 200.0), Some(CANVAS))
}

fn press(x: f32, y: f32, pressed: bool) -> Input {
    button(PointerButton::Primary, x, y, pressed)
}

fn button(button: PointerButton, x: f32, y: f32, pressed: bool) -> Input {
    Input::PointerButton {
        pos: pos2(x, y),
        button,
        pressed,
    }
}

fn touch(finger: u64, phase: TouchPhase, x: f32, y: f32) -> Input {
    Input::Touch {
        id: TouchId { device: 0, finger },
        phase,
        pos: pos2(x, y),
        force: None,
    }
}

fn key(key: Key, pressed: bool) -> Input {
    Input::Key(Keystroke {
        key: Some(key),
        pressed,
        repeat: false,
        evdev: None,
        text: None,
    })
}

fn targets(routed: &[Routed<u32>]) -> Vec<u32> {
    routed
        .iter()
        .map(|routed| match routed {
            Routed::Input { target, .. } | Routed::Drag { target, .. } => *target,
        })
        .collect()
}

fn inputs_for(routed: &[Routed<u32>], to: u32) -> Vec<Input> {
    routed
        .iter()
        .filter_map(|routed| match routed {
            Routed::Input { target, input } if *target == to => Some(input.clone()),
            _ => None,
        })
        .collect()
}

mod a_carry_put_down_leaves_what_it_was_over;
mod a_desktop_windows_second_button_goes_to_it_while_the_first_holds_it;
mod a_drag_goes_over_the_surfaces_under_the_pointer_and_drops_on_the_one_under_the_release;
mod a_finger_carries_on_its_own_while_another_lands;
mod a_finger_held_still_taps_a_surface_that_moves_under_it;
mod a_finger_landing_beside_a_drag_that_keeps_its_own_goes_nowhere;
mod a_finger_landing_for_a_pinch_its_placer_claims_takes_the_earlier_fingers_with_it;
mod a_finger_left_from_beside_a_drag_joins_no_later_gesture;
mod a_finger_or_pen_handed_to_the_placer_goes_on_there_from_where_it_went_down;
mod a_forgotten_surface_holds_nothing_and_hears_nothing;
mod a_gesture_ends_once_another_surface_opens_over_the_one_it_began_on;
mod a_gesture_latched_to_a_surface_that_went_goes_where_the_pointer_is;
mod a_held_gesture_that_never_ends_lets_go_once_the_pointer_moves_or_leaves;
mod a_held_press_handed_to_the_placer_ends_cancelled_in_the_editor;
mod a_keys_release_goes_where_its_press_went_wherever_the_focus_moved;
mod a_middle_press_is_not_handed_to_the_placer;
mod a_middle_press_that_pans_goes_to_no_surface_even_one_the_mouse_holds;
mod a_pen_carries_until_it_lifts;
mod a_pen_down_holds_its_surface_until_it_lifts;
mod a_press_captures_the_pointer_for_its_surface_until_every_button_lifts;
mod a_press_focuses_its_surface_unless_it_never_takes_the_focus;
mod a_press_its_placer_claims_with_super_held_goes_to_the_placer_with_super;
mod a_press_outside_a_surface_that_captures_presses_goes_to_its_placer;
mod a_programs_pen_and_the_mouse_each_hold_the_surface_they_pressed;
mod a_release_after_the_window_lost_the_keyboard_goes_nowhere;
mod a_repeat_and_the_release_of_a_held_key_go_where_its_press_went;
mod a_scroll_and_a_touchpad_gesture_stay_with_the_surface_they_began_on;
mod a_scroll_begun_where_a_camera_claims_it_stays_with_the_camera;
mod a_scroll_reaches_a_zoomed_surface_in_its_own_pixels;
mod a_second_press_its_placer_claims_with_super_held_goes_to_the_placer_with_super;
mod a_surface_given_the_keyboard_hears_the_modifiers_held;
mod a_surface_holding_a_press_hears_the_modifiers_change_at_once;
mod a_surface_shut_out_after_it_heard_the_mouse_still_hears_it_left;
mod a_surface_that_comes_or_goes_under_a_resting_mouse_hears_it;
mod a_surface_that_lost_the_keyboard_with_ctrl_held_hears_it_let_go_before_its_next_press;
mod a_surface_without_the_keyboard_hears_the_modifiers_held_before_a_press_or_a_wheel;
mod a_wheel_over_an_editor_goes_to_the_outermost_camera_it_grants_the_gesture;
mod a_window_that_never_takes_the_focus_leaves_it_with_the_window_that_had_it;
mod an_anchored_view_takes_presses_on_it_and_its_apps_view_those_beside_it;
mod an_apps_view_hears_the_pointer_leave_once_no_press_holds_it;
mod cancelled_pointers_end_the_press_the_pen_the_fingers_and_a_carry;
mod escape_puts_a_carry_down_and_reaches_nothing_else;
mod hover_follows_the_surface_under_the_pointer;
mod keys_go_to_the_focus_and_the_compositors_chords_go_to_it_first;
mod only_the_focused_surface_holds_the_pointer_lock_and_loses_it_with_the_focus;
mod the_on_screen_keyboard_takes_presses_while_keys_stay_with_the_focused_field;
mod two_fingers_on_one_editor_stay_with_it;
mod what_a_press_reaches_is_read_without_routing_it;
mod what_a_surface_holds_ends_once_another_opens_over_it;
mod what_comes_from_outside_is_carried_with_no_press_until_it_is_let_go_of;
mod what_is_carried_goes_on_as_the_surface_it_came_from_goes;
mod what_is_given_the_keyboard_hears_whether_a_key_or_a_press_did_it;
mod what_is_under_a_resting_mouse_is_left_alone_while_it_presses_or_a_finger_came_since;
mod where_a_pen_is_predicted_to_go_is_no_mouse_that_rests;
