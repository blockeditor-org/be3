//! Moving the selection on the drag board (projects/be3/decisions/beui_drags_are_reachable_places.md): the
//! canvas is a `free` site whose area is its camera's world, unbounded and scrolled by the
//! edge band. The place the board chooses is the world point under the pointer; the move
//! applies it through the canvas's hold, so every view on this device follows it, and shows
//! it to peers as presence. The board's drop commits the hold; a put-down (Escape, a
//! cancelled press, an undo that ended the hold) drops it. Out of the canvas it goes as a
//! copy of it would, and shows at home here meanwhile: the canvas it is dropped on takes
//! them from this one (`CanvasState::take_arrival`).

use be_sdk_beui::LiveExt;
use std::rc::Rc;
use std::time::Duration;

use be_sdk_beui::beui::drag::{self, Carry, EdgeScroller};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{PointerId, PointerPress, Pos2, Rect, Vec2};
use be_type_infinite_canvas::{CanvasEntity, CanvasPoint};
use beui::clipboard::ClipItem;
use uuid::Uuid;

use crate::geometry::{WorldRect, entity_bounds};

use super::layers::layer_label;
use super::state::{CanvasState, Gesture};

/// The selection of one canvas carried mid-move, by its block and where it was grabbed:
/// the grab's offset from the moved item's corner, in window points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CanvasMove {
    block: Uuid,
    grab: Vec2,
}

/// How fast the camera follows a carry held in the edge band, in points a second for each
/// point the pointer is into it.
const EDGE_SPEED: f32 = 12.0;

impl CanvasState {
    /// The carry a drag past the threshold lifts: the move a press on the selection began,
    /// or, from the keyboard, a move of the selection grabbed at the pointer the keyboard
    /// lifts at. The canvas draws what it carries itself.
    pub(crate) fn lift_move(&self, press: PointerPress) -> Option<Carry> {
        if self.previewing() {
            return None;
        }
        if press.pointer == PointerId::Keyboard {
            // Only between gestures, and only a selection something of which can move. The
            // board refuses a lift only while it carries something, so the move begun here is
            // lifted.
            if self.board().carrying()
                || self.focused_editor.get_untracked().is_some()
                || !self.tool.get_untracked().selects()
                || self.gesture.with_untracked(Option::is_some)
                || self.selected_unlocked().is_empty()
            {
                return None;
            }
            self.begin_move(self.world_at(press.pos)?, false);
        }
        let (start, bounds, clip) = self.gesture.with_untracked(|gesture| match gesture {
            Some(Gesture::Move {
                start,
                originals,
                duplicate,
                carried: false,
                ..
            }) => Some((
                *start,
                originals
                    .iter()
                    .map(entity_bounds)
                    .reduce(WorldRect::union)?,
                // Out of the canvas they go as a copy, which may lack some of them.
                self.clip_of_carried(originals, *duplicate).map(|items| {
                    let label = match &originals[..] {
                        [entity] => layer_label(self, entity),
                        several => format!("{} objects", several.len()),
                    };
                    (items, label)
                }),
            )),
            _ => None,
        })?;
        let camera = self.camera()?;
        let grabbed = camera.to_screen(Pos2::new(start.x, start.y));
        let item = camera
            .rect_to_screen(bounds.rect())
            .translate(-grabbed.to_vec2());
        let carry = Carry::new(CanvasMove {
            block: self.block_id(),
            grab: item.min.to_vec2(),
        })
        .item(item)
        .drawn_by_site();
        Some(match clip {
            Some((items, label)) => carry.leaves_as(items, label),
            None => carry,
        })
    }

    /// What `originals` with all they hold are out of the canvas, none if some of it can't be read
    /// here. Copies are not in it yet, and come with what they hold.
    fn clip_of_carried(
        &self,
        originals: &[CanvasEntity],
        duplicate: bool,
    ) -> Option<Vec<ClipItem>> {
        let copied = match duplicate {
            true => originals.to_vec(),
            false => self.entities.leaving(originals),
        };
        match copied.iter().any(CanvasEntity::copies_short) {
            true => None,
            false => self.clip_items(&copied),
        }
    }

    /// The board chose `at` for the carried move, the world point under the pointer, or none
    /// while it is out of the canvas: the items show at home.
    fn carry_over(&self, at: Option<CanvasPoint>) {
        self.update_gesture(|gesture| {
            if let Gesture::Move {
                start,
                current,
                carried,
                ..
            } = gesture
            {
                *current = at.unwrap_or(*start);
                *carried = true;
            }
        });
    }

    /// The board put the carried move down: it goes back. A drop commits before it.
    fn put_move_back(&self) {
        if self.carries() {
            self.begin_gesture(None);
        }
    }

    /// The board dropped the carried move at `at`: written as one step.
    fn drop_move(&self, at: CanvasPoint) {
        self.carry_over(Some(at));
        if let Some(gesture) = self.take_gesture() {
            self.finish_gesture(gesture);
            self.commit_writes();
        }
    }

    /// Whether the gesture is a move the board carries, which only the board ends.
    pub(crate) fn carries(&self) -> bool {
        self.gesture
            .with_untracked(|gesture| matches!(gesture, Some(Gesture::Move { carried: true, .. })))
    }
}

/// Makes the canvas the site its moves land in, and scrolls its camera while a move is held
/// in the edge band. `surface` is the node the pointer moves over.
pub(crate) fn use_move_site(state: CanvasState, surface: NodeRef) {
    let block = state.block_id();
    let site = use_drop_site(
        Func::new(move |carried: CanvasMove| carried.block == block),
        Func::new(move |carried: CanvasMove| {
            let placed = surface
                .try_get()
                .and_then(|node| Some((window_rect(node)?.min, window_scale(node))));
            let Some((origin, scale)) = placed else {
                return drag::floating();
            };
            drag::free(surface, move |rect: Rect| {
                let pointer = origin + rect.min.to_vec2() * scale - carried.grab;
                state.world_at(pointer)
            })
            .unbounded()
            // A keyboard step is the arrows' nudge: a world unit, ten with Shift.
            .stepped(state.scale())
        }),
        // Put down where no camera says where it lands, the move goes back.
        Callback::new(move |(_, at): (CanvasMove, Option<CanvasPoint>)| match at {
            Some(at) => state.drop_move(at),
            None => state.put_move_back(),
        }),
    );
    create_effect_on(
        move || carries_from(block).then(|| site.over.get().flatten()),
        move |over: &Option<Option<CanvasPoint>>, _| {
            untrack(|| match over {
                Some(at) => state.carry_over(*at),
                None => state.put_move_back(),
            });
        },
    );
    edge_scroll(state, surface);
}

/// Whether the board carries a move of the canvas `block`; tracked.
fn carries_from(block: Uuid) -> bool {
    carrying::<CanvasMove>()
        .iter()
        .any(|carried| carried.block == block)
}

/// Pans the camera while a carried move is held in the surface's edge band, choosing again
/// as the world moves under the pointer.
fn edge_scroll(state: CanvasState, surface: NodeRef) {
    let block = state.block_id();
    let ours = move || carries_from(block);
    let board = state.board();
    let speed = StoredCell::new(Vec2::ZERO);
    let ticked = StoredCell::new(now());
    let panning = create_timer(move || {
        let speed = speed.get();
        if speed == Vec2::ZERO {
            return None;
        }
        let elapsed = now().saturating_duration_since(ticked.replace(now()));
        state.editor().pan(-speed * elapsed.as_secs_f32());
        Some(Duration::ZERO)
    });
    let edge = board.register_scroller(EdgeScroller {
        id: 0,
        node: surface,
        edges: Rc::new(move || [[untrack(ours).then_some(0.0); 2]; 2]),
        scroll: Rc::new(move |depth: Option<Vec2>| {
            let now_speed = depth.map_or(Vec2::ZERO, |depth| depth * EDGE_SPEED);
            speed.set(now_speed);
            if now_speed == Vec2::ZERO {
                panning.stop();
            } else if !panning.running() {
                ticked.set(now());
                panning.start(Duration::ZERO);
            }
        }),
    });
    let unregister = Rc::clone(&board);
    on_cleanup(move || unregister.unregister_scroller(edge));
    // The world moved under a still pointer: the place under it is another.
    let camera = state.editor().canvas().signal();
    create_effect_on(
        move || camera.track(),
        move |_, _| {
            if untrack(ours) {
                board.retrack();
            }
        },
    );
}
