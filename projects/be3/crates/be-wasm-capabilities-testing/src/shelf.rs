//! The shelf (be-wasm-interface-test's `shelf`), which one instance of this guest serves another.

use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

pub use be_wasm_interface_test::shelf::guest;
use be_wasm_interface_test::shelf::{Cover, embed::Call};
use be_wasm_ops::{Connection, Frames, Incoming, Outcome, STREAM_WINDOW, Side};
use be_wasm_sandbox_api::{held::embed::Call as HeldCall, served::guest::Served};

/// The pages of a book heard as a stream: more than go out before its reader grants credit.
pub const PAGES: u32 = 3 * STREAM_WINDOW;

thread_local! {
    /// What it serves, by name, until `stop`.
    static SERVED: RefCell<BTreeMap<String, Rc<Served>>> = const { RefCell::new(BTreeMap::new()) };
}

/// Lets go of what it serves by `name`, which ends it at its holder.
pub fn stop(name: &str) {
    SERVED.with_borrow_mut(|served| served.remove(name));
}

/// Answers the calls made under what it serves by `name` until the grant ends, and says nothing
/// more once `stop` lets go of it.
pub async fn serve(name: &str) -> Result<String, String> {
    let served = Rc::new(Served::new(name.to_owned()));
    let serving = Rc::downgrade(&served);
    SERVED.with_borrow_mut(|held| held.insert(name.to_owned(), served));
    let mut calls = Connection::new(Side::Host);
    let mut waiting = Vec::new();
    let mut pages = Vec::new();
    loop {
        let Some(next) = serving.upgrade().map(|served| served.next()) else {
            return std::future::pending().await;
        };
        let frames = match next.await {
            Ok(Ok(frames)) => frames,
            Err(_) => return std::future::pending().await,
            Ok(Err(why)) => return Ok(format!("served, {} waiting: {why}", waiting.len())),
        };
        for frame in frames.0 {
            calls
                .receive(&frame)
                .map_err(|error| format!("{error:?}"))?;
        }
        while let Some(event) = calls.next_event() {
            match event {
                Incoming::Started(started) if HeldCall::accepts(&started) => {}
                Incoming::Started(started) => match Call::accept(&mut calls, started) {
                    Some(Call::Cover { reply, title }) => reply.send(
                        &mut calls,
                        &Ok(Cover {
                            title,
                            image: Vec::new(),
                        }),
                    ),
                    Some(Call::Restocked { reply, .. } | Call::Shelve { reply, .. }) => {
                        waiting.push(reply.into_op());
                    }
                    Some(Call::Pages { stream, .. }) => pages.push((stream, PAGES)),
                    Some(Call::BookRead { this, reply, at }) => {
                        reply.send(&mut calls, &(at == 0).then(|| "read it".to_owned()));
                        if at > 0 {
                            calls.complete(this.op(), Outcome::ended());
                        }
                    }
                    _ => {}
                },
                Incoming::Canceled { op } => {
                    waiting.retain(|waiting| *waiting != op);
                    calls.complete(op, Outcome::ended());
                }
                _ => {}
            }
        }
        for (stream, mut left) in std::mem::take(&mut pages) {
            while left > 0 && stream.send(&mut calls, &vec![0]).is_ok() {
                left -= 1;
            }
            match left {
                0 => stream.finish(&mut calls),
                _ => pages.push((stream, left)),
            }
        }
        let answers = calls.take_outbound();
        if let Some(served) = serving.upgrade()
            && !answers.is_empty()
        {
            served.send(Frames(answers));
        }
    }
}
