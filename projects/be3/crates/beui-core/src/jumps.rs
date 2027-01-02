//! The scrolls that went somewhere someone asked to see: the offset is there at once, and for a moment
//! the picture of what was shown moves out as what is shown moves in (`beui_types::Jump`). Nothing is
//! laid out for it.

use std::rc::Rc;
use std::time::Instant;

use be_lib_stable_hash::HashMap;
use beui_types::{JUMP_LEAST, Jump, JumpFrame, NodeId, Vec2};

use crate::base::offset::OffsetNode;
use crate::display::Display;
use crate::document::Document;
use crate::sight::CULLING_MARGIN;

#[derive(Default)]
pub(crate) struct Jumps {
    /// The offset each scroll that was asked to go somewhere since the last painting was at.
    asked: HashMap<NodeId, f32>,
    running: HashMap<NodeId, Running>,
}

struct Running {
    jump: Jump,
    began: Instant,
    /// What the scroll held, whole, and where it lay in the scroll.
    picture: Rc<Display>,
    at: Vec2,
    /// The offset it went to, as the content is now.
    to: f32,
    /// How far apart the two pictures may be with nothing blank between them.
    reach: f32,
    shows: Option<JumpFrame>,
}

/// What a scroll on its way shows besides its content.
pub(crate) struct Shows<'a> {
    pub picture: &'a Rc<Display>,
    /// Where the picture is drawn.
    pub at: Vec2,
    pub frame: JumpFrame,
    pub fades: bool,
}

impl Jumps {
    pub(crate) fn forget(&mut self, scroll: NodeId) {
        self.asked.remove(&scroll);
        self.running.remove(&scroll);
    }

    pub(crate) fn any(&self) -> bool {
        !self.running.is_empty()
    }

    /// What `scroll`, now at `offset`, shows if it is on its way. Whatever moved it since it went
    /// there takes the picture along.
    pub(crate) fn of(&self, scroll: NodeId, offset: f32) -> Option<Shows<'_>> {
        let running = self.running.get(&scroll)?;
        let shown = running.shows?;
        let old = shown.old - (offset - running.to);
        let fades = running.jump.fades();
        (fades || (shown.new - old).abs() <= running.reach).then_some(Shows {
            picture: &running.picture,
            at: running.at,
            frame: JumpFrame { old, ..shown },
            fades,
        })
    }

    /// What was laid out above what `scroll` shows moved its offset `by`.
    pub(crate) fn push(&mut self, scroll: NodeId, by: f32) {
        if let Some(from) = self.asked.get_mut(&scroll) {
            *from += by;
        }
        if let Some(running) = self.running.get_mut(&scroll) {
            running.to += by;
        }
    }
}

impl Document {
    /// `scroll`, at the offset `from`, is asked to go somewhere: once laid out there, it shows how it
    /// went, unless it is to keep up with a hand.
    pub(crate) fn ask_jump(&mut self, scroll: NodeId, from: f32) {
        if self.preferences().motion().animates() && !self.input.held {
            self.jumps.asked.entry(scroll).or_insert(from);
        }
    }

    /// Starts the jumps asked for, now that it is known where they go, and moves the pictures of
    /// those under way.
    pub(crate) fn step_jumps(&mut self) {
        let now = self.now();
        let asked = std::mem::take(&mut self.jumps.asked);
        for (scroll, from) in asked {
            self.start_jump(scroll, from, now);
        }
        let animates = self.preferences().motion().animates();
        let arena = &mut self.arena;
        self.jumps.running.retain(|scroll, running| {
            let elapsed = now.saturating_duration_since(running.began);
            running.shows = running.jump.at(elapsed).filter(|_| animates);
            arena.repaint_node(*scroll);
            running.shows.is_some()
        });
    }

    fn start_jump(&mut self, scroll: NodeId, from: f32, now: Instant) {
        let Some(node) = self.arena.made_as::<OffsetNode>(scroll) else {
            return;
        };
        let node = self.arena.get_as::<OffsetNode>(node);
        let (Some(position), Some(child)) = (node.position, node.child) else {
            return;
        };
        let to = position.clamped();
        if (to - from).abs() < JUMP_LEAST {
            return;
        }
        // One under way is at its place, which this one goes on from.
        let interrupts = self.jumps.running.remove(&scroll).is_some();
        let painted = self.paint_cache.borrow().picture_of(child);
        // What opens goes to its place, never drawn before. Drawn only as far as it showed on its way
        // there, it would be cut off at its place: the second of two so close is there at once.
        let Some((picture, at, whole)) = painted.filter(|(_, _, whole)| *whole || !interrupts)
        else {
            return;
        };
        let beyond = if whole { CULLING_MARGIN } else { 0.0 };
        self.jumps.running.insert(
            scroll,
            Running {
                jump: Jump::new(to - from, position.viewport, beyond),
                began: now,
                picture,
                at: at + node.drawn.get(),
                to,
                reach: position.viewport + beyond,
                shows: None,
            },
        );
    }
}
