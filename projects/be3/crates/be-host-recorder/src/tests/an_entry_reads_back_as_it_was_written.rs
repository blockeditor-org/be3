use std::time::Duration;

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
    };
    let answered = |answer| Entry::Answered {
        import: 0xdead_beef,
        tag: 0x1234,
        answer,
    };
    let entries = [
        Entry::Memory(vec![1, 2, 3].into()),
        Entry::Open(vec![vec![4; 9], Vec::new()]),
        Entry::Delivered(vec![vec![1; 300].into(), Vec::new().into()]),
        Entry::Began {
            call: Call::Shutdown,
            at: Duration::from_secs(9),
        },
        Entry::Passed(1000),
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

    let (mut reader, read) = Reader::new(written.clone()).unwrap();
    assert_eq!(read, header);
    for entry in entries {
        assert_eq!(reader.next().unwrap(), Some(entry));
    }
    assert_eq!(reader.next(), Ok(None));

    written.pop();
    let (mut reader, _) = Reader::new(written).unwrap();
    let cut = std::iter::from_fn(|| reader.next().transpose()).find(Result::is_err);
    assert!(cut.is_some());
}
