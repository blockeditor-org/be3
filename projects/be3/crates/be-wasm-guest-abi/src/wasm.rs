use std::{cell::RefCell, thread::LocalKey};

use crate::{Flow, Guest, Waker, bindings::be3::guest::host};

pub type Slot<G> = LocalKey<RefCell<Option<G>>>;

pub fn report_panics() {
    std::panic::set_hook(Box::new(|info| {
        let message = info.payload_as_str().unwrap_or("a panic without a message");
        let report = match info.location() {
            Some(at) => format!(
                "{message}\n(at {}:{}:{})",
                at.file(),
                at.line(),
                at.column()
            ),
            None => message.to_owned(),
        };
        host::panic(&report);
    }));
}

pub fn waker() -> Waker {
    Waker::new(host::wake)
}

pub fn start<G: Guest>(slot: &'static Slot<G>) {
    report_panics();
    let mut outbound = Vec::new();
    let started = G::start(waker(), &mut outbound);
    post(outbound);
    match started {
        Ok(guest) => slot.with(|slot| *slot.borrow_mut() = Some(guest)),
        Err(error) => panic!("{error}"),
    }
}

pub fn step<G: Guest>(slot: &'static Slot<G>) {
    let mut inbound = Vec::new();
    while let Some(frame) = host::receive() {
        inbound.push(frame);
    }
    let mut outbound = Vec::new();
    let outcome = slot.with(|slot| match slot.borrow_mut().as_mut() {
        Some(guest) => guest.step(inbound, &mut outbound),
        None => Ok(Flow::Running),
    });
    post(outbound);
    match outcome {
        Ok(Flow::Running) => {}
        Ok(Flow::Finished) => shutdown(slot),
        Err(error) => {
            shutdown(slot);
            panic!("{error}");
        }
    }
}

pub fn shutdown<G: Guest>(slot: &'static Slot<G>) {
    let guest = slot.with(|slot| slot.borrow_mut().take());
    drop(guest);
}

fn post(frames: Vec<Vec<u8>>) {
    for frame in frames {
        host::send(&frame);
    }
}
