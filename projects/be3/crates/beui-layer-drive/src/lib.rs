use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context as TaskContext, Poll, Waker as TaskWaker};
use std::time::Duration;

use be_lib_window_system::app::Waker;

mod diff;
pub mod gestures;
mod plan;
mod record;
mod session;
#[cfg(all(unix, not(target_arch = "wasm32")))]
pub mod socket;
mod target;
#[cfg(test)]
mod tests;

pub use diff::changes;
pub use plan::plan;
pub use session::{Drive, PANE, USAGE};

pub enum Reply {
    Text(String),
    Image {
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
    Painting(Vec<u8>),
    Error(String),
}

pub struct Request {
    pub words: Vec<String>,
    pub reply: Box<dyn FnOnce(Reply) + Send>,
    pub cancelled: Arc<AtomicBool>,
}

#[derive(Default)]
struct Answer {
    reply: Option<Reply>,
    answered: bool,
    waker: Option<TaskWaker>,
}

pub struct Answered {
    answer: Arc<Mutex<Answer>>,
    cancelled: Arc<AtomicBool>,
}

#[derive(Clone)]
pub struct Canceller {
    answer: Arc<Mutex<Answer>>,
    cancelled: Arc<AtomicBool>,
}

impl Answered {
    pub fn canceller(&self) -> Canceller {
        Canceller {
            answer: self.answer.clone(),
            cancelled: self.cancelled.clone(),
        }
    }
}

impl Canceller {
    pub fn cancel(&self, why: String) {
        self.cancelled.store(true, Ordering::SeqCst);
        answer(&self.answer, Reply::Error(why));
    }
}

fn answer(answer: &Mutex<Answer>, reply: Reply) {
    let waker = {
        let mut answer = answer.lock().unwrap_or_else(|poison| poison.into_inner());
        if answer.reply.is_some() || answer.answered {
            return;
        }
        answer.answered = true;
        answer.reply = Some(reply);
        answer.waker.take()
    };
    if let Some(waker) = waker {
        waker.wake();
    }
}

impl Future for Answered {
    type Output = Reply;

    fn poll(self: Pin<&mut Self>, context: &mut TaskContext<'_>) -> Poll<Reply> {
        let mut answer = self
            .answer
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        match answer.reply.take() {
            Some(reply) => Poll::Ready(reply),
            None => {
                answer.waker = Some(context.waker().clone());
                Poll::Pending
            }
        }
    }
}

/// Why a command sent when the program had drawn `drawn` frames (`Inbox::drawn`) was given up
/// after `timeout`: how many it drew meanwhile, which tells one nothing woke (none) from one that
/// never came to rest or was slow, and what kept it busy.
pub fn timed_out(timeout: Duration, inbox: &Inbox, drawn: u64) -> String {
    format!(
        "timed out after {} seconds, in which the program drew {} frames{}",
        timeout.as_secs_f32(),
        inbox.drawn() - drawn,
        still_busy(inbox)
    )
}

/// What kept a command unanswered, as its last frame noted it (`Inbox::note_frame`), to follow
/// what says it was not answered: every reason the program was busy, the frames drive is owed
/// among them, and what a stopped clock holds, each after "; ". Empty when nothing was.
pub fn still_busy(inbox: &Inbox) -> String {
    let state = inbox
        .inner
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let mut text = String::new();
    if !state.busy.is_empty() {
        text.push_str(&format!(
            "; the program was still busy: {}",
            state.busy.join("; ")
        ));
    }
    if let Some(held) = &state.held {
        text.push_str(&format!("; {held}"));
    }
    text
}

pub fn ask(inbox: &Inbox, words: Vec<String>) -> Answered {
    let answer = Arc::new(Mutex::new(Answer::default()));
    let cancelled = Arc::new(AtomicBool::new(false));
    let answering = answer.clone();
    inbox.send(Request {
        words,
        reply: Box::new(move |reply| self::answer(&answering, reply)),
        cancelled: cancelled.clone(),
    });
    Answered { answer, cancelled }
}

#[derive(Clone, Default)]
pub struct Inbox {
    inner: Arc<Mutex<InboxState>>,
}

#[derive(Default)]
struct InboxState {
    requests: VecDeque<Request>,
    waker: Option<Waker>,
    busy: Vec<String>,
    held: Option<String>,
    drawn: u64,
}

impl Inbox {
    pub fn send(&self, request: Request) {
        let waker = {
            let mut state = self
                .inner
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            state.requests.push_back(request);
            state.waker.clone()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    /// Notes a frame drawn, and what the program was busy with as it was.
    pub(crate) fn note_frame(&self, busy: &[String], held: Option<String>) {
        let mut state = self
            .inner
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        if state.busy != busy {
            state.busy = busy.to_vec();
        }
        state.held = held;
        state.drawn += 1;
    }

    /// How many frames the program has drawn.
    pub fn drawn(&self) -> u64 {
        self.inner
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .drawn
    }

    pub fn held(&self) -> Option<String> {
        self.inner
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .held
            .clone()
    }

    pub fn busy(&self) -> Vec<String> {
        self.inner
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .busy
            .clone()
    }

    pub(crate) fn waiting(&self) -> bool {
        !self
            .inner
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .requests
            .is_empty()
    }

    pub fn set_waker(&self, waker: Waker) {
        let pending = {
            let mut state = self
                .inner
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            state.waker = Some(waker.clone());
            !state.requests.is_empty()
        };
        if pending {
            waker.wake();
        }
    }

    pub(crate) fn take(&self) -> Option<Request> {
        self.inner
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .requests
            .pop_front()
    }
}
