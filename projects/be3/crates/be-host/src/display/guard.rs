use std::collections::BTreeMap;
use std::time::Duration;

use be_lib_ui_types::{DisplayConfig, DisplayMode};
use be_wasm_host_types::DisplayChange;

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) struct Screen {
    pub(crate) id: String,
    pub(crate) modes: Vec<DisplayMode>,
    pub(crate) default: DisplayMode,
    pub(crate) preferred: DisplayMode,
}

impl Screen {
    fn showing(&self, config: &DisplayConfig) -> DisplayMode {
        config
            .display(&self.id)
            .mode
            .filter(|mode| self.modes.contains(mode))
            .unwrap_or(self.default)
    }

    fn untried(&self, config: &DisplayConfig, tried: &Tried) -> bool {
        let showing = self.showing(config);
        showing != self.preferred && tried.get(&self.id) != Some(&showing)
    }
}

pub(crate) type Tried = BTreeMap<String, DisplayMode>;

pub(crate) const ANSWER_WITHIN: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Prompt {
    Settled,
    Asking { round: u64, left: Duration },
    Expired,
}

#[derive(Clone, Copy)]
struct Asked {
    round: u64,
    due: Duration,
}

#[derive(Default)]
pub(crate) struct Guard {
    screens: Vec<Screen>,
    applied: DisplayConfig,
    previous: Option<DisplayConfig>,
    asked: Option<Asked>,
    rounds: u64,
    tried: Tried,
}

impl Guard {
    pub(crate) fn applied(&self) -> &DisplayConfig {
        &self.applied
    }

    pub(crate) fn tried(&self) -> &Tried {
        &self.tried
    }

    pub(crate) fn remember(&mut self, tried: Tried) {
        self.tried = tried;
    }

    /// Starts from `config`, which this device kept: what the person was asked of it is answered.
    pub(crate) fn boot(&mut self, config: DisplayConfig) {
        self.applied = config;
    }

    pub(crate) fn set_screens(&mut self, screens: Vec<Screen>) {
        self.screens = screens;
    }

    /// Takes `config`, which the displays show from now on. Answers whether nothing in it waits
    /// for the person to keep: a display it changes what shows or what it is used for, and
    /// another main display, do.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn take(&mut self, config: DisplayConfig) -> bool {
        let base = self.previous.take().unwrap_or_else(|| self.applied.clone());
        let changed = self.screens.iter().any(|screen| {
            screen.showing(&base) != screen.showing(&config)
                || base.display(&screen.id).used != config.display(&screen.id).used
        }) || base.main != config.main;
        self.applied = config;
        if changed {
            self.previous = Some(base);
            self.asked = None;
        }
        !changed
    }

    pub(crate) fn prompt(&mut self, now: Duration) -> Prompt {
        if !self.asking() {
            self.asked = None;
            return Prompt::Settled;
        }
        let asked = match self.asked {
            Some(asked) => asked,
            None => {
                self.rounds += 1;
                let asked = Asked {
                    round: self.rounds,
                    due: now + ANSWER_WITHIN,
                };
                self.asked = Some(asked);
                asked
            }
        };
        match asked.due.saturating_sub(now) {
            Duration::ZERO => Prompt::Expired,
            left => Prompt::Asking {
                round: asked.round,
                left,
            },
        }
    }

    pub(crate) fn asking(&self) -> bool {
        self.previous.is_some() || !self.untried().is_empty()
    }

    /// Keeps what the displays show: a mode one shows by default for the first time is its mode
    /// from now on. Answers what that changed.
    pub(crate) fn keep(&mut self) -> Option<DisplayChange> {
        let from = self.applied.clone();
        self.previous = None;
        self.asked = None;
        for screen in self.untried() {
            let showing = screen.showing(&self.applied);
            self.applied
                .change(&screen.id, |display| display.mode = Some(showing));
        }
        self.try_showing();
        self.changed(from, Vec::new())
    }

    /// Puts the displays back as they were, as the person asked (`put_back`).
    pub(crate) fn revert(&mut self) -> Option<DisplayChange> {
        self.put_back(true)
    }

    /// Puts them back since nobody here answered (`put_back`). The mode may be one chosen on
    /// another device, by someone who sees it there, so this device keeps the one before it for
    /// itself.
    pub(crate) fn expire(&mut self) -> Option<DisplayChange> {
        self.put_back(false)
    }

    /// Puts the connected displays back as they were before what waits to be kept, and one that
    /// still shows a mode it never showed before to the one it prefers. Answers what that
    /// changed.
    fn put_back(&mut self, answered: bool) -> Option<DisplayChange> {
        let from = self.applied.clone();
        let mut fallen_back = Vec::new();
        self.asked = None;
        if let Some(previous) = self.previous.take() {
            for screen in &self.screens {
                let was = previous.display(&screen.id);
                self.applied.change(&screen.id, |display| {
                    if display.mode != was.mode && !answered {
                        display.mode = Some(screen.showing(&previous));
                        fallen_back.push(screen.id.clone());
                    } else {
                        display.mode = was.mode;
                    }
                    display.used = was.used;
                });
                self.tried
                    .insert(screen.id.clone(), screen.showing(&previous));
            }
            for display in &mut self.applied.displays {
                display.position = None;
            }
            for was in &previous.displays {
                self.applied
                    .change(&was.id, |display| display.position = was.position);
            }
            self.applied.main = previous.main;
        }
        for screen in self.untried() {
            self.applied.change(&screen.id, |display| {
                if (display.mode.replace(screen.preferred).is_some() || !answered)
                    && !fallen_back.contains(&screen.id)
                {
                    fallen_back.push(screen.id.clone());
                }
            });
        }
        self.try_showing();
        self.changed(from, fallen_back)
    }

    /// The change that made `from` what is applied now, if it is one.
    fn changed(&self, from: DisplayConfig, fallen_back: Vec<String>) -> Option<DisplayChange> {
        (from != self.applied).then(|| DisplayChange {
            from,
            to: self.applied.clone(),
            fallen_back,
        })
    }

    /// The displays that show a mode they never showed before.
    fn untried(&self) -> Vec<Screen> {
        self.screens
            .iter()
            .filter(|screen| screen.untried(&self.applied, &self.tried))
            .cloned()
            .collect()
    }

    fn try_showing(&mut self) {
        let shown: Vec<(String, DisplayMode)> = self
            .screens
            .iter()
            .map(|screen| (screen.id.clone(), screen.showing(&self.applied)))
            .collect();
        self.tried.extend(shown);
    }
}

#[cfg(test)]
mod tests;
