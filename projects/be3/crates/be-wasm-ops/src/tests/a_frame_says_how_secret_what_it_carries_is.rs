use std::collections::{BTreeMap, BTreeSet};

use super::*;

/// A code of which one but 0 is a secret, and 1 says that one may follow.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen, secrecy = |code| match code.0 {
    0 => Secrecy::Open,
    1 => Secrecy::Ahead,
    _ => Secrecy::Held,
})]
struct Code(u32);

#[derive(Debug, Default, Schema)]
#[schema(unfrozen)]
struct Nested {
    alone: Option<Code>,
    listed: Vec<Code>,
    set: BTreeSet<Code>,
    keyed: BTreeMap<u32, Code>,
    either: Option<Either>,
    within: Option<Box<Nested>>,
}

#[derive(Debug, Schema)]
#[schema(unfrozen, closed)]
enum Either {
    Code(Code),
    Named { code: Code },
    Neither,
}

/// However deep the secret is, and whatever the frame is; and one side hands on what another sent
/// it as secret as it was, alone or among others, with no sight of what is in it.
#[test]
fn a_frame_says_how_secret_what_it_carries_is() {
    let nested = |code: Code| -> Vec<Nested> {
        let mut nested = vec![
            Nested {
                alone: Some(code),
                ..Nested::default()
            },
            Nested {
                listed: vec![Code(0), code],
                ..Nested::default()
            },
            Nested {
                set: [Code(0), code].into(),
                ..Nested::default()
            },
            Nested {
                keyed: [(1, code)].into(),
                ..Nested::default()
            },
            Nested {
                either: Some(Either::Code(code)),
                ..Nested::default()
            },
            Nested {
                either: Some(Either::Named { code }),
                ..Nested::default()
            },
        ];
        nested.push(Nested {
            within: Some(Box::new(Nested {
                listed: vec![code],
                ..Nested::default()
            })),
            either: Some(Either::Neither),
            ..Nested::default()
        });
        nested
    };
    for (code, how) in [
        (Code(0), Secrecy::Open),
        (Code(1), Secrecy::Ahead),
        (Code(7), Secrecy::Held),
    ] {
        for value in nested(code) {
            let carried = Carried::of(&value);
            assert_eq!(secrecy(&carried.alone()), how, "{value:?}");
        }
    }

    let sent = |code: Code| {
        let mut guest = Connection::new(Side::Guest);
        let mut host = Connection::new(Side::Host);
        let op = guest.start(None, method("test#told"), Carried::of(&code));
        let started = guest.take_outbound();
        host.receive(&started[0]).unwrap();
        host.complete(op, Outcome::returned(&code));
        (started, host.take_outbound())
    };
    let (held, answered) = sent(Code(7));
    let (open, answered_open) = sent(Code(0));
    let (ahead, _) = sent(Code(1));
    let how = |frames: &[Vec<u8>]| secrecy(&frames[0]);
    assert_eq!((how(&held), how(&answered)), (Secrecy::Held, Secrecy::Held));
    assert_eq!(
        (how(&open), how(&answered_open)),
        (Secrecy::Open, Secrecy::Open)
    );
    assert_eq!(how(&ahead), Secrecy::Ahead);
    assert_eq!(
        secrecy(&unparented_start(&held[0]).unwrap()),
        Secrecy::Held
    );

    let relayed = |frames: &[&Vec<Vec<u8>>]| {
        let frames = frames.iter().map(|frames| frames[0].clone()).collect();
        secrecy(&Carried::of(&Frames(frames)).alone())
    };
    assert_eq!(relayed(&[&open, &answered_open]), Secrecy::Open);
    assert_eq!(relayed(&[&open, &ahead]), Secrecy::Ahead);
    assert_eq!(relayed(&[&ahead, &answered, &open]), Secrecy::Held);
}
