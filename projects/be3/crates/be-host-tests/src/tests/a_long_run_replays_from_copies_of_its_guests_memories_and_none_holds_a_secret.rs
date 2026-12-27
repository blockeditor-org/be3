use be_host_recorder::Header;

use super::{
    no_file_of_a_recording_holds_a_secret::{holding, paste},
    what_a_host_records_of_its_guests_replays_in_a_process_of_its_own::replayed,
    *,
};

/// Whether the recording begins with a copy of its guest's memory.
fn copied(recording: &[u8]) -> bool {
    let header = Header::read(recording.to_vec()).expect("a header");
    header.from.is_some()
}

#[test]
fn a_long_run_replays_from_copies_of_its_guests_memories_and_none_holds_a_secret() {
    let mut host = HostTest::start(Options {
        gpu: true,
        reports: true,
        copies: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    let long_run = |recordings: &[(String, Vec<u8>)]| {
        ["root", "be3.text"].iter().all(|name| {
            let of = recordings.iter().find(|(guest, _)| guest == name);
            of.is_some_and(|(_, recording)| copied(recording))
        })
    };
    let mut recordings = host.recordings();
    for line in 0.. {
        if long_run(&recordings) {
            break;
        }
        assert!(line < 60, "their memories are not copied");
        host.type_text(&format!("Line {line} "));
        host.key("enter");
        host.run(&["scroll", "#text.surface", "-40"]);
        recordings = host.recordings();
    }
    for (guest, recording) in recordings {
        let ran = replayed(recording);
        let (steps, _) = ran.unwrap_or_else(|why| panic!("{guest}: {why}"));
        println!("{guest}: {steps} steps");
    }

    host.click("#file-tree.host-menu");
    host.click("#host.menu.accounts");
    host.click("Button \"Add account\"");
    host.click("#account.custom");
    host.wait("Not recorded: root (a secret)");
    host.click("#account.gateway");
    paste(&mut host, "s3cret of the gateway");
    let holds = holding(&host, "s3cret of the gateway");
    assert_eq!(holds, Vec::<String>::new());
    host.close();
}
