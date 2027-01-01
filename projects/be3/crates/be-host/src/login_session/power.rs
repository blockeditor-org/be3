use be_sdk_api::{EndingAnswer, PowerAction, PowerAvailability, SessionEnd};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LogindCall {
    Suspend,
    Reboot,
    PowerOff,
}

impl LogindCall {
    pub(crate) fn method(self) -> &'static str {
        match self {
            Self::Suspend => "Suspend",
            Self::Reboot => "Reboot",
            Self::PowerOff => "PowerOff",
        }
    }

    fn doing(self) -> &'static str {
        match self {
            Self::Suspend => "suspend",
            Self::Reboot => "restart",
            Self::PowerOff => "power off",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct LogindAbilities {
    pub(crate) suspend: bool,
    pub(crate) reboot: bool,
    pub(crate) power_off: bool,
}

pub(crate) trait SessionControl {
    fn call(&mut self, call: LogindCall);
    fn windows(&self) -> usize;
    fn close_windows(&mut self);
    fn exit(&mut self);
    fn report(&mut self, problem: String);
}

#[derive(Clone, Copy, Debug)]
struct Ending {
    end: SessionEnd,
    asked: bool,
    forced: bool,
    /// Whether the programs have gone and the window was asked to close, which the person may
    /// still be asked about (what is not saved yet).
    leaving: bool,
    called: bool,
    /// Whether logind agreed to what it was asked.
    agreed: bool,
}

impl Ending {
    /// What logind is asked for, once nothing holds the session open.
    fn call(&self) -> Option<LogindCall> {
        match self.end {
            SessionEnd::Restart => Some(LogindCall::Reboot),
            SessionEnd::PowerOff => Some(LogindCall::PowerOff),
            SessionEnd::LogOut | SessionEnd::Close => None,
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Power {
    abilities: LogindAbilities,
    logged_in: bool,
    ending: Option<Ending>,
    /// Whether the system stops be-host (`RootShell::stopped`), which may be stopping the session's
    /// programs too: the session ends whatever the person says.
    stopped: bool,
}

impl Power {
    pub(crate) fn availability(&self) -> PowerAvailability {
        let idle = !self.stopped && self.ending.is_none();
        PowerAvailability {
            lock: false,
            suspend: idle && self.abilities.suspend,
            restart: idle && self.abilities.reboot,
            power_off: idle && self.abilities.power_off,
            log_out: idle && self.logged_in,
            session: self.logged_in,
            ending: match self.ending {
                Some(ending) => Some(ending.end),
                None => self.stopped.then(|| self.closes()),
            },
            too_late: self.stopped || self.ending.is_some_and(|ending| ending.called),
        }
    }

    pub(crate) fn set_abilities(&mut self, abilities: LogindAbilities) {
        self.abilities = abilities;
    }

    pub(crate) fn log_in(&mut self) {
        self.logged_in = true;
    }

    pub(crate) fn request(&mut self, action: PowerAction, control: &mut impl SessionControl) {
        if !self.availability().allows(action) {
            return;
        }
        let end = match action {
            PowerAction::Lock => return,
            PowerAction::Suspend => {
                control.call(LogindCall::Suspend);
                return;
            }
            PowerAction::LogOut => SessionEnd::LogOut,
            PowerAction::Restart => SessionEnd::Restart,
            PowerAction::PowerOff => SessionEnd::PowerOff,
        };
        self.begin(end);
    }

    /// Whether the window, asked to close with nothing more to ask the person, closes now: once
    /// the programs have gone, and logind agreed to what it is then asked.
    pub(crate) fn close(&mut self, control: &mut impl SessionControl) -> bool {
        if let Some(ending) = &mut self.ending {
            if !ending.leaving {
                return false;
            }
            let Some(call) = ending.call() else {
                return true;
            };
            if !std::mem::replace(&mut ending.called, true) {
                control.call(call);
            }
            return ending.agreed;
        }
        if control.windows() == 0 {
            return true;
        }
        self.begin(self.closes());
        false
    }

    /// How the session ends as its window closes.
    fn closes(&self) -> SessionEnd {
        match self.logged_in {
            true => SessionEnd::LogOut,
            false => SessionEnd::Close,
        }
    }

    /// The system stops be-host: the desktop keeps the place of each program that goes meanwhile.
    pub(crate) fn stop(&mut self) {
        self.stopped = true;
    }

    /// Whether the session is ending: its programs' windows asked to close, then its own.
    pub(crate) fn ending(&self) -> bool {
        self.ending.is_some()
    }

    /// Whether logind agreed to restart or power off, so the session ends whatever is asked.
    pub(crate) fn agreed(&self) -> bool {
        self.ending.is_some_and(|ending| ending.agreed)
    }

    fn begin(&mut self, end: SessionEnd) {
        self.ending = Some(Ending {
            end,
            asked: false,
            forced: false,
            leaving: false,
            called: false,
            agreed: false,
        });
    }

    pub(crate) fn answer(&mut self, answer: EndingAnswer) {
        let Some(ending) = self.ending.as_mut() else {
            return;
        };
        if ending.called {
            return;
        }
        match answer {
            EndingAnswer::Cancel => self.ending = None,
            EndingAnswer::EndNow => ending.forced = true,
        }
    }

    pub(crate) fn frame(&mut self, control: &mut impl SessionControl) {
        let Some(ending) = self.ending.as_mut() else {
            return;
        };
        if ending.leaving {
            return;
        }
        if !ending.asked {
            ending.asked = true;
            control.close_windows();
        }
        if control.windows() > 0 && !ending.forced {
            return;
        }
        ending.leaving = true;
        control.exit();
    }

    pub(crate) fn called(
        &mut self,
        call: LogindCall,
        result: Result<(), String>,
        control: &mut impl SessionControl,
    ) {
        let ours = self
            .ending
            .as_mut()
            .filter(|ending| ending.called && ending.call() == Some(call));
        match (result, ours) {
            (Ok(()), Some(ending)) => {
                ending.agreed = true;
                control.exit();
            }
            (Ok(()), None) => {}
            (Err(problem), ours) => {
                if ours.is_some() {
                    self.ending = None;
                }
                control.report(format!("Could not {}: {problem}", call.doing()));
            }
        }
    }
}

#[cfg(test)]
mod tests;
