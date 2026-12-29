use std::sync::Arc;

use be_sdk_beui::be_block_content::BlockContent;
use beui_text_editor_core::{Highlighter, Language, SynHlColorScope, TextBuffer};

use super::*;

/// What the editor shows of the first line of `text` that is more than marks.
fn shown(text: &str) -> Option<String> {
    let document = Arc::new(TextBuffer::new(text));
    let highlight = Highlighter::new(document, Language::Markdown).highlight();
    let mut start = 0;
    for line in text.split('\n') {
        let look = highlight.line_look(start);
        let fence = look.code_block && line.trim_start().starts_with("```");
        let read: String = line
            .char_indices()
            .map(|(at, char)| (start + at, char))
            .filter(|(at, _)| !fence && !look.marker.contains(at))
            .filter(|(at, _)| highlight.style_at(*at).color != SynHlColorScope::MarkdownSymbol)
            .map(|(_, char)| char)
            .collect();
        start += line.len() + 1;
        let words: Vec<&str> = read.split_whitespace().collect();
        if !words.is_empty() {
            return Some(words.join(" "));
        }
    }
    None
}

/// The two read Markdown with parsers of their own.
#[test]
fn a_markdown_text_is_named_as_the_editor_shows_its_first_line() {
    let canvas = block_url("http://localhost/", Uuid::from_u128(1), Uuid::from_u128(2));
    let mut different = Vec::new();
    for text in [
        "Notes\nmore",
        "\n\n  Notes",
        "# Plans for *May*",
        "#hashtag",
        "Title\n===\nmore",
        "**Bold** and `code` and ~~gone~~",
        "***both*** __strong__ _slanted_",
        "a snake_case_name * 2 ** 3",
        "2 \\* 3 \\_ 4",
        "``a ` b``",
        "- [x] Milk\n- [ ] Bread",
        "- [ ] \n- [ ] Bread",
        "- Milk",
        "- - nested",
        "1. First",
        "10) Tenth",
        "> quoted",
        "> - [ ] *quoted* task",
        "---\n\nAfter",
        "***\nAfter",
        "```rust\nfn main() {}\n```",
        "```\n# not a heading\n```",
        "    # indented *code*",
        "| Name | *Age* |\n| --- | --- |\n| Ada | 36 |",
        "[site](https://example.com) of ours",
        "![](https://example.com/a.png)\nA picture",
        "https://example.com/a_b_c",
        "1 < 2 & 3 > 2",
        "<b>html</b> inline",
        "*unfinished",
        &format!("![Canvas]({canvas})\n"),
        &format!("See [my *old* canvas]({canvas}) here"),
        &format!("- [ ] [Canvas]({canvas})"),
    ] {
        let named = TextBlock::of(text).name();
        let shown = shown(text);
        if named != shown {
            different.push(format!("{text:?}: named {named:?}, shown {shown:?}"));
        }
    }
    assert!(different.is_empty(), "{}", different.join("\n"));
}
