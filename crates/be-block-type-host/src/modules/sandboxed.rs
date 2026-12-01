//! A type module a guest starts through the sandbox its spawner granted it
//! (plans/host_as_platform_adapter.md, 5d2b): the block stack's instance, whose type modules are
//! instances of their own, which its host answers at the stack's end of its channel.
//!
//! The sandbox is asynchronous and a `Channel` is not, so the channel keeps what the instance
//! said (`events`) for `receive`, and tasks on the guest's executor carry what is sent and heard.
//! Frames sent are answered as a step of their own (`Event::Stepped`); frames the module sends
//! of itself arrive as `Event::Ran`, which counts as no step in flight.

use std::{
    cell::RefCell,
    collections::VecDeque,
    convert::Infallible,
    rc::Rc,
    sync::{Arc, atomic::AtomicBool},
};

use be_sdk_type_api::SessionTag;
use futures_util::future::Either;
use be_wasm_guest_host::{Channel, Event, Produced, Received, StepTime, Wake};
use be_wasm_sandbox_api::{
    guest::sandbox::Instance,
    sandbox::{Config, Source as SandboxSource, TypeModule},
};

use super::{Boxed, Source, seed};

/// The most bytes a type module's memory may hold, as natively (`be_wasm_host::MEMORY_LIMIT`).
const MEMORY_LIMIT: u64 = 1 << 30;

type Events = Rc<RefCell<VecDeque<Event<Infallible>>>>;

struct Sandboxed {
    instance: Rc<Instance>,
    events: Events,
    wake: Wake,
    /// Dropped with the channel, which ends the task hearing the instance, so the instance goes
    /// (and stops) with the channel.
    _stopping: tokio::sync::oneshot::Sender<()>,
}

/// The type module of the staged app `app`, started through the sandbox, under the session tag
/// `tag`.
pub fn sandboxed(name: impl Into<String>, app: String, tag: Result<SessionTag, String>) -> Source {
    let name = name.into();
    Source {
        name: name.clone(),
        declared: None,
        start: Box::new(move |wake, _waiting: Arc<AtomicBool>| {
            let tag = tag.clone()?;
            let instance = Rc::new(Instance::new(
                SandboxSource::TypeModule(TypeModule {
                    app: app.clone(),
                    seed: seed(),
                }),
                Config {
                    name: name.clone(),
                    memory_limit: MEMORY_LIMIT,
                    grants: Vec::new(),
                },
            ));
            let (stopping, stopped) = tokio::sync::oneshot::channel();
            let channel = Sandboxed {
                instance: Rc::clone(&instance),
                events: Events::default(),
                wake: Arc::clone(&wake),
                _stopping: stopping,
            };
            channel.listen(stopped);
            Ok((Box::new(channel) as Boxed, tag))
        }),
    }
}

impl Sandboxed {
    /// Hears the instance start, then each batch it sends, until it stops or the channel goes.
    fn listen(&self, mut stopped: tokio::sync::oneshot::Receiver<()>) {
        let (instance, events, wake) = (
            Rc::clone(&self.instance),
            Rc::clone(&self.events),
            Arc::clone(&self.wake),
        );
        be_wasm_ops::guest::spawn(async move {
            let tell = |event| {
                events.borrow_mut().push_back(event);
                wake();
            };
            let failed = |error| Event::Failed(format!("the sandbox answered {error:?}"));
            let started = std::pin::pin!(instance.started());
            match futures_util::future::select(started, &mut stopped).await {
                Either::Left((Ok(Ok(())), _)) => {
                    tell(Event::Ready(Produced::sent(Vec::new(), StepTime::default())));
                }
                Either::Left((Ok(Err(why)), _)) => return tell(Event::Failed(why)),
                Either::Left((Err(error), _)) => return tell(failed(error)),
                Either::Right(_) => return,
            }
            loop {
                let next = std::pin::pin!(instance.next());
                match futures_util::future::select(next, &mut stopped).await {
                    Either::Left((Ok(Ok(frames)), _)) => {
                        tell(Event::Ran(Produced::sent(frames, StepTime::default())));
                    }
                    Either::Left((Ok(Err(why)), _)) => return tell(Event::Failed(why)),
                    Either::Left((Err(error), _)) => return tell(failed(error)),
                    Either::Right(_) => return,
                }
            }
        });
    }
}

impl Channel for Sandboxed {
    type Presented = Infallible;

    fn step(&mut self, frames: Vec<Vec<u8>>) -> bool {
        let (instance, events, wake) = (
            Rc::clone(&self.instance),
            Rc::clone(&self.events),
            Arc::clone(&self.wake),
        );
        be_wasm_ops::guest::spawn(async move {
            let event = match instance.send(frames).await {
                Ok(()) => Event::Stepped(Produced::sent(Vec::new(), StepTime::default())),
                Err(error) => Event::Failed(format!("the sandbox answered {error:?}")),
            };
            events.borrow_mut().push_back(event);
            wake();
        });
        true
    }

    fn receive(&mut self) -> Received<Infallible> {
        match self.events.borrow_mut().pop_front() {
            Some(event) => Received::Event(event),
            None => Received::Empty,
        }
    }

    fn take_woken(&mut self) -> bool {
        false
    }
}
