//! Giving the displays to another terminal and taking them back, displays plugged in and out, and
//! ones that fail to show a frame.

use super::*;

/// How far a display that failed to show a frame was helped, until it shows one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Failing {
    /// It was set up again.
    Rebuilt,
    /// It failed after that too, so it stays dark until it is plugged in again or the session
    /// takes the displays back.
    Stalled,
}

impl Session {
    pub(super) fn seat_event(&mut self, event: SessionEvent) {
        match event {
            SessionEvent::PauseSession => self.leave(),
            SessionEvent::ActivateSession => self.take_back(),
        }
    }

    fn leave(&mut self) {
        if !std::mem::replace(&mut self.active, false) {
            return;
        }
        self.hardware.leave();
        // What is held now is let go at the other terminal, so no drag goes on without it.
        if std::mem::take(&mut self.fingers_scrolling) {
            self.at_pointer(Input::ScrollEnded);
        }
        let windows: Vec<_> = self.app.windows().iter().map(|window| window.id).collect();
        for window in windows {
            self.send(window, Input::PointersCancelled, 1.0);
        }
        self.stop_repeat();
        self.stop_filter_timer();
        self.escape = Escape::default();
        if let Some(token) = self.escape_timer.take() {
            self.handle.remove(token);
        }
        if let Some(filter) = self.seat.input.filter() {
            filter.borrow_mut().forget_held();
        }
    }

    fn take_back(&mut self) {
        self.active = true;
        self.failing.clear();
        // Let go of while the card is still paused, so that commits nothing: each display is set
        // up again below.
        self.outputs.borrow_mut().outputs.clear();
        for problem in self.hardware.take_back() {
            self.seat.problems.report(problem);
        }
        if let Some(panel) = &mut self.panel {
            panel.take_over();
        }
        // Keys held when the session left were let go there, and their releases never come.
        for input in self.keyboard.release_all() {
            self.typed(input);
        }
        if let Some(mut keyboard) = Keyboard::new(&self.input.keyboard) {
            keyboard.set_layout(self.layout);
            self.keyboard = keyboard;
        }
        self.set_blanked(false);
        // Whoever switched back to this terminal is there.
        self.seat.display.woke();
        self.pacer.ask();
        self.scan();
    }

    /// A display was plugged in or out. One that stalled is tried again.
    pub(super) fn replugged(&mut self) {
        // Taking the displays back looks for what is plugged in.
        if !self.active {
            return;
        }
        for (connector, failing) in std::mem::take(&mut self.failing) {
            if failing == Failing::Stalled {
                self.let_go(connector);
            }
        }
        self.scan();
    }

    pub(super) fn check_failures(&mut self) {
        let failures: Vec<_> = self
            .outputs
            .borrow_mut()
            .outputs
            .iter_mut()
            .filter_map(|output| Some((output.plugged.connector, output.take_failure()?)))
            .collect();
        for (connector, problem) in failures {
            self.failed(connector, problem);
        }
    }

    /// Sets the display up again once, then leaves it dark and tells the person.
    fn failed(&mut self, connector: connector::Handle, problem: String) {
        // A frame that finishes while another terminal has the displays cannot be shown.
        if !self.active {
            return;
        }
        let known = self
            .failing
            .iter_mut()
            .find(|(known, _)| *known == connector);
        let Some((_, failing)) = known else {
            eprintln!("beui: {problem}, so the display is set up again");
            self.failing.push((connector, Failing::Rebuilt));
            self.let_go(connector);
            self.scan();
            return;
        };
        let told = std::mem::replace(failing, Failing::Stalled) == Failing::Stalled;
        let mut outputs = self.outputs.borrow_mut();
        let mut outputs = outputs.outputs.iter_mut();
        if let Some(output) = outputs.find(|output| output.plugged.connector == connector) {
            output.stall();
        }
        if !told {
            self.seat.problems.report(format!(
                "{problem}, even after setting it up again, so it stays dark until you switch \
                 back to this terminal or reconnect it."
            ));
        }
    }

    fn let_go(&mut self, connector: connector::Handle) {
        let outputs = &mut self.outputs.borrow_mut().outputs;
        outputs.retain(|output| output.plugged.connector != connector);
    }
}
