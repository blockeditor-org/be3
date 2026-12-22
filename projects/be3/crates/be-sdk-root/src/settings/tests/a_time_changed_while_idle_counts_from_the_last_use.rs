use std::cell::Cell;
use std::rc::Rc;

use be_wasm_ops::guest::{Executor, Serve};
use be_wasm_ops::{Connection, Incoming, Side};
use be_wasm_root_api::host::embed::Call;

use super::*;

/// The lock's time changed while nobody uses the session is asked for from the last use, as it
/// was before the change. Once it locked, the host is asked to wait for a use after that one,
/// whatever the time is changed to.
#[test]
fn a_time_changed_while_idle_counts_from_the_last_use() {
    let executor = Executor::new(Box::new(|_, _| {
        Serve::Later(Box::pin(std::future::pending()))
    }));
    let mut host = Connection::new(Side::Host);
    let mut waiting = Vec::new();
    let mut asked = |executor: &Executor| {
        let mut calls = Vec::new();
        loop {
            let mut sent = Vec::new();
            executor
                .step(host.take_outbound(), &mut sent)
                .expect("the host's frames decode");
            if sent.is_empty() {
                return calls;
            }
            for mut frame in sent {
                host.receive(&mut frame).expect("the root's frames decode");
            }
            while let Some(event) = host.next_event() {
                if let Incoming::Started(started) = event
                    && let Some(Call::Idle { after, past, reply }) =
                        Call::accept(&mut host, started)
                {
                    calls.push((after, past));
                    // Idle for seven minutes, last used at 100.
                    if after <= 420 && past.is_none_or(|past| past < 100) {
                        reply.send(&mut host, &100);
                    } else {
                        waiting.push(reply);
                    }
                }
            }
        }
    };
    let lock_after = |minutes: u64| {
        go_by(SessionSettings {
            lock_after: Some(minutes * 60),
            ..SessionSettings::default()
        });
    };
    let locked = Rc::new(Cell::new(0));

    lock_after(10);
    let locks = Rc::clone(&locked);
    executor.enter(|| {
        be_wasm_ops::guest::spawn(when_idle(
            |settings| settings.lock_after,
            async move || {
                locks.set(locks.get() + 1);
                true
            },
        ));
    });
    assert_eq!(asked(&executor), [(600, None)]);
    assert_eq!(locked.get(), 0);

    executor.enter(|| lock_after(5));
    assert_eq!(asked(&executor), [(300, None), (300, Some(100))]);
    assert_eq!(
        locked.get(),
        1,
        "idle for longer than the time it changed to"
    );

    executor.enter(|| lock_after(2));
    assert_eq!(asked(&executor), [(120, Some(100))]);
    assert_eq!(locked.get(), 1, "once a use");
}
