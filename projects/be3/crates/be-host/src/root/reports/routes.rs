use std::collections::BTreeSet;

use be_lib_ui_types::{Key, window::WindowId};
use beui::{Input, PenPhase, PointerButton, TouchPhase};

/// Which of the two hears the window's input.
pub(super) struct Routes {
    pub(super) open: bool,
    /// The host's window that has the keyboard, which the main one starts with.
    pub(super) focused: Option<WindowId>,
    pub(super) modifiers: be_lib_ui_types::Modifiers,
    /// Whether the key that marks is held, so its repeats and release are nobody's.
    marking: bool,
    /// Whether the pointer is the strip's: over it, or pressed there and held.
    pub(super) pointer: bool,
    /// The pointer's buttons that are held.
    buttons: BTreeSet<PointerButton>,
    /// The window the pointer was last in.
    pub(super) pointed: WindowId,
    /// The touches that began in the strip.
    touches: BTreeSet<be_lib_ui_types::TouchId>,
}

/// Who hears an input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum To {
    Root,
    Reports,
    Both,
    /// The one named hears it, and the other that the pointer left.
    Crossed {
        reports: bool,
    },
}

impl Default for Routes {
    fn default() -> Self {
        Self {
            open: false,
            focused: Some(WindowId::MAIN),
            modifiers: Default::default(),
            marking: false,
            pointer: false,
            buttons: BTreeSet::new(),
            pointed: WindowId::MAIN,
            touches: BTreeSet::new(),
        }
    }
}

impl Routes {
    /// The list opens over the host's main window or closes, and nothing that was held in it is
    /// anyone's.
    pub(super) fn open(&mut self, open: bool) {
        *self = Self {
            open,
            focused: self.focused,
            modifiers: self.modifiers,
            pointed: self.pointed,
            ..Self::default()
        };
    }

    /// Who hears `input` in `window`: the main one's top `strip` pixels are be-reports', and all of
    /// it while the list is open. `locked` as the root holds the pointer.
    pub(super) fn route(
        &mut self,
        window: WindowId,
        input: &Input,
        strip: f32,
        locked: bool,
    ) -> To {
        if let Input::PointerMoved(_) | Input::PointerButton { .. } | Input::Pen { .. } = input {
            self.pointed = window;
        }
        match input {
            Input::Focus(focused) => {
                // One window has it before the other says that it lost it, or after.
                if *focused {
                    self.focused = Some(window);
                } else if self.focused == Some(window) {
                    self.focused = None;
                }
                return match self.open && window.is_main() {
                    true => To::Reports,
                    false => To::Root,
                };
            }
            Input::Modifiers(modifiers) => {
                self.modifiers = *modifiers;
                return To::Both;
            }
            _ if !window.is_main() => return To::Root,
            Input::PointersCancelled => {
                self.buttons.clear();
                self.touches.clear();
                return To::Both;
            }
            Input::PointerLeft => return To::Both,
            _ => {}
        }
        if self.open {
            return To::Reports;
        }
        if locked {
            return To::Root;
        }
        let to = |reports| if reports { To::Reports } else { To::Root };
        match input {
            Input::Touch { id, phase, pos, .. } => {
                if let TouchPhase::Start = phase
                    && pos.y < strip
                {
                    self.touches.insert(*id);
                }
                to(match phase {
                    TouchPhase::End | TouchPhase::Cancel => self.touches.remove(id),
                    _ => self.touches.contains(id),
                })
            }
            Input::PointerButton {
                pos,
                button,
                pressed,
            } => {
                let crossed = self.point(pos.y < strip);
                match pressed {
                    true => self.buttons.insert(*button),
                    false => self.buttons.remove(button),
                };
                crossed
            }
            Input::Pen { pos, phase, .. } => {
                let crossed = self.point(pos.y < strip);
                match phase {
                    PenPhase::Down(button) => self.buttons.insert(*button),
                    PenPhase::Up(button) => self.buttons.remove(button),
                    PenPhase::Move | PenPhase::Gone => false,
                };
                crossed
            }
            Input::PointerMoved(pos) | Input::PointerRested(pos) => self.point(pos.y < strip),
            Input::Predicted(_) => to(self.pointer || !self.touches.is_empty()),
            Input::ScrollStarted
            | Input::Scroll { .. }
            | Input::ScrollEnded
            | Input::Zoom(_)
            | Input::Touchpad { .. } => to(self.pointer),
            _ => To::Root,
        }
    }

    /// The pointer is over the strip, or not: nothing changes while a button is held.
    fn point(&mut self, over: bool) -> To {
        if self.buttons.is_empty() && over != self.pointer {
            self.pointer = over;
            return To::Crossed { reports: over };
        }
        match self.pointer {
            true => To::Reports,
            false => To::Root,
        }
    }

    /// Whether `input` is of the key that marks, and whether it marks.
    pub(super) fn marks(&mut self, input: &Input) -> Option<bool> {
        let Input::Key(key) = input else {
            return None;
        };
        if key.key != Some(Key::F12) {
            return None;
        }
        if key.pressed && !key.repeat {
            self.marking = self.modifiers.ctrl && self.modifiers.shift;
            return self.marking.then_some(true);
        }
        let marking = self.marking;
        self.marking &= key.pressed;
        marking.then_some(false)
    }
}
