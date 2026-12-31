use std::ops::Range;
use tree_sitter_md::{MarkdownCursor, MarkdownTree};

use super::{Language, SynHlColorScope, SynHlFontFamily, SynHlStyle, SynHlTextSize};
use crate::TextChanges;
use crate::core::{is_markdown_checkbox, markdown_list_marker};
use crate::schema::{LineLook, ListMarker, TableLine, TableRow, join_neighbours};

pub(super) fn styles_in(tree: &MarkdownTree, window: Range<usize>) -> Vec<SynHlStyle> {
    let mut styles = vec![SynHlStyle::plain(SynHlColorScope::MarkdownPlainText); window.len()];
    let mut cursor = tree.walk();
    style_node(&mut cursor, &mut styles, window.start);
    styles
}

fn code_blocks(tree: &MarkdownTree) -> Vec<Range<usize>> {
    let mut blocks = Vec::new();
    let mut cursor = tree.walk();
    collect_code_blocks(&mut cursor, &mut blocks);
    blocks
}

fn looks(tree: &MarkdownTree, source: &[u8]) -> Vec<(usize, LineLook)> {
    let blocks = code_blocks(tree);
    let root = tree.block_tree().root_node();
    let mut held = Vec::new();
    let mut code = Vec::new();
    let mut start = 0;
    loop {
        let end = memchr::memchr(b'\n', &source[start..]).map_or(source.len(), |at| start + at);
        let (look, block) = line_look(root, source, &blocks, start..end);
        held.push((start, look));
        code.push(block);
        if end == source.len() {
            break;
        }
        start = end + 1;
    }
    let (lines, mut held): (Vec<_>, Vec<_>) = held.into_iter().unzip();
    join_neighbours(&mut held, &code);
    lines
        .into_iter()
        .zip(held)
        .filter(|(start, look)| *look != LineLook::at(*start))
        .collect()
}

fn skip_spaces(source: &[u8], mut at: usize, end: usize) -> usize {
    while at < end && matches!(source[at], b' ' | b'\t') {
        at += 1;
    }
    at
}

fn heading_level(node: tree_sitter::Node<'_>) -> u8 {
    let mut child = node.walk();
    let level = node
        .children(&mut child)
        .find_map(|child| match child.kind() {
            "setext_h1_underline" => Some(1),
            "setext_h2_underline" => Some(2),
            kind => kind
                .strip_prefix("atx_h")
                .and_then(|value| value.strip_suffix("_marker"))
                .and_then(|value| value.parse().ok()),
        });
    level.unwrap_or(2)
}

fn line_look(
    root: tree_sitter::Node<'_>,
    source: &[u8],
    blocks: &[Range<usize>],
    line: Range<usize>,
) -> (LineLook, Option<usize>) {
    let (start, end) = (line.start, line.end);
    let lead = skip_spaces(source, start, end);
    let reach = end + usize::from(lead == end);
    let block = blocks.iter().position(|block| {
        block.start <= end && (block.end > reach || (block.end >= source.len() && lead < end))
    });
    let code_block = block.is_some();
    let mut probe = lead;
    while probe < end && source[probe] == b'>' {
        probe = skip_spaces(source, probe + 1, end);
    }
    if lead == end {
        let look = LineLook {
            code_block,
            ..LineLook::at(start)
        };
        return (look, block);
    }
    if probe == end {
        probe = (lead..end)
            .rev()
            .find(|at| !matches!(source[*at], b' ' | b'\t'))
            .unwrap_or(lead);
    }
    let Some(node) = root.descendant_for_byte_range(probe, probe + 1) else {
        let look = LineLook {
            code_block,
            ..LineLook::at(start)
        };
        return (look, block);
    };
    let mut quote = 0;
    let mut quoted_in = Vec::new();
    let mut lists = 0_usize;
    let mut heading = None;
    let mut rule = false;
    let mut table = None;
    let mut table_row = TableRow::Body;
    let mut parent = Some(node);
    while let Some(held) = parent {
        match held.kind() {
            "block_quote" => {
                quote += 1;
                quoted_in.push(lists);
            }
            "list" => lists += 1,
            "atx_heading" | "setext_heading" if held.start_byte() >= start => {
                heading = Some(held);
            }
            "thematic_break" => rule = true,
            "pipe_table_header" => table_row = TableRow::Header,
            "pipe_table_delimiter_row" => table_row = TableRow::Delimiter,
            "pipe_table" if table.is_none() => table = Some(held.start_byte()),
            _ => {}
        }
        parent = held.parent();
    }
    // The lists within each were counted, and the outermost comes last.
    for within in &mut quoted_in {
        *within = lists - *within;
    }
    quoted_in.reverse();
    let mut at = lead;
    let mut quote_marks = 0;
    for _ in 0..quote {
        let next = skip_spaces(source, at, end);
        if next >= end || source[next] != b'>' {
            break;
        }
        quote_marks += 1;
        at = next + 1;
        if at < end && source[at] == b' ' {
            at += 1;
        }
    }
    let mut content = at;
    let first = skip_spaces(source, at, end);
    let list = (node.start_byte() <= first && first < node.end_byte())
        .then(|| list_marker(node, source))
        .flatten();
    let continues = list.is_none() && lists > 0 && !code_block;
    if let Some((_, marker_end)) = list {
        content = marker_end.min(end);
    }
    // A list's code line's spaces up to its fence's column are the list's, as a continuation
    // line's are, so they go in its marker, unseen, and its code lines up with its fence.
    let listed_code = code_block && lists > 0;
    let content = match content > lead || continues || listed_code {
        true => skip_spaces(source, content, end),
        false => content,
    };
    // A code line's spaces past its fence's column are its code's own indentation.
    let content = match block.filter(|_| list.is_none()) {
        Some(block) => {
            // A block in a list item can start at the end of the line before it.
            let fence = blocks[block].start
                + source[blocks[block].start..]
                    .iter()
                    .take_while(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n' | b'>'))
                    .count();
            let column = fence - memchr::memrchr(b'\n', &source[..fence]).map_or(0, |at| at + 1);
            // Past the quote's marks; without any, `at` is past the line's spaces.
            let prefix = match quote_marks {
                0 => start,
                _ => at,
            };
            content.min((start + column).max(prefix))
        }
        None => content,
    };
    let marker = match content > lead || ((continues || listed_code) && content > start) {
        true => start..content,
        false => start..start,
    };
    let top = quote == 0 && lists == 0;
    let hang = match heading {
        Some(heading) if top && heading.kind() == "atx_heading" => {
            heading.child(0).map_or(start..start, |mark| {
                start..skip_spaces(source, mark.end_byte(), end)
            })
        }
        _ => start..start,
    };
    let look = LineLook {
        marker,
        list: list.map(|(list, _)| list),
        depth: match (list.is_some() || continues, code_block) {
            (true, _) => lists.saturating_sub(1),
            (false, true) => lists,
            (false, false) => 0,
        },
        continues,
        quote,
        quote_marks,
        quoted_in,
        code_block,
        heading: heading.map_or(0, heading_level),
        rule,
        hang,
        table: table.map(|start| TableLine {
            row: table_row,
            start,
            last: false,
        }),
        ..LineLook::default()
    };
    (look, block)
}

fn list_marker(node: tree_sitter::Node<'_>, source: &[u8]) -> Option<(ListMarker, usize)> {
    let kind = node.kind();
    let bullet = matches!(
        kind,
        "list_marker_minus" | "list_marker_plus" | "list_marker_star"
    );
    let number = matches!(kind, "list_marker_dot" | "list_marker_parenthesis");
    if !bullet && !number {
        return None;
    }
    if let Some(task) = node.next_sibling()
        && let checked @ ("task_list_marker_checked" | "task_list_marker_unchecked") = task.kind()
    {
        let checked = checked == "task_list_marker_checked";
        return Some((ListMarker::Check(checked), task.end_byte()));
    }
    let marker = match bullet {
        true => ListMarker::Bullet,
        false => {
            let text = &source[node.start_byte()..node.end_byte()];
            let digits = text.iter().take_while(|byte| byte.is_ascii_digit()).count();
            let number = std::str::from_utf8(&text[..digits])
                .ok()
                .and_then(|digits| digits.parse().ok())
                .unwrap_or_default();
            ListMarker::Number(number)
        }
    };
    Some((marker, node.end_byte()))
}

fn collect_code_blocks(cursor: &mut MarkdownCursor<'_>, blocks: &mut Vec<Range<usize>>) {
    let node = cursor.node();
    if matches!(node.kind(), "fenced_code_block" | "indented_code_block") {
        blocks.push(node.start_byte()..node.end_byte());
        return;
    }
    if cursor.goto_first_child() {
        loop {
            collect_code_blocks(cursor, blocks);
            if !cursor.goto_next_sibling() {
                break;
            }
        }
        cursor.goto_parent();
    }
}

fn style_node(cursor: &mut MarkdownCursor<'_>, styles: &mut [SynHlStyle], offset: usize) {
    let node = cursor.node();
    let window_end = offset + styles.len();
    if node.end_byte() < offset || node.start_byte() >= window_end {
        return;
    }
    let range = node.start_byte().clamp(offset, window_end) - offset
        ..node.end_byte().clamp(offset, window_end) - offset;
    let kind = node.kind();
    let parent_kind = node.parent().map(|parent| parent.kind());

    let contextual_symbol = match kind {
        "[" | "]" => parent_kind.is_some_and(|parent| {
            matches!(
                parent,
                "image"
                    | "inline_link"
                    | "shortcut_link"
                    | "collapsed_reference_link"
                    | "full_reference_link"
            )
        }),
        "(" | ")" => parent_kind.is_some_and(|parent| matches!(parent, "image" | "inline_link")),
        "!" => parent_kind == Some("image"),
        "|" => parent_kind.is_some_and(|parent| parent.starts_with("pipe_table")),
        "~" => parent_kind == Some("strikethrough"),
        _ => false,
    };
    if contextual_symbol {
        for style in &mut styles[range.clone()] {
            set_symbol(style);
        }
    }

    match kind {
        "strong_emphasis" => {
            for style in &mut styles[range.clone()] {
                style.bold = true;
            }
        }
        "emphasis" => {
            for style in &mut styles[range.clone()] {
                style.italic = true;
            }
        }
        "strikethrough" => {
            for style in &mut styles[range.clone()] {
                style.strikethrough = true;
            }
        }
        "atx_heading" => {
            let level = node
                .child(0)
                .and_then(|marker| marker.kind().strip_prefix("atx_h"))
                .and_then(|value| value.strip_suffix("_marker"))
                .and_then(|value| value.parse().ok())
                .unwrap_or(6);
            set_heading(&mut styles[range.clone()], level);
        }
        "setext_heading" => {
            let mut child = node.walk();
            let level = node
                .children(&mut child)
                .find_map(|child| match child.kind() {
                    "setext_h1_underline" => Some(1),
                    "setext_h2_underline" => Some(2),
                    _ => None,
                })
                .unwrap_or(2);
            set_heading(&mut styles[range.clone()], level);
        }
        "pipe_table_header" => {
            for style in &mut styles[range.clone()] {
                style.bold = true;
            }
        }
        "code_span" | "indented_code_block" | "code_fence_content" => {
            for style in &mut styles[range.clone()] {
                style.color = SynHlColorScope::MarkdownCode;
                style.family = SynHlFontFamily::Monospace;
                style.size = SynHlTextSize::Body;
                style.bold = false;
                style.italic = false;
                style.code = kind == "code_span";
            }
        }
        "info_string" => {
            for style in &mut styles[range.clone()] {
                style.color = SynHlColorScope::MarkdownLink;
                style.family = SynHlFontFamily::Monospace;
            }
        }
        "link_text" | "link_label" | "image_description" | "uri_autolink" | "email_autolink" => {
            for style in &mut styles[range.clone()] {
                style.color = SynHlColorScope::MarkdownLink;
            }
        }
        "link_destination" | "link_title" => {
            for style in &mut styles[range.clone()] {
                set_symbol(style);
            }
        }
        "backslash_escape" => {
            if node.start_byte() >= offset
                && let Some(style) = styles.get_mut(range.start)
            {
                set_symbol(style);
            }
        }
        "block_continuation" => {
            let code = matches!(
                parent_kind,
                Some("indented_code_block" | "fenced_code_block" | "code_fence_content")
            );
            for style in &mut styles[range.clone()] {
                set_symbol(style);
                if code {
                    style.family = SynHlFontFamily::Monospace;
                }
            }
        }
        "block_quote_marker"
        | "list_marker_plus"
        | "list_marker_minus"
        | "list_marker_star"
        | "emphasis_delimiter"
        | "code_span_delimiter"
        | "fenced_code_block_delimiter"
        | "list_marker_dot"
        | "list_marker_parenthesis"
        | "task_list_marker_checked"
        | "task_list_marker_unchecked"
        | "thematic_break"
        | "setext_h1_underline"
        | "setext_h2_underline"
        | "pipe_table_delimiter_row"
        | "pipe_table_delimiter_cell"
        | "pipe_table_align_left"
        | "pipe_table_align_right"
        | "hard_line_break"
        | "atx_h1_marker"
        | "atx_h2_marker"
        | "atx_h3_marker"
        | "atx_h4_marker"
        | "atx_h5_marker"
        | "atx_h6_marker" => {
            for style in &mut styles[range.clone()] {
                set_symbol(style);
            }
        }
        _ => {}
    }

    if cursor.goto_first_child() {
        loop {
            style_node(cursor, styles, offset);
            if !cursor.goto_next_sibling() {
                break;
            }
        }
        cursor.goto_parent();
    }
}

fn set_heading(styles: &mut [SynHlStyle], level: u8) {
    for style in styles {
        style.bold = true;
        style.size = SynHlTextSize::Heading(level.clamp(1, 6));
    }
}

fn set_symbol(style: &mut SynHlStyle) {
    *style = SynHlStyle::plain(SynHlColorScope::MarkdownSymbol);
}

pub(super) fn collect_chain(
    cursor: &mut MarkdownCursor<'_>,
    start: usize,
    end: usize,
    result: &mut Vec<(usize, usize)>,
) {
    let node = cursor.node();
    if node.start_byte() > start || node.end_byte() < end {
        return;
    }
    result.push((node.start_byte(), node.end_byte()));
    if cursor.goto_first_child() {
        loop {
            collect_chain(cursor, start, end, result);
            if !cursor.goto_next_sibling() {
                break;
            }
        }
        cursor.goto_parent();
    }
}

pub(super) const WINDOW_TARGET: usize = 1024;
const WINDOW_REACH: usize = 4 * 1024;

pub(super) struct MarkdownWindow {
    pub(super) len: usize,
    pub(super) styles: Vec<SynHlStyle>,
    pub(super) looks: Vec<(usize, LineLook)>,
}

pub(super) fn fences(bytes: &[u8]) -> Vec<Range<usize>> {
    let mut fences = Vec::new();
    let mut open: Option<(usize, u8, usize)> = None;
    let mut start = 0;
    while start < bytes.len() {
        let end = memchr::memchr(b'\n', &bytes[start..])
            .map_or(bytes.len(), |newline| start + newline + 1);
        let line = &bytes[start..end];
        let indent = line.iter().take_while(|byte| **byte == b' ').count();
        if indent <= 3 {
            let marker = line.get(indent).copied();
            let run = line[indent..]
                .iter()
                .take_while(|byte| Some(**byte) == marker)
                .count();
            if matches!(marker, Some(b'`' | b'~')) && run >= 3 {
                let marker = marker.unwrap_or(b'`');
                match open {
                    None => open = Some((start, marker, run)),
                    Some((opened, wanted, length)) if wanted == marker && run >= length => {
                        if line[indent + run..].iter().all(u8::is_ascii_whitespace) {
                            fences.push(opened..end);
                            open = None;
                        }
                    }
                    Some(_) => {}
                }
            }
        }
        start = end;
    }
    if let Some((opened, _, _)) = open {
        fences.push(opened..bytes.len());
    }
    fences
}

fn fence_at(fences: &[Range<usize>], index: usize) -> Option<&Range<usize>> {
    let found = fences.partition_point(|fence| fence.end <= index);
    fences.get(found).filter(|fence| fence.start <= index)
}

fn is_blank_line_start(bytes: &[u8], index: usize) -> bool {
    (index == 0 || bytes[index - 1] == b'\n')
        && bytes[index..]
            .iter()
            .take_while(|byte| **byte != b'\n')
            .all(u8::is_ascii_whitespace)
}

fn line_start_before(bytes: &[u8], index: usize) -> usize {
    memchr::memrchr(b'\n', &bytes[..index]).map_or(0, |newline| newline + 1)
}

fn line_end_after(bytes: &[u8], index: usize) -> usize {
    memchr::memchr(b'\n', &bytes[index.min(bytes.len())..])
        .map_or(bytes.len(), |newline| index + newline + 1)
}

pub(super) fn touched_lines(bytes: &[u8], touched: &Range<usize>) -> Range<usize> {
    line_start_before(bytes, touched.start)..line_end_after(bytes, touched.end)
}

fn is_fence_line(line: &[u8]) -> bool {
    let indent = line.iter().take_while(|byte| **byte == b' ').count();
    let Some(marker @ (b'`' | b'~')) = line.get(indent).copied() else {
        return false;
    };
    indent <= 3
        && line[indent..]
            .iter()
            .take_while(|byte| **byte == marker)
            .count()
            >= 3
}

fn has_fence_line(bytes: &[u8]) -> bool {
    bytes.split(|byte| *byte == b'\n').any(is_fence_line)
}

pub(super) fn shifted_fences(
    old_bytes: &[u8],
    old_fences: &[Range<usize>],
    bytes: &[u8],
    changes: &TextChanges,
) -> Vec<Range<usize>> {
    let fenced = |bytes: &[u8], touched| has_fence_line(&bytes[touched_lines(bytes, touched)]);
    let mut changed = changes.iter();
    if changed.any(|change| fenced(old_bytes, &change.old) || fenced(bytes, &change.new)) {
        return fences(bytes);
    }
    let shifted: Option<Vec<Range<usize>>> = old_fences
        .iter()
        .map(|fence| Some(changes.moved(fence.start)?..changes.moved(fence.end)?))
        .collect();
    shifted.unwrap_or_else(|| fences(bytes))
}

fn boundary_before(bytes: &[u8], fences: &[Range<usize>], from: usize) -> usize {
    let mut at = line_start_before(bytes, from);
    let limit = from.saturating_sub(WINDOW_REACH);
    loop {
        if let Some(fence) = fence_at(fences, at) {
            at = fence.start;
        }
        if at == 0 || (is_blank_line_start(bytes, at) && fence_at(fences, at).is_none()) {
            return at;
        }
        if at <= limit {
            let cut = line_start_before(bytes, from);
            return fence_at(fences, cut).map_or(cut, |fence| fence.start);
        }
        at = line_start_before(bytes, at - 1);
    }
}

fn boundary_after(bytes: &[u8], fences: &[Range<usize>], from: usize) -> usize {
    let mut at = from.min(bytes.len());
    at = bytes[at..]
        .iter()
        .position(|byte| *byte == b'\n')
        .map_or(bytes.len(), |newline| at + newline + 1);
    let limit = from.saturating_add(WINDOW_REACH);
    loop {
        if let Some(fence) = fence_at(fences, at) {
            at = fence.end;
        }
        if at >= bytes.len() || (is_blank_line_start(bytes, at) && fence_at(fences, at).is_none()) {
            return at.min(bytes.len());
        }
        if at >= limit {
            return at;
        }
        at = bytes[at..]
            .iter()
            .position(|byte| *byte == b'\n')
            .map_or(bytes.len(), |newline| at + newline + 1);
    }
}

pub(super) fn window_range(
    bytes: &[u8],
    fences: &[Range<usize>],
    around: Range<usize>,
) -> Range<usize> {
    let start = boundary_before(
        bytes,
        fences,
        around.start.saturating_sub(WINDOW_TARGET / 2),
    );
    let end = boundary_after(bytes, fences, around.end.saturating_add(WINDOW_TARGET / 2));
    start..end.max(around.end.min(bytes.len()))
}

/// A text as the parser is given it, which differs from the source where that reads what a person
/// has yet to finish as something else.
struct Given {
    /// Where the source has nothing for a letter the text has: at the end of a line, in order.
    letters: Vec<usize>,
    tree: MarkdownTree,
    text: Vec<u8>,
}

impl Given {
    fn new(source: &[u8]) -> Option<Self> {
        let mut text = Vec::with_capacity(source.len() + 1);
        let mut letters = Vec::new();
        let mut above = false;
        for line in source.split_inclusive(|byte| *byte == b'\n') {
            let words = line.strip_suffix(b"\n").unwrap_or(line);
            let words = words.strip_suffix(b"\r").unwrap_or(words);
            text.extend_from_slice(words);
            if names_nothing(words, above) {
                letters.push(text.len() - letters.len());
                text.push(b'x');
            }
            text.extend_from_slice(&line[words.len()..]);
            above = !words.trim_ascii().is_empty();
        }
        // CommonMark ends a line at the end of the input as at a newline, but tree-sitter-md reads
        // a last line without one as something else: `---`, `***`, a setext underline, a closing
        // fence or a table's delimiter row as a paragraph, and `# a` or `- [ ] ` as an error.
        if text.last().is_some_and(|last| *last != b'\n') {
            text.push(b'\n');
        }
        let tree = tree_sitter_md::MarkdownParser::default().parse(&text, None)?;
        Some(Self {
            letters,
            tree,
            text,
        })
    }

    /// Where in the source `at` in the text is.
    fn source(&self, at: usize) -> usize {
        let letters = self.letters.iter().enumerate();
        at - letters
            .take_while(|(before, letter)| *letter + before < at)
            .count()
    }

    /// Where in the text `at` in the source is.
    fn text(&self, at: usize) -> usize {
        at + self.letters.partition_point(|letter| *letter < at)
    }
}

/// Whether `line` is a list's marker with nothing after it yet, which is no item to the parser: it
/// reads `- a` with `  - ` under it as a heading, `1. ` there as more words, and `- [ ] ` as text in
/// brackets. An item that names nothing yet looks as it will once it does.
fn names_nothing(line: &[u8], under_words: bool) -> bool {
    let marks = line
        .iter()
        .take_while(|byte| matches!(byte, b' ' | b'\t' | b'>'));
    let start = marks.count();
    markdown_list_marker(line, start).is_some_and(|marker| {
        let task = is_markdown_checkbox(&line[start..]);
        (task || under_words) && line[start + marker.len..].trim_ascii().is_empty()
    })
}

pub(super) fn parse_window(source: &[u8]) -> MarkdownWindow {
    let Some(given) = Given::new(source) else {
        return MarkdownWindow {
            styles: vec![SynHlStyle::plain(SynHlColorScope::MarkdownPlainText); source.len()],
            len: source.len(),
            looks: Vec::new(),
        };
    };
    let mut styles = styles_in(&given.tree, 0..given.text.len());
    highlight_code(&given.tree, &given.text, &mut styles);
    let mut letters = given.letters.iter().enumerate().peekable();
    let mut at = 0;
    styles.retain(|_| {
        let letter = letters.next_if(|(before, letter)| **letter + before == at);
        at += 1;
        letter.is_none()
    });
    styles.truncate(source.len());
    let looks = looks(&given.tree, &given.text)
        .into_iter()
        .map(|(start, look)| {
            let range = |range: &Range<usize>| given.source(range.start)..given.source(range.end);
            let look = LineLook {
                marker: range(&look.marker),
                hang: range(&look.hang),
                table: look.table.map(|table| TableLine {
                    start: given.source(table.start),
                    ..table
                }),
                ..look
            };
            (given.source(start), look)
        })
        // The line the added newline opens is not in `source`.
        .filter(|(start, _)| *start <= source.len())
        .collect();
    MarkdownWindow {
        len: source.len(),
        styles,
        looks,
    }
}

/// Colors the contents of each fenced code block whose info string names a language with a
/// highlighter (`Language::for_code_block`; the first word, so `rust,ignore` is Rust) as that
/// language, leaving its font as code's. One cursor walks the block tree.
fn highlight_code(tree: &MarkdownTree, source: &[u8], styles: &mut [SynHlStyle]) {
    let mut cursor = tree.block_tree().walk();
    loop {
        let node = cursor.node();
        let descend = node.kind() != "fenced_code_block";
        if !descend {
            let mut language = None;
            let mut content = None;
            if cursor.goto_first_child() {
                loop {
                    let child = cursor.node();
                    match child.kind() {
                        "info_string" => {
                            language = std::str::from_utf8(&source[child.byte_range()])
                                .ok()
                                .and_then(|info| {
                                    info.split(|c: char| c.is_whitespace() || c == ',')
                                        .find(|word| !word.is_empty())
                                })
                                .and_then(Language::for_code_block);
                        }
                        "code_fence_content" => content = Some(child.byte_range()),
                        _ => {}
                    }
                    if !cursor.goto_next_sibling() {
                        break;
                    }
                }
                cursor.goto_parent();
            }
            if let (Some(language), Some(range)) = (language, content) {
                let colors = super::decorations(language, &source[range.clone()]);
                for (style, color) in styles[range].iter_mut().zip(colors) {
                    if style.color == SynHlColorScope::MarkdownCode {
                        style.color = color.color;
                    }
                }
            }
        }
        if descend && cursor.goto_first_child() {
            continue;
        }
        loop {
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return;
            }
        }
    }
}

pub(super) fn chain(
    bytes: &[u8],
    fences: &[Range<usize>],
    start: usize,
    end: usize,
) -> Vec<(usize, usize)> {
    let range = window_range(bytes, fences, start..end);
    let Some(given) = Given::new(&bytes[range.clone()]) else {
        return Vec::new();
    };
    let document_len = range.len();
    let local_start = (start - range.start).min(document_len);
    let local_end = if start == end {
        (local_start + 1).min(document_len)
    } else {
        (end - range.start).min(document_len)
    };
    let mut result = Vec::new();
    let mut cursor = given.tree.walk();
    let (text_start, text_end) = (given.text(local_start), given.text(local_end));
    collect_chain(&mut cursor, text_start, text_end, &mut result);
    result.reverse();
    let mut chain: Vec<(usize, usize)> = result
        .into_iter()
        .map(|(from, to)| {
            let (from, to) = (given.source(from), given.source(to));
            (
                from.min(document_len) + range.start,
                to.min(document_len) + range.start,
            )
        })
        .collect();
    chain.dedup();
    if chain.last() != Some(&(0, bytes.len())) {
        chain.push((0, bytes.len()));
    }
    chain
}
