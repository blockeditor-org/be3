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
    laid: Option<(u64, Ran)>,
    waker: Waker,
    asked: bool,
    told: bool,
}

impl Runtime {
    pub(crate) fn new(
        openers: Vec<(uuid::Uuid, crate::screens::Opener)>,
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

    pub(crate) fn step(
        &mut self,
        batch: Vec<Delivery>,
        woken: bool,
        wire: &Shared,
    ) -> Result<bool, String> {
        let mut changed = woken;
        if let Some((serial, ran)) = self.laid.take()
            && let Some(surfaces) = &mut self.surfaces
        {
            wire.drawn(surfaces.paint(&mut self.screens, serial, ran)?);
            changed = self.screens.dirty();
        }
        let mut draw = false;
        let mut paintings = Vec::new();
        for delivery in batch {
            self.session.receive(&delivery)?;
            match delivery {
                Delivery::Paintings(painted) => paintings.push(painted),
                Delivery::Shutdown => {
                    wire.shut_down();
                    return Ok(true);
                }
                delivery => {
                    draw |= matches!(delivery, Delivery::Draw { .. });
                    // Every host asks for a frame for the input it sends (`Run::send_for_frame`),
                    // so input asks for none of its own: asked again, it would reach the host
                    // while that frame is in flight and have it ask for one more after it, an
                    // empty frame the next input then waits behind.
                    let input = matches!(delivery, Delivery::Input(_));
                    changed |= self.screens.deliver(delivery) && !input;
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
                let laid = surfaces.lay_out(&mut self.screens);
                if surfaces.take_relaid() {
                    be_sdk_api::guest::host::layout(surfaces.layout().clone()).detach();
                }
                if let Some((commit, ran)) = laid {
                    self.laid = Some((commit.serial, ran));
                    be_sdk_api::guest::host::laid_out(commit).detach();
                    self.waker.wake();
                }
                if surfaces.take_owed() {
                    self.asked = true;
                    be_sdk_api::guest::host::frame_needed().detach();
                }
            } else if (changed || replaced) && !self.asked {
                self.asked = true;
                be_sdk_api::guest::host::frame_needed().detach();
            }
        }
        for painted in paintings {
            painted.send(self.screens.paintings());
        }
        self.screens.outbound();
        Ok(false)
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
        be_sdk_api::guest::host::layout(layout).detach();
        Ok(true)
    }
}
