use super::*;

const ROW: &str = "#picker.content.";

#[test]
fn goes_to_a_text_by_a_word_inside_it() {
    // The test writes a text, closes its tab, and waits for the search index to take it
    // in; Ctrl+K's picker lists the text by a word inside it, the text around the
    // word under its name, and opens it.
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("Orchard notes");
    host.key("Enter");
    host.type_text("Quinces ripen late in the autumn");
    // The session seals once it has been quiet a while, and the seal is what gets indexed.
    host.pause(60_000);
    host.run(&["settle"]);
    host.click("#dock.tab.2.close");
    // My files names its search index once its own edits are sealed, which takes another
    // quiet while; the text is indexed then.
    host.pause(60_000);
    host.run(&["settle"]);
    host.run(&["settle"]);
    assert_eq!(host.count("Tab \"Orchard notes\""), 0, "the text is closed");

    // Nothing is open any more, and the keyboard is where the person can go on.
    host.key("ctrl+k");
    host.wait("#picker.search");
    host.type_text("quinc");
    host.run(&["settle"]);
    host.wait("ripen late");
    let rows: Vec<String> = host
        .tree()
        .lines()
        .filter_map(|line| {
            let at = line.find(ROW)?;
            Some(line[at + ROW.len()..].split_whitespace().next()?.to_owned())
        })
        .collect();
    assert_eq!(
        rows.len(),
        1,
        "the picker lists the text by its word: {rows:?}"
    );
    host.snapshot("the_picker_lists_a_text_by_a_word_inside_it");
    host.key("Enter");
    host.gone("#picker.search");
    host.run(&["settle"]);
    assert_eq!(
        host.count("Tab \"Orchard notes\""),
        1,
        "the text opens again"
    );
    // It opens at the hit, which its editor is told once open (`editor-event.reveal`): the word
    // the picker found shows selected.
    host.snapshot("a_text_opens_at_the_word_the_picker_found");
    host.close();
}
