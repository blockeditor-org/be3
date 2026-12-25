use std::collections::BTreeMap;

use super::*;

const KEYS: &str = "abcdefgh";

/// What `method`, an id on the wire, names: `package/interface#method` for one of the
/// interfaces an editor, a type module, the block stack or the root sends on, else its number.
fn method_name(method: Option<be_wasm_ops::MethodId>) -> String {
    let Some(method) = method else {
        return "(unknown)".to_owned();
    };
    [
        be_sdk_api::app::METHODS,
        be_sdk_api::blocks::METHODS,
        be_sdk_api::host::METHODS,
        be_sdk_type_api::host::METHODS,
        be_sdk_type_api::replicas::METHODS,
        be_wasm_stack_api::stack::METHODS,
        be_wasm_root_api::host::METHODS,
        be_wasm_root_api::frames::METHODS,
        be_wasm_root_api::input::METHODS,
        be_wasm_sandbox_api::sandbox::METHODS,
    ]
    .into_iter()
    .flatten()
    .find(|named| named.id == method)
    .map_or_else(|| format!("{method:#x}"), |named| named.name.to_owned())
}

/// The frames the program ran for a command, less drive's own (`frames`): under `step on`,
/// drive runs one frame of its own for `frames` and one to see the program settled.
fn frames_of(host: &mut HostTest) -> u64 {
    const DRIVES_OWN: u64 = 2;
    let frames = host.run(&["frames"]);
    let counted: u64 = frames
        .lines()
        .find_map(|line| line.strip_prefix("window: "))
        .and_then(|rest| rest.split(' ').next())
        .and_then(|count| count.parse().ok())
        .unwrap_or_else(|| panic!("drive counts the window's frames:\n{frames}"));
    counted.saturating_sub(DRIVES_OWN)
}

/// The bytes each guest sent for each of `KEYS` typed into the text with the keyboard, once
/// each settled, by the guest and the method of the call each frame started or answered, and
/// the frames each key took. Under `step on`, so each frame runs only once what the last asked
/// of the apps and the block store is done: what runs beside them takes no frames of its own,
/// however long it takes.
fn sent_per_key(host: &mut HostTest) -> (BTreeMap<(String, String), u64>, u64) {
    host.run(&["step", "on"]);
    // A key first, so what the text's first edit since it changed whole sends once (its
    // accessibility tree laid out anew) is not counted as each key's.
    host.type_text(" ");
    host.run(&["settle"]);
    let before = host.sent();
    let mut frames = 0;
    for key in KEYS.chars() {
        frames_of(host);
        host.type_text(&key.to_string());
        frames += frames_of(host);
    }
    host.run(&["step", "off"]);
    let keys = KEYS.len() as u64;
    let mut per_key = BTreeMap::new();
    for ((guest, method), sent) in host.sent() {
        let since = sent - before.get(&(guest.clone(), method)).copied().unwrap_or(0);
        if since > 0 {
            *per_key.entry((guest, method_name(method))).or_insert(0) += since / keys;
        }
    }
    (per_key, frames)
}

/// A keystroke into a text sends what it changed across from the editor, the text's type module
/// and the block stack to the host, not the text: the bytes each sends for a key into a short
/// text and into one of about a megabyte. The type module's save seals and sends the parts
/// that changed (`BlockContent::saved`), and its search text answers only theirs
/// (`TextBlock::search_text_in`), about one each in the long text; its editor's frames
/// describe what changed of its accessibility tree, the text's value as its edit
/// (`be_sdk_api::SentTree`).
#[test]
fn what_a_keystroke_sends_across_does_not_grow_with_the_texts_length() {
    const TEXT: &str = "be3.text";
    const PUBLISH: &str = "be3:block-type/host#publish";
    const SEARCH_TEXT: &str = "be3:block-type/replicas#search_text";
    const LAID_OUT: &str = "be3:app/host#laid_out";
    const FRAME: &str = "be3:root/frames#frame";
    /// The most a part of a text's stored form holds (be-block-model's `parts::MAX`).
    const PART: u64 = 64 * 1024;
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("Notes");
    host.key("enter");
    host.type_text("short ");
    host.wait("Notes");
    let (short, short_frames) = sent_per_key(&mut host);
    let line = "a line of words that a long text holds many thousands of\n";
    let long = line.repeat(1_000_000 / line.len());
    host.run(&["clipboard", &long]);
    host.key("ctrl+v");
    let (long, long_frames) = sent_per_key(&mut host);
    let report = |sent: &BTreeMap<(String, String), u64>| {
        sent.iter()
            .map(|((guest, method), bytes)| format!("  {guest} {method}: {bytes}"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    println!(
        "frames for {} keys into a short text: {short_frames}, into a long one: {long_frames}",
        KEYS.len()
    );
    println!("bytes sent per key into a short text:\n{}", report(&short));
    println!(
        "bytes sent per key into a text of a megabyte:\n{}",
        report(&long)
    );
    // What a key sends of the text's saves and search text: its part, not the text, so at
    // most a part or two more into the long text than into the short one; and of its frames'
    // layout and accessibility tree, the editor's and the root's, what it changed
    // (`SentTree`), not the text the tree holds, nor what the frame left as it was.
    for (guest, method, more) in [
        (TEXT, PUBLISH, 2 * PART),
        (TEXT, SEARCH_TEXT, 2 * PART),
        (TEXT, LAID_OUT, 4 * 1024),
        ("root", FRAME, 4 * 1024),
    ] {
        let sent = |per_key: &BTreeMap<(String, String), u64>| {
            per_key
                .get(&(guest.to_owned(), method.to_owned()))
                .copied()
                .unwrap_or(0)
        };
        let (short, long) = (sent(&short), sent(&long));
        assert!(
            short > 0 && long < short + more,
            "a key has {guest} send {long} bytes of {method} into a text of a megabyte, {short} into a short one"
        );
    }
    // Nor does a key take more frames: what grows with the text (sealing it whole,
    // projects/be3/plans/host_as_platform_adapter.md) runs beside them.
    assert!(
        long_frames <= short_frames + KEYS.len() as u64,
        "{} keys took {long_frames} frames into a text of a megabyte, {short_frames} into a short one",
        KEYS.len()
    );
    host.close();
}
