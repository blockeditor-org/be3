//! A pipe between two instances their spawner spawned (`be3:sandbox`'s `Grant::Sibling`): the
//! frames of the calls one makes of the other cross it from the thread or worker of the one to
//! that of the other, and their spawner sees none of them. Natively it is two queues the threads
//! share (`pipe`), whose spawner may ask what is under way on it (`Piped`), and on the web a
//! message channel between the two workers (`End::over`).

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Asks an instance for a step of its own, to take in what arrived.
type Step = Arc<dyn Fn() + Send + Sync>;

/// What crosses a pipe.
pub enum Passed {
    Frames(Vec<Vec<u8>>),
    /// The instance that sent it is done with the pipe.
    Ended,
}

#[cfg(not(target_arch = "wasm32"))]
type Post = Box<dyn Fn(Passed) + Send + Sync>;
#[cfg(target_arch = "wasm32")]
type Post = Box<dyn Fn(Passed)>;

/// One instance's end of a pipe.
pub struct End {
    post: Post,
    mailbox: Arc<Mailbox>,
    #[cfg(not(target_arch = "wasm32"))]
    known: Arc<Mutex<Known>>,
}

impl End {
    /// Asks for a step with `step` whenever something arrives, and now if something has.
    pub fn waking(&self, step: Step) {
        let waits = {
            let mut mail = self.mailbox.lock();
            mail.step = Some(Arc::clone(&step));
            mail.arrived()
        };
        if waits {
            step();
        }
    }

    /// The frames that arrived since, and whether the other instance is done with the pipe: what
    /// this instance's next step takes in, and has done with as that step's `Crossing` goes.
    pub fn take(&self) -> (Vec<Vec<u8>>, bool) {
        let mut mail = self.mailbox.lock();
        mail.taken |= mail.arrived();
        (
            std::mem::take(&mut mail.frames),
            std::mem::take(&mut mail.ended),
        )
    }
}

/// What is sent to an instance that let go of its end waits for no one.
impl Drop for End {
    fn drop(&mut self) {
        self.mailbox.clear(|mail| {
            mail.gone = true;
            mail.frames.clear();
            mail.ended = false;
            mail.taken = false;
        });
    }
}

/// Where what the other instance sent waits for this one's next step.
#[derive(Default)]
struct Mailbox(Mutex<Mail>);

#[derive(Default)]
struct Mail {
    frames: Vec<Vec<u8>>,
    ended: bool,
    /// Whether a step takes something in that has not ended yet.
    taken: bool,
    /// Whether the instance let go of its end.
    gone: bool,
    step: Option<Step>,
    /// Wakes the two instances' spawner once nothing waits here any more, which may settle them.
    cleared: Option<Step>,
}

impl Mail {
    fn arrived(&self) -> bool {
        !self.frames.is_empty() || self.ended
    }

    /// Whether something waits for the instance to take it in, or for the step that does to end.
    fn waits(&self) -> bool {
        self.arrived() || self.taken
    }
}

impl Mailbox {
    fn lock(&self) -> MutexGuard<'_, Mail> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn put(&self, passed: Passed) {
        let step = {
            let mut mail = self.lock();
            if mail.gone {
                return;
            }
            match passed {
                Passed::Frames(frames) => mail.frames.extend(frames),
                Passed::Ended => mail.ended = true,
            }
            mail.step.clone()
        };
        if let Some(step) = step {
            step();
        }
    }

    /// Changes what waits with `change`, and wakes the spawner if nothing does any more.
    fn clear(&self, change: impl FnOnce(&mut Mail)) {
        let cleared = {
            let mut mail = self.lock();
            let waited = mail.waits();
            change(&mut mail);
            mail.cleared.clone().filter(|_| waited && !mail.waits())
        };
        if let Some(cleared) = cleared {
            cleared();
        }
    }
}

/// What an instance sent over its pipes in a step, on its way once the step ended: under a pacer
/// (`thread::Pacer`), as what the step sent its spawner is released, so when the other instance
/// takes it in does not depend on how fast the two threads ran. What the step took in counts as
/// waiting until this is dropped, once the step's end is reported.
#[derive(Default)]
pub struct Crossing {
    sent: Vec<(Arc<End>, Passed)>,
    took: Vec<Arc<End>>,
}

impl Crossing {
    /// The step sent `passed` over `end`.
    pub fn sent(&mut self, end: &Arc<End>, passed: Passed) {
        self.sent.push((Arc::clone(end), passed));
    }

    /// The step took in what had arrived over `end`.
    pub fn took(&mut self, end: &Arc<End>) {
        self.took.push(Arc::clone(end));
    }

    /// Sends what the step sent, in order.
    pub fn send(&mut self) {
        for (end, passed) in self.sent.drain(..) {
            (end.post)(passed);
        }
    }
}

impl Drop for Crossing {
    fn drop(&mut self) {
        for end in &self.took {
            end.mailbox.clear(|mail| mail.taken = false);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::*;

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::*;
    use be_wasm_ops::{
        FrameHead, MethodId,
        open::{MethodNames, OpenOps},
    };

    /// What crossed a pipe says of the calls made over it, until either end is done with it, which
    /// ends them.
    pub(super) type Known = Option<OpenOps>;

    /// An end of a pipe as its instance is handed it.
    pub type Handed = End;

    /// What the spawner of a pipe's two instances sees of it.
    pub struct Piped {
        mailboxes: [Arc<Mailbox>; 2],
        known: Arc<Mutex<Known>>,
    }

    impl Piped {
        /// Whether frames wait for either instance to take in, or for the step that does to end.
        pub fn waits(&self) -> bool {
            self.mailboxes.iter().any(|mailbox| mailbox.lock().waits())
        }

        /// The awaited calls open on it, by their methods' names (`OpenOps::awaited_names`).
        pub fn awaited(&self) -> Vec<String> {
            let known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
            let awaited = known.iter().flat_map(OpenOps::awaited_names);
            awaited.map(|(_, method)| method).collect()
        }
    }

    /// A pipe between two instances on threads of this process: an end for each, and what their
    /// spawner sees of it, which `wake` wakes once nothing waits on it any more.
    pub fn pipe(wake: &crate::Wake) -> Result<(End, End, Piped), String> {
        let mailboxes = [(); 2].map(|()| {
            let mailbox = Mailbox::default();
            mailbox.lock().cleared = Some(Arc::clone(wake));
            Arc::new(mailbox)
        });
        let known = Arc::new(Mutex::new(Some(OpenOps::new(MethodNames::installed()))));
        let end = |own: usize| {
            let other = Arc::clone(&mailboxes[1 - own]);
            let noted = Arc::clone(&known);
            End {
                post: Box::new(move |passed| {
                    let mut known = noted.lock().unwrap_or_else(PoisonError::into_inner);
                    match &passed {
                        Passed::Frames(frames) => {
                            for open in known.iter_mut() {
                                for frame in frames {
                                    let _ = open.relayed(frame);
                                }
                            }
                        }
                        Passed::Ended => *known = None,
                    }
                    drop(known);
                    other.put(passed);
                }),
                mailbox: Arc::clone(&mailboxes[own]),
                known: Arc::clone(&known),
            }
        };
        Ok((end(0), end(1), Piped { mailboxes, known }))
    }

    impl Crossing {
        /// The calls it starts, by their methods, in order.
        pub(crate) fn started(&self) -> impl Iterator<Item = MethodId> + '_ {
            self.frames()
                .flat_map(|(_, frames)| frames)
                .filter_map(|frame| match FrameHead::of_start(frame) {
                    Ok(FrameHead::Start { method, .. }) => Some(method),
                    _ => None,
                })
        }

        /// The bytes of its frames, each by the method of the call it starts or answers, as
        /// `Tally::sent`: a call it answers is open until it is sent.
        pub(crate) fn bytes(&self) -> Vec<(Option<MethodId>, usize)> {
            self.frames()
                .flat_map(|(end, frames)| {
                    let known = end.known.lock().unwrap_or_else(PoisonError::into_inner);
                    let method = |frame: &Vec<u8>| match FrameHead::of_start(frame).ok()? {
                        FrameHead::Start { method, .. } => Some(method),
                        FrameHead::Yield { op } | FrameHead::Complete { op } => {
                            let mut open = known.as_ref()?.open();
                            open.find(|(open, _)| *open == op)
                                .map(|(_, open)| open.method)
                        }
                        FrameHead::Cancel { .. } | FrameHead::Credit { .. } => None,
                    };
                    let bytes = frames.iter().map(|frame| (method(frame), frame.len()));
                    bytes.collect::<Vec<_>>()
                })
                .collect()
        }

        fn frames(&self) -> impl Iterator<Item = (&End, &Vec<Vec<u8>>)> {
            self.sent.iter().filter_map(|(end, passed)| match passed {
                Passed::Frames(frames) => Some((&**end, frames)),
                Passed::Ended => None,
            })
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use super::*;
    use js_sys::{Array, Uint8Array};
    use wasm_bindgen::{JsCast, JsValue, closure::Closure};
    use web_sys::{MessageEvent, MessagePort};

    /// An end of a pipe as its instance's worker is handed it, which makes it an `End` (`over`).
    pub type Handed = MessagePort;

    /// What the spawner of a pipe's two instances sees of it: nothing, as each worker's port
    /// answers to no one else.
    pub struct Piped;

    impl Piped {
        pub fn waits(&self) -> bool {
            false
        }

        pub fn awaited(&self) -> Vec<String> {
            Vec::new()
        }
    }

    /// A pipe between two workers: an end for each.
    pub fn pipe(_: &crate::Wake) -> Result<(MessagePort, MessagePort, Piped), String> {
        let channel = web_sys::MessageChannel::new()
            .map_err(|_| "the two instances could not be connected".to_owned())?;
        Ok((channel.port1(), channel.port2(), Piped))
    }

    /// A worker's port, closed as its end goes.
    struct Open {
        port: MessagePort,
        _heard: Closure<dyn FnMut(MessageEvent)>,
    }

    impl Drop for Open {
        fn drop(&mut self) {
            self.port.set_onmessage(None);
            self.port.close();
        }
    }

    impl End {
        /// The end of a pipe this worker was handed as `port` (`pipe`).
        pub fn over(port: MessagePort) -> Self {
            let mailbox = Arc::<Mailbox>::default();
            let heard = Closure::<dyn FnMut(MessageEvent)>::new({
                let mailbox = Arc::clone(&mailbox);
                move |event: MessageEvent| {
                    mailbox.put(match event.data().dyn_into::<Array>() {
                        Ok(frames) => Passed::Frames(
                            frames
                                .iter()
                                .map(|frame| frame.unchecked_into::<Uint8Array>().to_vec())
                                .collect(),
                        ),
                        Err(_) => Passed::Ended,
                    });
                }
            });
            // Setting it starts the port, whose messages have waited until now.
            port.set_onmessage(Some(heard.as_ref().unchecked_ref()));
            let open = Open {
                port,
                _heard: heard,
            };
            Self {
                post: Box::new(move |passed| {
                    // One that cannot be posted reaches no one, as over a pipe whose other end
                    // is gone, which the spawner takes back.
                    let _ = match passed {
                        Passed::Frames(frames) => {
                            let posted: Array = frames
                                .iter()
                                .map(|frame| Uint8Array::from(frame.as_slice()))
                                .collect();
                            let buffers: Array = posted
                                .iter()
                                .map(|frame| frame.unchecked_into::<Uint8Array>().buffer())
                                .collect();
                            open.port.post_message_with_transferable(&posted, &buffers)
                        }
                        Passed::Ended => open.port.post_message(&JsValue::NULL),
                    };
                }),
                mailbox,
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub use web::*;
