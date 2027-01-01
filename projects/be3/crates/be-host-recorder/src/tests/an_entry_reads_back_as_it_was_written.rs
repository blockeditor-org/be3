use std::{borrow::Cow, time::Duration};

use super::*;
use be_wasm_canonical::List;
use be_wasm_host::tape::{Answer, Call};

#[test]
fn an_entry_reads_back_as_it_was_written() {
    let header = Header {
        name: "text".to_owned(),
        path: vec![1 << 63, 2],
        module: [7; 32],
        memory_limit: Some(1 << 30),
        at: Duration::from_micros(1_772_444_460_000_123),
        from: Some(Duration::from_secs(9)),
        presents: 300,
    };
    let answered = |answer| Entry::Answered {
        import: 0xdead_beef,
        tag: 0x1234,
        answer,
    };
    let entries = [
        Entry::Memory(vec![1, 2, 3].into()),
        Entry::Delivered(vec![
            Given::Frame(vec![1; 300].into()),
            Given::Frame(Vec::new().into()),
        ]),
        Entry::Began {
            call: Call::Shutdown,
            at: Duration::from_secs(9),
        },
        Entry::Passed(1000),
        Entry::Framed(vec![5; 200].into()),
        Entry::Shown {
            of: Duration::from_secs(8),
            at: Duration::from_secs(9),
        },
        answered(Answer::Number(u64::MAX)),
        answered(Answer::Written {
            head: vec![1, 0, 0].into(),
            lists: vec![List {
                align: 4,
                bytes: vec![9; 8],
                pointer: (0, 4),
            }]
            .into(),
        }),
        answered(Answer::Trap("no gpu".into())),
        Entry::Ended {
            hash: 0x0102_0304_0506_0708,
            took: Duration::from_micros(12),
            returned: false,
            failure: Some("it trapped".into()),
        },
    ];
    let mut written = Vec::new();
    header.write(&mut written);
    for entry in &entries {
        entry.write(&mut written);
    }

    let (mut reader, read) = Reader::new(&written).unwrap();
    assert_eq!(read, header);
    for entry in entries {
        assert_eq!(reader.next().unwrap(), Some(entry));
    }
    assert_eq!(reader.next(), Ok(None));

    let (mut reader, _) = Reader::new(&written[..written.len() - 1]).unwrap();
    let read = std::iter::from_fn(|| reader.next().unwrap()).count();
    assert_eq!(read, 9, "one cut short is the end");

    // A large frame, written before all that name it.
    let frame = vec![7; crate::large::LEAST];
    let mut written = Vec::new();
    Entry::Large(Cow::Borrowed(&frame)).write(&mut written);
    header.write(&mut written);
    Entry::Delivered(vec![Given::Large(crate::large::key(&frame))]).write(&mut written);
    let (mut reader, _) = Reader::new(&written).unwrap();
    let delivered = Entry::Delivered(vec![Given::Frame(frame.into())]);
    assert_eq!(reader.next().unwrap(), Some(delivered));
}
