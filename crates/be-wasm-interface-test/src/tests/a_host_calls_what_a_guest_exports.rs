use std::rc::Rc;

use be_wasm_ops::guest::LocalFuture;

use super::*;
use crate::lamp;

struct Lamp;

struct Bulb(u32);

impl lamp::exports::Guest for Lamp {
    type Bulb = Bulb;

    fn switch(&self, on: bool) -> LocalFuture<bool> {
        Box::pin(async move { !on })
    }

    fn new_bulb(&self, _: be_wasm_ops::OpId, watts: u32) -> Bulb {
        Bulb(watts)
    }
}

impl lamp::exports::GuestBulb for Bulb {
    fn brightness(&self) -> LocalFuture<u32> {
        let lumens = self.0 * 10;
        Box::pin(async move { lumens })
    }

    fn on_drop(&self) -> LocalFuture<()> {
        Box::pin(async {})
    }
}

/// A host calls what a guest exports, a function and a resource's method, and the guest's
/// answers reach it as the `Ticket`s it holds.
#[test]
fn a_host_calls_what_a_guest_exports() {
    let guest = Rc::new(Lamp);
    let executor = guest::Executor::new(Box::new(move |resources, started| {
        let mut started = started;
        lamp::exports::dispatch(&guest, resources, &mut started).unwrap_or(guest::Serve::Done(
            Outcome::Err(be_wasm_ops::OpError::Unsupported),
        ))
    }));
    let mut host = Connection::new(Side::Host);
    let mut outbound = Vec::new();

    let switched = lamp::embed::switch(&mut host, true);
    let bulb = lamp::embed::Bulb::new(&mut host, 6);
    let bright = bulb.brightness(&mut host);
    let mut answers = Vec::new();
    for _ in 0..4 {
        answers.extend(
            step(&executor, &mut host, &mut outbound)
                .into_iter()
                .filter_map(|incoming| match incoming {
                    Incoming::Completed { op, outcome } => Some((op, outcome)),
                    _ => None,
                }),
        );
    }
    let mut answer = |op| {
        let at = answers
            .iter()
            .position(|(of, _)| *of == op)
            .expect("answered");
        answers.swap_remove(at).1
    };
    assert_eq!(switched.decode(answer(switched.op())), Ok(false));
    assert_eq!(bright.decode(answer(bright.op())), Ok(60));
}
