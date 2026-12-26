//! A pipe between two instances their spawner spawned (`be3:sandbox`'s `Grant::Sibling`): the
//! frames of the calls one makes of the other cross it from the thread or worker of the one to
//! that of the other, and their spawner sees none of them. Natively it is two queues the threads
//! share (`pipe`), and on the web a message channel between the two workers (`End::over`), each of
//! which says with its steps what it sent and took in (`crossed`): either way their spawner may ask
//! what is under way on it (`Piped`).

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

/// What an instance hears of a pipe as its spawner changes the grant it is of: its end of it (`E`),
/// or that the grant was taken back.
pub enum Change<E> {
    Given(E),
    /// The holder had sent `sent` messages over it, as far as its spawner had heard
    /// (`Piped::crossed`). Nothing orders the pipe against what the spawner tells the other
    /// instance, so that one may hear of this before it has them all.
    TakenBack {
        sent: u32,
    },
}

/// What an instance takes in from a pipe at once (`End::take`).
pub struct Taken {
    pub frames: Vec<Vec<u8>>,
    /// Whether the other instance is done with the pipe.
    pub ended: bool,
    /// How many messages arrived in all so far, these among them.
    pub arrived: u32,
}

/// One instance's end of a pipe.
pub struct End {
    post: Post,
    mailbox: Arc<Mailbox>,
    #[cfg(not(target_arch = "wasm32"))]
    known: Arc<Mutex<Known>>,
    #[cfg(target_arch = "wasm32")]
    known: std::rc::Rc<Known>,
}

impl End {
    /// Asks for a step with `step` whenever something arrives, and now if something has.
    pub fn waking(&self, step: Step) {
        let waits = {
            let mut mail = self.mailbox.lock();
            mail.step = Some(Arc::clone(&step));
            mail.arrived > 0
        };
        if waits {
            step();
        }
    }

    /// What arrived since: what this instance's next step takes in, and has done with as that
    /// step's `Crossing` goes.
    pub fn take(&self) -> Taken {
        let mut mail = self.mailbox.lock();
        mail.taken += std::mem::take(&mut mail.arrived);
        Taken {
            frames: std::mem::take(&mut mail.frames),
            ended: std::mem::take(&mut mail.ended),
            arrived: mail.total,
        }
    }
}

/// What is sent to an instance that let go of its end waits for no one.
impl Drop for End {
    fn drop(&mut self) {
        self.mailbox.clear(|mail| {
            *mail = Mail {
                gone: true,
                total: mail.total,
                done: mail.done.take(),
                ..Mail::default()
            };
        });
    }
}

impl Piped {
    /// How many messages were sent over it to each end, if both are done with all of them: none
    /// while some wait for an instance to take them in, or for the step that does to end.
    ///
    /// Alone it says nothing of the instances' steps, which go on as it is read. An instance
    /// sends over it before it reports the step that did, and is done with what a step took in
    /// only after: so what a spawner took of the instances' reports is all they did over the pipe
    /// where this was the same before it took them and is after.
    pub fn quiet(&self) -> Option<[u32; 2]> {
        let to = |end| {
            let (sent, done) = self.crossed(end);
            (done >= sent).then_some(sent)
        };
        Some([to(0)?, to(1)?])
    }
}

/// Where what the other instance sent waits for this one's next step.
#[derive(Default)]
struct Mailbox(Mutex<Mail>);

#[derive(Default)]
struct Mail {
    frames: Vec<Vec<u8>>,
    ended: bool,
    /// How many messages what waits came in, and how many a step takes in that has not ended yet.
    arrived: u32,
    taken: u32,
    /// How many messages ever came.
    total: u32,
    /// Whether the instance let go of its end.
    gone: bool,
    step: Option<Step>,
    /// Wakes the two instances' spawner as the instance is done with some of what came.
    done: Option<Step>,
}

impl Mail {
    /// How many messages the instance is not done with: they wait for it to take them in, or for
    /// the step that does to end.
    fn waiting(&self) -> u32 {
        self.arrived + self.taken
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
            mail.arrived += 1;
            mail.total += 1;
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

    /// Changes what waits with `change`, and wakes the spawner if less does.
    fn clear(&self, change: impl FnOnce(&mut Mail)) {
        let done = {
            let mut mail = self.lock();
            let waited = mail.waiting();
            change(&mut mail);
            let less = mail.waiting() < waited;
            mail.done.clone().filter(|_| less)
        };
        if let Some(done) = done {
            done();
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
            end.mailbox.clear(|mail| {
                #[cfg(target_arch = "wasm32")]
                end.known.took(mail.taken);
                mail.taken = 0;
            });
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

    /// What the spawner of a pipe's two instances sees of it, the holder's mailbox first.
    #[derive(Clone)]
    pub struct Piped {
        mailboxes: [Arc<Mailbox>; 2],
        known: Arc<Mutex<Known>>,
    }

    impl Piped {
        /// How many messages were sent over it to `end` (0 the holder's, 1 the server's), and how
        /// many of them it is done with, the steps that took them in ended: all, once it let go
        /// of its end.
        pub fn crossed(&self, end: usize) -> (u32, u32) {
            let mail = self.mailboxes[end].lock();
            match mail.gone {
                true => (mail.total, u32::MAX),
                false => (mail.total, mail.total - mail.waiting()),
            }
        }

        /// The awaited calls open on it, by their methods' names (`OpenOps::awaited_names`).
        pub fn awaited(&self) -> Vec<String> {
            let known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
            let awaited = known.iter().flat_map(OpenOps::awaited_names);
            awaited.map(|(_, method)| method).collect()
        }
    }

    /// A pipe between two instances on threads of this process: an end for each, and what their
    /// spawner sees of it, which `wake` wakes as either is done with some of what came over it.
    pub fn pipe(wake: &crate::Wake) -> Result<(End, End, Piped), String> {
        let mailboxes = [(); 2].map(|()| {
            let mailbox = Mailbox::default();
            mailbox.lock().done = Some(Arc::clone(wake));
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
                .filter_map(|frame| match FrameHead::of(frame) {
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
                    let method = |frame: &Vec<u8>| match FrameHead::of(frame).ok()? {
                        FrameHead::Start { method, .. } => Some(method),
                        FrameHead::Yield { op } | FrameHead::Complete { op, .. } => {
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
    use std::{
        cell::RefCell,
        collections::BTreeMap,
        rc::{Rc, Weak},
    };

    use super::*;
    use be_wasm_ops::{
        MethodId,
        open::{MethodNames, OpenOps},
    };
    use js_sys::{Array, Uint8Array};
    use wasm_bindgen::{JsCast, JsValue, closure::Closure};
    use web_sys::{MessageEvent, MessagePort};

    /// An end of a pipe as its instance's worker is handed it, which makes it an `End` (`over`):
    /// its port, and what the spawner knows the end by.
    pub struct Handed {
        pub port: MessagePort,
        pub end: u32,
    }

    /// What a worker said of its end of a pipe as of its latest step (`crossed`).
    #[derive(Clone, Default, PartialEq)]
    struct Said {
        /// How many messages it sent in all, and how many it took in and has done with.
        sent: u32,
        taken: u32,
        /// Whether it is done with the pipe.
        ended: bool,
        /// The methods of the awaited calls open on it, which its holder's worker says.
        awaited: Vec<MethodId>,
    }

    /// What the spawner of a pipe's two instances sees of it: what each end's worker says with
    /// its steps, the holder's first.
    #[derive(Clone)]
    pub struct Piped(Rc<RefCell<Seen>>);

    struct Seen {
        ends: [Said; 2],
        first: u32,
        /// Wakes the spawner as either end is done with some of what came over it.
        done: crate::Wake,
    }

    impl Drop for Seen {
        fn drop(&mut self) {
            SEEN.with_borrow_mut(|seen| {
                seen.remove(&self.first);
                seen.remove(&(self.first + 1));
            });
        }
    }

    impl Piped {
        /// How many messages were sent over it to `end` (0 the holder's, 1 the server's), and how
        /// many of them it is done with, as of the latest step heard of each end: all, once it is
        /// done with the pipe.
        pub fn crossed(&self, end: usize) -> (u32, u32) {
            let ends = &self.0.borrow().ends;
            let (to, from) = (&ends[end], &ends[1 - end]);
            match to.ended {
                true => (from.sent, u32::MAX),
                false => (from.sent, to.taken),
            }
        }

        pub fn awaited(&self) -> Vec<String> {
            let seen = self.0.borrow();
            if seen.ends.iter().any(|end| end.ended) {
                return Vec::new();
            }
            let names = MethodNames::installed();
            let [holder, _] = &seen.ends;
            let methods = holder.awaited.iter();
            methods.map(|method| names.named(*method)).collect()
        }
    }

    thread_local! {
        /// The pipes between the instances spawned from here, by each of their ends.
        static SEEN: RefCell<BTreeMap<u32, Weak<RefCell<Seen>>>> = RefCell::default();
        static NEXT: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
        /// The ends of this worker's instance that have more to say of than they last did.
        static CHANGED: RefCell<Vec<Rc<Known>>> = RefCell::default();
    }

    /// A pipe between two workers: an end for each.
    pub fn pipe(wake: &crate::Wake) -> Result<(Handed, Handed, Piped), String> {
        let channel = web_sys::MessageChannel::new()
            .map_err(|_| "the two instances could not be connected".to_owned())?;
        let first = NEXT.replace(NEXT.get() + 2);
        let seen = Rc::new(RefCell::new(Seen {
            ends: Default::default(),
            first,
            done: Arc::clone(wake),
        }));
        SEEN.with_borrow_mut(|held| {
            held.insert(first, Rc::downgrade(&seen));
            held.insert(first + 1, Rc::downgrade(&seen));
        });
        let handed = |port, end| Handed { port, end };
        Ok((
            handed(channel.port1(), first),
            handed(channel.port2(), first + 1),
            Piped(seen),
        ))
    }

    /// What this worker's instance has to say of its ends that changed since, for its spawner to
    /// hear (`heard`) with the step that changed it: for each its number, its counts, whether it
    /// ended, and the methods it awaits if it is the holder's.
    pub fn crossed() -> Array {
        CHANGED
            .take()
            .iter()
            .map(|known| {
                known.queued.set(false);
                let said = known.said.borrow();
                let awaited: Array = known
                    .open
                    .borrow()
                    .iter()
                    .flat_map(OpenOps::awaited)
                    .map(|(_, open)| JsValue::from(open.method))
                    .collect();
                [
                    JsValue::from(known.end),
                    said.sent.into(),
                    said.taken.into(),
                    said.ended.into(),
                    awaited.into(),
                ]
                .iter()
                .collect::<Array>()
            })
            .collect()
    }

    /// Takes in what a worker spawned from here said of its ends with a step (`crossed`).
    pub(crate) fn heard(crossed: &JsValue) {
        let Some(crossed) = crossed.dyn_ref::<Array>() else {
            return;
        };
        for said in crossed.iter() {
            let said = Array::from(&said);
            let number = |value: JsValue| value.as_f64().unwrap_or_default() as u32;
            let end = number(said.get(0));
            let Some(seen) = SEEN.with_borrow(|seen| seen.get(&end).and_then(Weak::upgrade)) else {
                continue;
            };
            let done = {
                let mut seen = seen.borrow_mut();
                let own = (end - seen.first) as usize;
                let said = Said {
                    sent: number(said.get(1)),
                    taken: number(said.get(2)),
                    ended: said.get(3).is_truthy(),
                    awaited: Array::from(&said.get(4)).iter().map(number).collect(),
                };
                let was = std::mem::replace(&mut seen.ends[own], said);
                let now = &seen.ends[own];
                ((was.taken, was.ended) != (now.taken, now.ended)).then(|| Arc::clone(&seen.done))
            };
            if let Some(done) = done {
                done();
            }
        }
    }

    /// What an end's own worker knows of it.
    pub(super) struct Known {
        end: u32,
        said: RefCell<Said>,
        /// The calls open on it, at the holder's end.
        open: RefCell<Option<OpenOps>>,
        /// Whether it is among `CHANGED`.
        queued: std::cell::Cell<bool>,
    }

    impl Known {
        fn change(self: &Rc<Self>, change: impl FnOnce(&mut Said)) {
            change(&mut self.said.borrow_mut());
            if !self.queued.replace(true) {
                CHANGED.with_borrow_mut(|changed| changed.push(Rc::clone(self)));
            }
        }

        /// The step that took `messages` in ended.
        pub(super) fn took(self: &Rc<Self>, messages: u32) {
            if messages > 0 {
                self.change(|said| said.taken += messages);
            }
        }

        /// Notes a message either way.
        fn passed(&self, passed: &Passed) {
            if let (Passed::Frames(frames), Some(open)) = (passed, &mut *self.open.borrow_mut()) {
                for frame in frames {
                    let _ = open.relayed(frame);
                }
            }
        }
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
        /// The end of a pipe this worker was handed (`pipe`), whose instance `holds` what the other
        /// serves, or serves it.
        pub fn over(Handed { port, end }: Handed, holds: bool) -> Self {
            let mailbox = Arc::<Mailbox>::default();
            let known = Rc::new(Known {
                end,
                said: RefCell::default(),
                open: RefCell::new(holds.then(|| OpenOps::new(MethodNames::installed()))),
                queued: std::cell::Cell::new(false),
            });
            let heard = Closure::<dyn FnMut(MessageEvent)>::new({
                let mailbox = Arc::clone(&mailbox);
                let known = Rc::clone(&known);
                move |event: MessageEvent| {
                    let passed = match event.data().dyn_into::<Array>() {
                        Ok(frames) => Passed::Frames(
                            frames
                                .iter()
                                .map(|frame| frame.unchecked_into::<Uint8Array>().to_vec())
                                .collect(),
                        ),
                        Err(_) => Passed::Ended,
                    };
                    known.passed(&passed);
                    mailbox.put(passed);
                }
            });
            // Setting it starts the port, whose messages have waited until now.
            port.set_onmessage(Some(heard.as_ref().unchecked_ref()));
            let open = Open {
                port,
                _heard: heard,
            };
            Self {
                post: Box::new({
                    let known = Rc::clone(&known);
                    move |passed| {
                        known.passed(&passed);
                        known.change(|said| {
                            said.sent += 1;
                            said.ended |= matches!(passed, Passed::Ended);
                        });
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
                    }
                }),
                mailbox,
                known,
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub use web::*;

#[cfg(test)]
mod tests;
