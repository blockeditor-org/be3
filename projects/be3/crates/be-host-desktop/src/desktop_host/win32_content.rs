//! The pointer on a captured entry (a Windows window or display with its popups), apart from the
//! platform, so the one rule that matters is tested on Linux: focus mode, which foregrounds the
//! real window and locks the cursor to it, starts only from a click on the content. A hover, a
//! press that becomes a drag, a press that began elsewhere (a grab handle, space's chrome) and the
//! shell giving the window the keyboard never start it.

use std::time::Instant;

use beui::{Forwarded, Input, PointerButton, PointerPhase, Pos2, Vec2, WindowId};

use super::win32_map::ContentPress;

/// What a controller's laser does on the content, injected since a laser has no cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Laser {
    Press(PointerButton),
    Release(PointerButton),
    Move,
}

/// What the pointer did on the content, at a point in the content's own points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    /// A click: the only way focus mode starts.
    Click(Pos2),
    Laser(Pos2, Laser),
}

/// What one entry's content was delivered so far.
#[derive(Default)]
pub struct Content {
    catch: beui::Catch,
    press: ContentPress,
    /// The buttons a laser holds on it.
    held: Vec<PointerButton>,
    hovered: bool,
}

impl Content {
    /// Whether the pointer is over it.
    pub fn hovered(&self) -> bool {
        self.hovered
    }

    /// What `input` does. A laser presses only where `takes_lasers` says.
    pub fn heard(
        &mut self,
        input: impl IntoIterator<Item = (Input, Instant)>,
        takes_lasers: impl Fn(Pos2) -> bool,
    ) -> Vec<Act> {
        let caught = self.catch.caught(input, WindowId::MAIN, Vec2::ZERO);
        self.hovered = caught.hovered;
        let mut acts = Vec::new();
        for event in &caught.events {
            let Forwarded::Pointer { event, .. } = event else {
                continue;
            };
            let at = event.pos;
            if event.pointer.is_controller() {
                match event.phase {
                    PointerPhase::Down(button) if takes_lasers(at) => {
                        self.held.push(button);
                        acts.push(Act::Laser(at, Laser::Press(button)));
                    }
                    PointerPhase::Up(button) if self.held.contains(&button) => {
                        self.held.retain(|held| *held != button);
                        acts.push(Act::Laser(at, Laser::Release(button)));
                    }
                    PointerPhase::Move if !self.held.is_empty() => {
                        acts.push(Act::Laser(at, Laser::Move));
                    }
                    PointerPhase::Cancel | PointerPhase::Gone => acts.extend(
                        std::mem::take(&mut self.held)
                            .into_iter()
                            .map(|button| Act::Laser(at, Laser::Release(button))),
                    ),
                    _ => {}
                }
                continue;
            }
            match event.phase {
                PointerPhase::Down(_) => self.press.down(event.pointer, at),
                PointerPhase::Move => self.press.moved(event.pointer, at),
                PointerPhase::Up(_) => {
                    acts.extend(self.press.up(event.pointer, at).map(Act::Click));
                }
                PointerPhase::Cancel | PointerPhase::Gone => self.press.cancel(),
                _ => {}
            }
        }
        acts
    }
}

#[cfg(test)]
mod tests;
