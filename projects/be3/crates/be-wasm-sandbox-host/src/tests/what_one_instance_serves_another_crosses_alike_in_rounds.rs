use be_sim::{Rounds, Run};
use be_wasm_guest_host::thread::Hold;

use super::*;

/// The call the one makes of the other.
fn cover() -> &'static be_wasm_ops::Method {
    be_wasm_interface_test::shelf::METHODS
        .iter()
        .find(|method| method.name.ends_with("#cover"))
        .unwrap()
}

/// What two instances report as one asks what the other serves it, `held` back or not, how many
/// rounds that took, and the rounds' whole trace.
fn covers_in_rounds(run: Run, held: Option<Hold>) -> (Vec<Vec<u8>>, u64, Vec<be_sim::Stepped>) {
    let rounds = Rounds::new(run);
    be_wasm_guest_host::thread::paced(Arc::new(rounds.clone()), || {
        let mut pump = Pump::new().paced(Arc::new(rounds.clone()));
        if let Some(held) = held {
            be_wasm_guest_host::thread::Pacer::hold(&rounds, held).unwrap();
        }
        let (holder, server) = pump.run(async {
            let [holder, server] = ["holder", "server"].map(|name| {
                guest::Instance::new(
                    capabilities(),
                    Config {
                        name: name.to_owned(),
                        ..app_config()
                    },
                )
            });
            let grant = api::Grant::Sibling(api::SiblingGrant {
                name: "shelf".to_owned(),
                server: server.op(),
            });
            holder.grant(grant).await.unwrap().unwrap();
            let told = be_wasm_capabilities_testing::command("serve shelf");
            server.send(vec![told]).await.unwrap();
            for instance in [&holder, &server] {
                instance.started().await.unwrap().unwrap();
                instance.settled().await.unwrap();
            }
            (holder, server)
        });
        let before = rounds.trace().last().map_or(0, |step| step.round);
        let holder = pump.run(async move {
            let asked = be_wasm_capabilities_testing::command("cover shelf Emma");
            holder.send(vec![asked]).await.unwrap();
            holder
        });
        let awaited = format!("holder awaits server's answer to method {:#x}", cover().id);
        pump.until(|pump| pump.server.awaited(None).contains(&awaited));
        let stepping = rounds.clone();
        let heard = pump.run(async move {
            // Not settled while its call or the answer crosses between the two, though neither
            // has a step under way: what it reports of the answer is there once it is.
            holder.settled().await.unwrap();
            let settled = stepping.trace().len();
            let heard = holder.next().await.unwrap().expect("the guest runs");
            assert_eq!(stepping.trace().len(), settled, "no step ran since");
            drop(server);
            heard
        });
        let trace = rounds.trace();
        let took = trace.last().map_or(0, |step| step.round) - before;
        (heard, took, trace)
    })
}

/// In rounds (be-sim), a call one instance makes of another crosses at the barrier of the round
/// it was made in, as a frame to a spawner does: what is heard and the rounds' trace are the same
/// one at a time and in parallel, run after run. A hold on the call holds it back as any.
#[test]
fn what_one_instance_serves_another_crosses_alike_in_rounds() {
    let expected = covers_in_rounds(Run::OneAtATime, None);
    assert_eq!(expected.0, [b"covers Emma".to_vec()]);
    for run in 0..10 {
        let way = match run % 2 {
            0 => Run::Parallel,
            _ => Run::OneAtATime,
        };
        assert_eq!(covers_in_rounds(way, None), expected, "run {run}, {way:?}");
    }
    let hold = Hold {
        guest: "holder".to_owned(),
        method: be_wasm_guest_host::thread::method_name(cover().id),
        call: 1,
        rounds: 5,
    };
    let (heard, took, _) = covers_in_rounds(Run::OneAtATime, Some(hold));
    assert_eq!(heard, expected.0);
    assert!(
        took >= expected.1 + 5,
        "held 5 rounds, it took {took} rather than {}",
        expected.1
    );
}
