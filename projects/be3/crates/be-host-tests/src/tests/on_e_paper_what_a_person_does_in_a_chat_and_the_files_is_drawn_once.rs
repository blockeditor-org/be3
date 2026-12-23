use super::*;

/// As with a text, and the files pane's rows renamed and filtered.
#[test]
fn on_e_paper_what_a_person_does_in_a_chat_and_the_files_is_drawn_once() {
    let mut host = epaper(None);
    work_in_a_chat_and_the_files(&mut host);
    host.close();
}
