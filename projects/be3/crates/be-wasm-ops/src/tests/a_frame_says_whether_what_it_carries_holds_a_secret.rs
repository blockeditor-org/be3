use std::collections::{BTreeMap, BTreeSet};

use super::*;

/// A code of which only one but 0 is a secret.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen, secret = |code| code.0 != 0)]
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

/// However deep the secret is, and whatever the frame is; and one side hands on what another
/// sent it as a secret, alone or among others, with no sight of what is in it.
#[test]
fn a_frame_says_whether_what_it_carries_holds_a_secret() {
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
    for (code, secret) in [(Code(0), false), (Code(7), true)] {
        for value in nested(code) {
            let carried = Carried::of(&value);
            assert_eq!(is_secret(&carried.alone()), secret, "{value:?}");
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
    let (started, answered) = sent(Code(7));
    let (plain, answered_plain) = sent(Code(0));
    assert!(is_secret(&started[0]) && is_secret(&answered[0]));
    assert!(!is_secret(&plain[0]) && !is_secret(&answered_plain[0]));
    assert!(is_secret(&unparented_start(&started[0]).unwrap()));

    let relayed = |frames: Vec<Vec<u8>>| is_secret(&Carried::of(&Frames(frames)).alone());
    assert!(relayed(vec![plain[0].clone(), answered[0].clone()]));
    assert!(!relayed(vec![plain[0].clone(), answered_plain[0].clone()]));
}
