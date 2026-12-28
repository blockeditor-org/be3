use be_sdk_type_guest::DocumentFile;

use super::*;

/// So a build that does know it highlights it, and it leaves as the file it came as.
#[test]
fn a_file_in_a_language_no_build_knows_keeps_its_extension() {
    let kind = |name: &str| {
        let made = TextBlock::from_file(None, name, b"x".to_vec(), 0).expect("text is taken");
        let read = TextContent::decode(&made.encode()).expect("it reads");
        TextBlock::file_type(&read)
    };
    assert_eq!(kind("tool.py"), ("py".to_owned(), "text/plain"));
    assert_eq!(kind("Main.RS"), ("rs".to_owned(), "text/x-rust"));
    assert_eq!(kind("main.c++"), ("c++".to_owned(), "text/plain"));
    assert_eq!(kind("a.code-workspace").0, "code-workspace");
    assert_eq!(kind("notes.md"), ("md".to_owned(), "text/markdown"));
    assert_eq!(kind("notes.markdown").0, "markdown");
    // What is no name of a language: none, and what follows a dot in a sentence.
    assert_eq!(kind("LICENSE"), ("txt".to_owned(), "text/plain"));
    assert_eq!(kind("v1.2 of it").0, "txt");
}
