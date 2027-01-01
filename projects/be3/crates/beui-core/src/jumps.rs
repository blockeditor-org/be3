//! The scrolls that went somewhere someone asked to see: the offset is there at once, and for a moment
//! the picture of what was shown moves out as what is shown moves in (`beui_types::Jump`). Nothing is
//! laid out for it.

use std::rc::Rc;
use std::time::Instant;

use be_lib_stable_hash::HashMap;
use beui_types::{JUMP_SETTLES, Jump, JumpFrame, KeepsUp, NodeId};

use crate::base::offset::OffsetNode;
use crate::display::Display;
use crate::document::Document;

/// How many pictures may be in one another where jumps come one on the other.
const DEEPEST: u8 = 3;
/// How near the place someone asked to see is there.
const THERE: f32 = 0.5;

#[derive(Default)]
pub(crate) struct Jumps {
    /// The offset each scroll that was asked to go somewhere since the last painting was at.
    asked: HashMap<NodeId, f32>,
    running: HashMap<NodeId, Running>,
}

struct Running {
    jump: Jump,
    began: Instant,
    picture: Rc<Display>,
    /// How many pictures are in the picture.
    depth: u8,
    /// The offset that what the picture shows was at, as the content is now.
    from: f32,
    /// How far a finger or a wheel moved the scroll meanwhile, which takes the picture along.
    carried: f32,
    shows: Option<JumpFrame>,
}

impl Jumps {
    pub(crate) fn forget(&mut self, scroll: NodeId) {
        self.asked.remove(&scroll);
        self.running.remove(&scroll);
    }

    pub(crate) fn any(&self) -> bool {
        !self.running.is_empty()
    }

    /// What `scroll` shows besides its content, if it is on its way: the picture of what it showed,
    /// and where that and the content are.
    pub(crate) fn of(&self, scroll: NodeId) -> Option<(&Rc<Display>, JumpFrame, bool)> {
        let running = self.running.get(&scroll)?;
        let shows = running.shows?;
        let shows = JumpFrame {
            old: shows.old - running.carried,
            ..shows
        };
        Some((&running.picture, shows, running.jump.fades()))
    }

    /// What was laid out above what `scroll` shows moved its offset `by`.
    pub(crate) fn push(&mut self, scroll: NodeId, by: f32) {
        if let Some(from) = self.asked.get_mut(&scroll) {
            *from += by;
        }
        if let Some(running) = self.running.get_mut(&scroll) {
            running.from += by;
        }
    }

    /// A finger, a wheel or a fling moved `scroll` `by`.
    pub(crate) fn carry(&mut self, scroll: NodeId, by: f32) {
        self.push(scroll, by);
        if let Some(running) = self.running.get_mut(&scroll) {
            running.carried += by;
        }
    }
}

impl Document {
    /// `scroll`, at the offset `from`, is asked to go somewhere: once laid out there, it shows how it
    /// went, unless it keeps up with a hand.
    pub(crate) fn ask_jump(&mut self, scroll: NodeId, from: f32) {
        if !self.preferences().motion().animates() || self.keeps_up(scroll) {
            return;
        }
        self.jumps.asked.entry(scroll).or_insert(from);
    }

    fn keeps_up(&self, scroll: NodeId) -> bool {
        match self.input.keeps_up {
            KeepsUp::No => false,
            KeepsUp::Held => true,
            KeepsUp::Typing => (self.input.focused)
                .is_some_and(|focused| self.is_within(focused, scroll)),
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
        let settled = |since: Instant| now.saturating_duration_since(since) >= JUMP_SETTLES;
        let Some(position) = node.position.filter(|_| node.shown.is_some_and(settled)) else {
            return;
        };
        let to = node.offset.clamp(0.0, position.max_offset());
        let held = self.jumps.running.remove(&scroll);
        let started = match held {
            Some(held) if !settled(held.began) => held,
            held => {
                if (to - from).abs() < THERE {
                    self.jumps.running.extend(held.map(|held| (scroll, held)));
                    return;
                }
                let Some((shown, _)) = self.paint_cache.borrow().painting_of(scroll) else {
                    return;
                };
                let (picture, depth, off) = match &held {
                    Some(held) => {
                        let off = held.shows.filter(|_| !held.jump.fades());
                        let (picture, depth) = match held.depth < DEEPEST {
                            true => (shown, held.depth + 1),
                            false => (Rc::clone(&held.picture), held.depth),
                        };
                        (picture, depth, off.map_or(0.0, |shows| shows.new))
                    }
                    None => (shown, 0, 0.0),
                };
                Running {
                    jump: Jump::new(0.0, position.viewport),
                    began: now,
                    picture,
                    depth,
                    from: from - off,
                    carried: 0.0,
                    shows: None,
                }
            }
        };
        let jump = Jump::new(to - started.from, position.viewport);
        self.jumps.running.insert(scroll, Running { jump, ..started });
    }
}
