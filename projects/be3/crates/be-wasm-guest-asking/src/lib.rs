//! A pure guest that speaks an interface of its own and its spawner's, which no host knows
//! (projects/be3/guides/apps/runtime.md, The sandbox): its spawner, an app that compiled it from bytes,
//! asks it `GREET` with a name, as be-wasm-ops frames; it asks its spawner `NAME_OF` that name
//! back, and answers `GREETING` and the full name its spawner gave, or `UNANSWERED` and why
//! not. The host passes the frames between them without reading them.

use be_wasm_guest_abi::{Flow, Guest, Waker};
use be_wasm_ops::{
    Method, OpError, OpKind, Outcome,
    guest::{Executor, Serve},
    method_id,
    wire::Plain,
};

/// What its spawner asks it, with a name (a postcard string): answered with a postcard string.
pub const GREET: Method = Method {
    id: method_id("be3:guest-asking/greet"),
    name: "be3:guest-asking/greet",
    op: OpKind::Awaited,
};

/// What it asks its spawner while it greets, with the name it was asked to greet: answered with
/// the full name (a postcard string).
pub const NAME_OF: Method = Method {
    id: method_id("be3:guest-asking/name-of"),
    name: "be3:guest-asking/name-of",
    op: OpKind::Awaited,
};

/// What its greeting begins with.
pub const GREETING: &str = "hello, ";

/// What its answer begins with when its spawner did not answer it.
pub const UNANSWERED: &str = "unanswered: ";

pub struct Asking {
    executor: Executor,
}

impl Guest for Asking {
    fn start(waker: Waker, _: &mut Vec<Vec<u8>>) -> Result<Self, String> {
        let executor = Executor::new(Box::new(|_, started| {
            if started.method != GREET.id {
                return Serve::Done(Outcome::Err(OpError::Unsupported));
            }
            let Some(name) = be_wasm_ops::decode::<String>(started.args()) else {
                return Serve::Done(Outcome::Err(OpError::Unsupported));
            };
            let asked = be_wasm_ops::guest::call::<String, Plain, _>(NAME_OF, &name);
            Serve::Later(Box::pin(async move {
                Outcome::returned_as::<be_wasm_ops::wire::Plain, _>(&match asked.await {
                    Ok(full) => format!("{GREETING}{full}"),
                    Err(error) => format!("{UNANSWERED}{error:?}"),
                })
            }))
        }));
        executor.set_waker(move || waker.wake());
        Ok(Self { executor })
    }

    fn step(
        &mut self,
        inbound: Vec<Vec<u8>>,
        _: bool,
        outbound: &mut Vec<Vec<u8>>,
    ) -> Result<Flow, String> {
        self.executor.step(inbound, outbound)?;
        Ok(Flow::Running)
    }
}

be_wasm_guest_abi::guest!(Asking);
