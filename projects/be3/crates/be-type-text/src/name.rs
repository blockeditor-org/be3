use be_block_content::block_url::parse_block_urls;
use comrak::nodes::NodeValue;
use comrak::{Arena, Options, parse_document};

/// How much of a text its name is read from, past the blank lines it begins with: it is read anew
/// with each edit.
const HEAD: usize = 1024;

/// The first line of `text` with something to read in it, as the editor shows it: in Markdown
/// without its marks, and a link or an embed by its label. None in the first `HEAD` bytes is none.
pub(crate) fn first_line(text: impl Iterator<Item = u8>, markdown: bool) -> Option<String> {
    let head = head(text);
    match markdown {
        true => first_line_of_markdown(&head),
        false => readable(&head).map(str::to_owned),
    }
}

/// The start of `text`, whole lines of it, or of its first line whole characters.
fn head(text: impl Iterator<Item = u8>) -> String {
    let mut head = Vec::new();
    for byte in text {
        head.push(byte);
        if byte == b'\n' && head.iter().all(u8::is_ascii_whitespace) {
            head.clear();
        }
        if head.len() > HEAD {
            let end = match head[..HEAD].iter().rposition(|byte| *byte == b'\n') {
                Some(newline) => newline,
                None => (0..=HEAD)
                    .rev()
                    .find(|at| head[*at] & 0xc0 != 0x80)
                    .unwrap_or_default(),
            };
            head.truncate(end);
            break;
        }
    }
    String::from_utf8_lossy(&head).into_owned()
}

fn first_line_of_markdown(head: &str) -> Option<String> {
    // The editor shows a block's URL as the block, whose name a text does not know.
    let mut text = head.to_owned();
    for url in parse_block_urls(head.as_bytes()).into_iter().rev() {
        text.replace_range(url.range, "");
    }
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.table = true;
    options.extension.strikethrough = true;
    options.extension.tasklist = true;
    let root = parse_document(&arena, &text, &options);
    let mut line = String::new();
    for node in root.descendants() {
        let value = &node.data().value;
        match value {
            NodeValue::Text(text) => line.push_str(text),
            NodeValue::Code(code) => line.push_str(&code.literal),
            NodeValue::HtmlInline(tag) => line.push_str(tag),
            NodeValue::TableCell => line.push(' '),
            _ if value.block() || matches!(value, NodeValue::SoftBreak | NodeValue::LineBreak) => {
                if let Some(line) = readable(&line) {
                    return Some(line.to_owned());
                }
                line.clear();
                line.push_str(match value {
                    NodeValue::CodeBlock(code) => &code.literal,
                    NodeValue::HtmlBlock(html) => &html.literal,
                    _ => "",
                });
            }
            _ => {}
        }
    }
    readable(&line).map(str::to_owned)
}

/// The first line of `lines` with something in it but the box of a task yet to be named, which is
/// text to a parser of Markdown.
fn readable(lines: &str) -> Option<&str> {
    lines
        .lines()
        .map(str::trim)
        .find(|line| !matches!(*line, "" | "[ ]" | "[x]" | "[X]"))
}
