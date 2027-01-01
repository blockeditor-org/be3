use be_sdk_api::PresentCommit;

use crate::{
    Waker,
    panes::Ran,
    screens::Screens,
    session::{ClientSession, State},
    wasm::Surfaces,
    wire::{Delivery, Shared},
};

pub(crate) struct Runtime {
    session: ClientSession,
    screens: Screens,
    surfaces: Option<Surfaces>,
    /// The frame laid out and not painted yet: its serial, what ran, and how many of the host's
    /// draws it answers once painted, every draw asked before it was laid out.
    laid: Option<(u64, Ran, usize)>,
    waker: Waker,
    asked: bool,
    told: bool,
}

impl Runtime {
    pub(crate) fn new(
        openers: Vec<(Option<uuid::Uuid>, crate::screens::Opener)>,
        id: &str,
        name: &str,
        version: &str,
        waker: Waker,
    ) -> Self {
        Self {
            session: ClientSession::new(id, name, version),
            screens: Screens::new(openers, waker.clone()),
            surfaces: None,
            laid: None,
            waker,
            asked: false,
            told: false,
        }
    }

    /// A runtime over screens already set up, its session told what the screens were: the
    /// deliveries that accepted the app and opened its instances.
    #[cfg(test)]
    pub(crate) fn from_parts(
        screens: Screens,
        surfaces: Surfaces,
        waker: Waker,
        told: &[Delivery],
    ) -> Self {
        let mut session = ClientSession::new("test", "test", "0");
        for delivery in told {
            session.receive(delivery).expect("the session takes them");
        }
        Self {
            session,
            screens,
            surfaces: Some(surfaces),
            laid: None,
            waker,
            asked: false,
            told: false,
        }
    }

    pub(crate) fn hello(&self) -> be_sdk_api::Hello {
        self.session.hello()
    }

    /// The app begins to take in what came, before the calls that wait for it hear it.
    pub(crate) fn begin_step(&self) {
        self.screens.begin_step();
    }

    /// The step is done, and all it said is on its way.
    pub(crate) fn end_step(&self) {
        self.screens.end_step();
    }

    pub(crate) fn step(&mut self, batch: Vec<Delivery>, wire: &Shared) -> Result<bool, String> {
        let mut changed = false;
        if let Some((serial, ran, answers)) = self.laid.take()
            && let Some(surfaces) = &mut self.surfaces
        {
            wire.drawn(surfaces.paint(&mut self.screens, serial, ran)?, answers);
            changed = self.screens.dirty();
        }
        let mut draw = false;
        let mut paintings = Vec::new();
        let mut put_away = Vec::new();
        for delivery in batch {
            self.session.receive(&delivery)?;
            match delivery {
                Delivery::Paintings(painted) => paintings.push(painted),
                Delivery::PutAway(sent) => {
                    if let Some(surfaces) = &mut self.surfaces {
                        surfaces.take_in(&mut self.screens);
                    }
                    self.screens.release();
                    put_away.push(sent);
                }
                Delivery::Shutdown => {
                    // What the deliveries before it made goes out before the answer.
                    self.screens.release();
                    self.screens.outbound();
                    wire.shut_down();
                    return Ok(true);
                }
                delivery => {
                    draw |= matches!(delivery, Delivery::Draw { .. });
                    // Every host asks for a frame for what comes with one, so it asks for none
                    // of its own (`Delivery::comes_with_frame`).
                    let framed = delivery.comes_with_frame();
                    changed |= self.screens.deliver(delivery) && !framed;
                }
            }
            if self.session.state() == State::Closed {
                return Ok(true);
            }
        }
        self.told |= draw;
        let replaced = self.place_surfaces()?;
        if let Some(surfaces) = &mut self.surfaces {
            if draw || (replaced && self.told && wire.drawing()) {
                self.asked = false;
                self.screens.take_asked_by_another_app();
                let laid = surfaces.lay_out(&mut self.screens);
                if surfaces.take_relaid() {
                    be_sdk_api::host::guest::layout(surfaces.layout().clone());
                }
                match laid {
                    Some((commit, ran)) => {
                        // Two draws asked in one step, or one asked before the last was answered,
                        // are both answered by this frame: answering one per frame would leave the
                        // last of a burst unanswered until the host asked for another.
                        self.laid = Some((commit.serial, ran, wire.draws_asked()));
                        be_sdk_api::host::guest::laid_out(commit);
                        self.waker.wake();
                    }
                    // The host took the last screen away after it asked, and both came in one
                    // step: no frame follows to answer the draw, and a host waits on each it asked.
                    // Nor does one follow for an app of no screens. What it laid out is sent all
                    // the same, with what its editors say of themselves: a `frame-needed` before
                    // it would be met by this draw.
                    None => {
                        be_sdk_api::host::guest::laid_out(self.screens.commit());
                        wire.drawn(
                            PresentCommit {
                                serial: self.screens.serial(),
                                repaint_after_micros: None,
                                animating: false,
                                presented: None,
                                input_waiting: false,
                            },
                            wire.draws_asked(),
                        );
                    }
                }
                if surfaces.take_owed() {
                    self.ask();
                }
            } else if changed || replaced {
                self.ask();
            }
        }
        for painted in paintings {
            painted.send(self.screens.paintings());
        }
        // What an editor heard, in this step too, asks for a frame, but for what a frame just laid
        // out marked: that waits for its painting (`Screens::dirty`, above).
        let marked = self.screens.take_woken() && self.laid.is_none();
        if (self.screens.outbound() || marked) && self.surfaces.is_some() {
            self.ask();
        }
        for sent in put_away {
            sent.send(());
        }
        Ok(false)
    }

    /// Asks the host for a frame, unless one was asked for since the last: once more for what
    /// another app asked of an editor since, which the host draws sooner.
    fn ask(&mut self) {
        let for_another_app = self.screens.take_asked_by_another_app();
        if for_another_app || !self.asked {
            self.asked = true;
            be_sdk_api::host::guest::frame_needed(for_another_app);
        }
    }

    fn place_surfaces(&mut self) -> Result<bool, String> {
        let Some(spec) = self.screens.surface() else {
            return Ok(false);
        };
        if self.surfaces.is_none() {
            self.surfaces = Some(Surfaces::new(spec)?);
        }
        let surfaces = self.surfaces.as_mut().expect("the surfaces were just made");
        let layout = self.screens.layout().clone();
        if surfaces.layout().same_placements(&layout) {
            return Ok(false);
        }
        surfaces.place(layout.clone());
        be_sdk_api::host::guest::layout(layout);
        Ok(true)
    }
}
