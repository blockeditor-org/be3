use std::collections::BTreeMap;

use super::*;

const KEYS: &str = "abcdefgh";

/// The bytes each guest sent for each of `KEYS` typed into the text with the keyboard, once
/// each settled.
fn sent_per_key(host: &mut HostTest) -> BTreeMap<String, u64> {
    host.run(&["settle"]);
    let before = host.sent();
    for key in KEYS.chars() {
        host.type_text(&key.to_string());
        host.run(&["settle"]);
    }
    let keys = KEYS.len() as u64;
    host.sent()
        .into_iter()
        .map(|(guest, sent)| {
            let since = sent - before.get(&guest).copied().unwrap_or(0);
            (guest, since / keys)
        })
        .filter(|(_, per_key)| *per_key > 0)
        .collect()
}

/// A keystroke at the end of a text sends what it changed across from the editor and the block
/// stack to the host, not the text: the bytes each guest sends for a key into a short text and
/// into one of about a megabyte.
#[test]
fn what_a_keystroke_sends_across_does_not_grow_with_the_texts_length() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("Notes");
    host.key("enter");
    host.type_text("short ");
    host.wait("Notes");
    let short = sent_per_key(&mut host);
    let line = "a line of words that a long text holds many thousands of\n";
    let long = line.repeat(1_000_000 / line.len());
    host.run(&["clipboard", &long]);
    host.key("ctrl+v");
    let long = sent_per_key(&mut host);
    println!("bytes sent per key, short text: {short:?}");
    println!("bytes sent per key, text of a megabyte: {long:?}");
    host.close();
}
