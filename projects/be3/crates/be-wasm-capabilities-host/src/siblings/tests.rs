use std::{cell::RefCell, rc::Rc};

use be_wasm_guest_host::pipe::pipe;
use be_wasm_ops::guest::Executor;
use be_wasm_sandbox_api::served::guest::Served;

use super::*;
use crate::{Grants, Regrant, Serving};

mod what_a_holder_sent_before_its_grant_was_taken_back_still_arrives;

/// An instance that serves what it is granted as `shelf`, and what each `next` of it answered.
struct Server {
    guest: Executor,
    serving: Serving,
    heard: Rc<RefCell<Vec<Result<Vec<Vec<u8>>, String>>>>,
}

impl Server {
    fn new(end: End) -> Self {
        let mut server = Self {
            guest: Executor::new(Box::new(|_, _| unreachable!("it is asked nothing"))),
            serving: Serving::new(Grants::default()),
            heard: Rc::default(),
        };
        server.change(Change::Given(end));
        let heard = Rc::clone(&server.heard);
        server.guest.enter(|| {
            be_wasm_ops::guest::spawn(async move {
                let served = Served::new("shelf".to_owned());
                loop {
                    let next = served.next().await.expect("its host answers");
                    let over = next.is_err();
                    heard.borrow_mut().push(next.map(|frames| frames.0));
                    if over {
                        break;
                    }
                }
            });
        });
        server.step();
        server
    }

    fn change(&mut self, change: Change<End>) {
        let grant = Regrant::Sibling("shelf".to_owned(), Role::Serves, change);
        self.serving.regrant(grant);
    }

    /// Steps it until nothing it asked is answered any more.
    fn step(&mut self) {
        loop {
            let answers = self.serving.take_answers(true);
            let mut outbound = Vec::new();
            self.guest.step(answers, &mut outbound).unwrap();
            if outbound.is_empty() {
                break;
            }
            assert!(self.serving.route(outbound).is_empty());
        }
    }

    fn heard(&self) -> Vec<Result<Vec<Vec<u8>>, String>> {
        self.heard.take()
    }
}

/// The holder's step that sent `frame` ends.
fn sends(holder: &Arc<End>, frame: &[u8]) {
    let mut crossing = Crossing::default();
    crossing.sent(holder, Passed::Frames(vec![frame.to_vec()]));
    crossing.send();
}
