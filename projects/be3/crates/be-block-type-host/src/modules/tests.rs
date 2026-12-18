use be_sdk_type_api::{
    Description, Plain, TypeInfo,
    ops::{Connection, Incoming, Outcome, Side},
};
use be_wasm_guest_abi::{Flow, Guest, Waker};
use uuid::Uuid;

use super::*;
use std::time::Duration;

mod a_declared_module_starts_only_when_its_type_is_first_needed;
mod a_due_sleep_ends_with_the_clock_yielded_again;
mod a_module_that_says_hello_while_another_is_asked_is_still_registered;
mod a_sleep_until_a_moment_a_held_clock_reached_ends_on_the_next_pass;
mod every_module_that_registers_kinds_tells_the_host;

fn types(content_type: Uuid) -> Vec<TypeInfo> {
    vec![TypeInfo {
        content_type,
        frozen: false,
        schema: String::new(),
        undo: false,
        plain: Plain::None,
        first_part: false,
        merges_parts: false,
        log: false,
        blank: Vec::new(),
        blank_description: Description::default(),
        reads: None,
    }]
}

struct Answering {
    connection: Connection,
    content_type: Uuid,
}

impl Answering {
    fn new(content_type: Uuid) -> Self {
        Self {
            connection: Connection::new(Side::Guest),
            content_type,
        }
    }

    fn receive(&mut self, inbound: Vec<Vec<u8>>) {
        for frame in inbound {
            self.connection.receive(&frame).unwrap();
        }
        while let Some(event) = self.connection.next_event() {
            let Incoming::Started(started) = event else {
                continue;
            };
            let method = started.method;
            let outcome = if method == be_sdk_type_api::replicas::__args::REPLICAS_START {
                Outcome::returned_as::<be_sdk_type_api::Wire, _>(&types(self.content_type))
            } else {
                Outcome::Err(OpError::Unsupported)
            };
            self.connection.complete(started.op, outcome);
        }
    }
}

const FIRST: Uuid = Uuid::from_u128(1);
const SECOND: Uuid = Uuid::from_u128(2);

struct Slow {
    waker: Waker,
    answering: Answering,
    held: Vec<Vec<u8>>,
}

impl Guest for Slow {
    fn start(waker: Waker, _: &mut Vec<Vec<u8>>) -> Result<Self, String> {
        Ok(Self {
            waker,
            answering: Answering::new(FIRST),
            held: Vec::new(),
        })
    }

    fn step(
        &mut self,
        inbound: Vec<Vec<u8>>,
        _: bool,
        outbound: &mut Vec<Vec<u8>>,
    ) -> Result<Flow, String> {
        outbound.append(&mut self.held);
        self.answering.receive(inbound);
        self.held = self.answering.connection.take_outbound();
        if !self.held.is_empty() {
            self.waker.wake();
        }
        Ok(Flow::Running)
    }
}

struct Late {
    waker: Waker,
    answering: Answering,
    steps: usize,
    held: Vec<Vec<u8>>,
}

impl Guest for Late {
    fn start(waker: Waker, _: &mut Vec<Vec<u8>>) -> Result<Self, String> {
        Ok(Self {
            waker,
            answering: Answering::new(SECOND),
            steps: 0,
            held: Vec::new(),
        })
    }

    fn step(
        &mut self,
        inbound: Vec<Vec<u8>>,
        _: bool,
        outbound: &mut Vec<Vec<u8>>,
    ) -> Result<Flow, String> {
        self.steps += 1;
        self.held.extend(inbound);
        match self.steps {
            1 => self.waker.wake(),
            _ => self.answering.receive(std::mem::take(&mut self.held)),
        }
        outbound.extend(self.answering.connection.take_outbound());
        Ok(Flow::Running)
    }
}

/// Answers the host's start, then on its next step sleeps until the clock's start, which the
/// held clock has long reached; woken from that, it sleeps until the end of time, which the host
/// holds for it.
struct Sleeper {
    waker: Waker,
    answering: Answering,
    steps: usize,
    sleep: Option<OpId>,
}
impl Sleeper {
    fn sleep_until(&mut self, at: u64) -> OpId {
        self.answering.connection.start(
            None,
            be_sdk_type_api::host::method(be_sdk_type_api::host::__args::HOST_SLEEP_UNTIL).unwrap(),
            be_sdk_type_api::ops::wire::encode::<be_sdk_type_api::Wire, _>(
                &be_sdk_type_api::host::__args::HostSleepUntilArgs { at },
            ),
        )
    }
}
impl Guest for Sleeper {
    fn start(waker: Waker, _: &mut Vec<Vec<u8>>) -> Result<Self, String> {
        Ok(Self {
            waker,
            answering: Answering::new(FIRST),
            steps: 0,
            sleep: None,
        })
    }

    fn step(
        &mut self,
        inbound: Vec<Vec<u8>>,
        _: bool,
        outbound: &mut Vec<Vec<u8>>,
    ) -> Result<Flow, String> {
        self.steps += 1;
        for frame in &inbound {
            self.answering.connection.receive(frame).unwrap();
        }
        while let Some(event) = self.answering.connection.next_event() {
            match event {
                Incoming::Started(started)
                    if started.method == be_sdk_type_api::replicas::__args::REPLICAS_START =>
                {
                    let connection = &mut self.answering.connection;
                    connection.complete(
                        started.op,
                        Outcome::returned_as::<be_sdk_type_api::Wire, _>(&types(FIRST)),
                    );
                }
                Incoming::Completed { op, .. } if Some(op) == self.sleep => {
                    self.sleep = Some(self.sleep_until(u64::MAX));
                }
                _ => {}
            }
        }
        match self.steps {
            1 => self.waker.wake(),
            2 => self.sleep = Some(self.sleep_until(0)),
            _ => {}
        }
        outbound.extend(self.answering.connection.take_outbound());
        Ok(Flow::Running)
    }
}
/// Follows the host's clock, then sleeps until the moment it was last told; on the step its
/// sleep ends it says, through `error`, which clock values reached it in that same step.
struct Ticked {
    waker: Waker,
    answering: Answering,
    steps: usize,
    clock: Option<OpId>,
    told: Option<u64>,
    sleep: Option<OpId>,
}
impl Guest for Ticked {
    fn start(waker: Waker, _: &mut Vec<Vec<u8>>) -> Result<Self, String> {
        Ok(Self {
            waker,
            answering: Answering::new(FIRST),
            steps: 0,
            clock: None,
            told: None,
            sleep: None,
        })
    }

    fn step(
        &mut self,
        inbound: Vec<Vec<u8>>,
        _: bool,
        outbound: &mut Vec<Vec<u8>>,
    ) -> Result<Flow, String> {
        self.steps += 1;
        let connection = &mut self.answering.connection;
        for frame in &inbound {
            connection.receive(frame).unwrap();
        }
        let (mut ticks, mut woke) = (Vec::new(), false);
        while let Some(event) = connection.next_event() {
            match event {
                Incoming::Started(started)
                    if started.method == be_sdk_type_api::replicas::__args::REPLICAS_START =>
                {
                    connection.complete(
                        started.op,
                        Outcome::returned_as::<be_sdk_type_api::Wire, _>(&types(FIRST)),
                    );
                }
                Incoming::Yielded { op, item } if Some(op) == self.clock => {
                    connection.credit(op, 1, item.len() as u64);
                    let now: u64 =
                        be_sdk_type_api::ops::wire::decode::<be_sdk_type_api::Wire, _>(&item)
                            .unwrap();
                    self.told = Some(now);
                    ticks.push(now);
                }
                Incoming::Completed { op, .. } if Some(op) == self.sleep => woke = true,
                _ => {}
            }
        }
        if self.steps == 1 {
            self.clock = Some(connection.start(
                None,
                be_sdk_type_api::host::method(be_sdk_type_api::host::__args::HOST_CLOCK).unwrap(),
                be_sdk_type_api::ops::wire::encode::<be_sdk_type_api::Wire, _>(
                    &be_sdk_type_api::host::__args::HostClockArgs {},
                ),
            ));
            self.waker.wake();
        } else if self.sleep.is_none()
            && let Some(at) = self.told
        {
            self.sleep = Some(
                connection.start(
                    None,
                    be_sdk_type_api::host::method(be_sdk_type_api::host::__args::HOST_SLEEP_UNTIL)
                        .unwrap(),
                    be_sdk_type_api::ops::wire::encode::<be_sdk_type_api::Wire, _>(
                        &be_sdk_type_api::host::__args::HostSleepUntilArgs { at },
                    ),
                ),
            );
        }
        if woke {
            let _ = connection.start(
                None,
                be_sdk_type_api::host::method(be_sdk_type_api::host::__args::HOST_ERROR).unwrap(),
                be_sdk_type_api::ops::wire::encode::<be_sdk_type_api::Wire, _>(
                    &be_sdk_type_api::host::__args::HostErrorArgs {
                        message: format!("{ticks:?}"),
                    },
                ),
            );
        }
        outbound.extend(connection.take_outbound());
        Ok(Flow::Running)
    }
}
