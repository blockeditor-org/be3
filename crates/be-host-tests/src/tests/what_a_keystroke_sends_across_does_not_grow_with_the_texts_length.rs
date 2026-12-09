use std::collections::BTreeMap;

use super::*;

const KEYS: &str = "abcdefgh";

/// What `method`, an id on the wire, names: `package/interface#method` for one of the
/// interfaces an editor, a type module or the block stack sends on, else its number.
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
    ]
    .into_iter()
    .flatten()
    .find(|named| named.id == method)
    .map_or_else(|| format!("{method:#x}"), |named| named.name.to_owned())
}

/// The bytes each guest sent for each of `KEYS` typed into the text with the keyboard, once
/// each settled, by the guest and the method of the call each frame started or answered.
fn sent_per_key(host: &mut HostTest) -> BTreeMap<(String, String), u64> {
    host.run(&["settle"]);
    let before = host.sent();
    for key in KEYS.chars() {
        host.type_text(&key.to_string());
        host.run(&["settle"]);
    }
    let keys = KEYS.len() as u64;
    let mut per_key = BTreeMap::new();
    for ((guest, method), sent) in host.sent() {
        let since = sent - before.get(&(guest.clone(), method)).copied().unwrap_or(0);
        if since > 0 {
            *per_key.entry((guest, method_name(method))).or_insert(0) += since / keys;
        }
    }
    per_key
}

/// A keystroke into a text sends what it changed across from the editor, the text's type module
/// and the block stack to the host, not the text: the bytes each sends for a key into a short
/// text and into one of about a megabyte. The type module's save seals and sends the parts
/// that changed (`BlockContent::saved`), about one in the long text.
#[test]
fn what_a_keystroke_sends_across_does_not_grow_with_the_texts_length() {
    const PUBLISH: (&str, &str) = ("be3.text", "be3:block-type/host#publish");
    const SEARCH_TEXT: &str = "be3:block-type/replicas#search_text";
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
    let report = |sent: &BTreeMap<(String, String), u64>| {
        sent.iter()
            .map(|((guest, method), bytes)| format!("  {guest} {method}: {bytes}"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    println!("bytes sent per key into a short text:\n{}", report(&short));
    println!(
        "bytes sent per key into a text of a megabyte:\n{}",
        report(&long)
    );
    let published = long
        .get(&(PUBLISH.0.to_owned(), PUBLISH.1.to_owned()))
        .copied()
        .unwrap_or(0);
    // Each save is indexed once, though a local account's device queues it twice.
    let searched = long
        .get(&(PUBLISH.0.to_owned(), SEARCH_TEXT.to_owned()))
        .copied()
        .unwrap_or(0);
    assert!(
        searched < 3 * 1_000_000 / 2,
        "a key into a text of a megabyte has its text read for search more than once: {searched} bytes"
    );
    assert!(
        published < 128 * 1024,
        "a key into a text of a megabyte publishes {published} bytes, not only the parts it changed"
    );
    host.close();
}
