use crate::{parse, syntax_range, text};
use ra_ap_syntax::ast::AstNode;
use ra_ap_syntax::{NodeOrToken, SyntaxKind};
use std::error::Error;
use std::ops::Range;

const MAX_WIDTH: usize = 100;
const INDENT: usize = 4;

pub fn format_views(source: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let tokens = collect_tokens(source)?;
    let calls = scan_views(&tokens, 0, tokens.len());
    if calls.is_empty() {
        return Ok(source.to_vec());
    }
    let formatter = Formatter {
        source,
        tokens: &tokens,
    };
    let mut output = source.to_vec();
    for call in calls.iter().rev() {
        let line_start = source[..call.range.start]
            .iter()
            .rposition(|byte| *byte == b'\n')
            .map_or(0, |index| index + 1);
        let prefix = text(source, line_start..call.range.start);
        let indent = prefix.len() - prefix.trim_start_matches([' ', '\t']).len();
        let formatted = formatter.view_lines(&call.roots, indent).join("\n");
        // One with a comment where none has a place is left as it is written.
        if formatter.keeps_comments(&call.range, &formatted) {
            output.splice(call.range.clone(), formatted.bytes());
        }
    }
    Ok(output)
}

struct Token {
    kind: SyntaxKind,
    text: String,
    range: Range<usize>,
    /// The comments between the token before it and this one.
    comments: Vec<Comment>,
}

#[derive(Clone)]
struct Comment {
    range: Range<usize>,
    /// Whether it stands behind something on its line.
    beside: bool,
}

struct ViewCall {
    range: Range<usize>,
    roots: Vec<Child>,
}

enum Child {
    Fragment(Vec<Child>),
    Element(Element),
    Modified(Box<Child>, Vec<Attribute>),
    Expr(Range<usize>),
    Literal(Range<usize>),
    Comment(Comment),
}

struct Element {
    tag: String,
    attributes: Vec<Item>,
    head: Option<Head>,
    children: Option<Vec<Child>>,
}

struct Head {
    pattern: Option<Range<usize>>,
    block: Option<Range<usize>>,
}

/// What stands between an element's tag and its `>`.
enum Item {
    Attribute(Attribute),
    Comment(Comment),
}

struct Attribute {
    special: bool,
    key: String,
    value: Option<Value>,
}

enum Value {
    View(Box<Child>),
    Braced(Range<usize>),
    Bare(Range<usize>),
}

fn collect_tokens(source: &[u8]) -> Result<Vec<Token>, Box<dyn Error>> {
    let tree = parse(source)?;
    let mut tokens = Vec::new();
    let mut comments = Vec::new();
    let mut beside = false;
    for token in (tree.syntax().descendants_with_tokens()).filter_map(NodeOrToken::into_token) {
        let range = syntax_range(token.text_range());
        match token.kind() {
            SyntaxKind::WHITESPACE => beside &= !token.text().contains('\n'),
            SyntaxKind::COMMENT => comments.push(Comment { range, beside }),
            kind => {
                beside = true;
                tokens.push(Token {
                    kind,
                    text: token.text().to_owned(),
                    range,
                    comments: std::mem::take(&mut comments),
                });
            }
        }
    }
    Ok(tokens)
}

fn matching(tokens: &[Token], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (index, token) in tokens.iter().enumerate().skip(open) {
        match token.kind {
            SyntaxKind::L_CURLY | SyntaxKind::L_PAREN | SyntaxKind::L_BRACK => depth += 1,
            SyntaxKind::R_CURLY | SyntaxKind::R_PAREN | SyntaxKind::R_BRACK => {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

fn scan_views(tokens: &[Token], from: usize, to: usize) -> Vec<ViewCall> {
    let mut calls = Vec::new();
    let mut index = from;
    while index < to {
        if let Some(end) = view_call_end(tokens, index, to)
            && let Some(roots) = parse_view(&tokens[index + 3..=end])
        {
            calls.push(ViewCall {
                range: tokens[index].range.start..tokens[end].range.end,
                roots,
            });
            index = end + 1;
            continue;
        }
        index += 1;
    }
    calls
}

fn view_call_end(tokens: &[Token], index: usize, to: usize) -> Option<usize> {
    let name = tokens.get(index)?;
    if name.kind != SyntaxKind::IDENT || name.text != "view" {
        return None;
    }
    if tokens.get(index + 1)?.kind != SyntaxKind::BANG {
        return None;
    }
    if tokens.get(index + 2)?.kind != SyntaxKind::L_CURLY {
        return None;
    }
    let end = matching(tokens, index + 2)?;
    (end < to).then_some(end)
}

/// The markup of a view whose tokens are `tokens`, the last of them the brace that closes it.
fn parse_view(tokens: &[Token]) -> Option<Vec<Child>> {
    let mut parser = Parser { tokens, index: 0 };
    let roots = parser.children()?;
    (parser.index + 1 == tokens.len()).then_some(roots)
}

struct Parser<'a> {
    tokens: &'a [Token],
    index: usize,
}

impl Parser<'_> {
    fn at(&self, offset: usize, expected: &str) -> bool {
        self.tokens
            .get(self.index + offset)
            .is_some_and(|token| token.text == expected)
    }

    fn eat(&mut self, expected: &str) -> bool {
        let found = self.at(0, expected);
        if found {
            self.index += 1;
        }
        found
    }

    fn expect(&mut self, expected: &str) -> Option<()> {
        self.eat(expected).then_some(())
    }

    fn identifier(&mut self) -> Option<String> {
        let token = self.tokens.get(self.index)?;
        let first = token.text.chars().next()?;
        if !first.is_alphabetic() && first != '_' {
            return None;
        }
        self.index += 1;
        Some(token.text.clone())
    }

    fn tag_path(&mut self) -> Option<String> {
        let mut path = self.identifier()?;
        while self.at(0, ":") && self.at(1, ":") {
            self.index += 2;
            path.push_str("::");
            path.push_str(&self.identifier()?);
        }
        Some(path)
    }

    /// The comments before what comes next.
    fn comments(&self) -> impl Iterator<Item = Comment> + use<> {
        let next = self.tokens.get(self.index);
        let comments = next.map_or(Vec::new(), |token| token.comments.clone());
        comments.into_iter()
    }

    /// What stands between the braces of the group here, the comments at its edges with it.
    fn group(&mut self) -> Option<Range<usize>> {
        let open = self.index;
        let close = matching(self.tokens, open)?;
        self.index = close + 1;
        let (first, last) = (&self.tokens[open + 1], &self.tokens[close]);
        let start = first.comments.first().map(|comment| comment.range.start);
        let end = last.comments.last().map(|comment| comment.range.end);
        if close == open + 1 {
            let empty = self.tokens[open].range.end;
            return Some(start.unwrap_or(empty)..end.unwrap_or(empty));
        }
        let start = start.unwrap_or(first.range.start);
        Some(start..end.unwrap_or(self.tokens[close - 1].range.end))
    }

    fn bare_value(&mut self) -> Option<Range<usize>> {
        let start = self.index;
        while self.at(0, "&") || self.at(0, "-") || self.at(0, "!") || self.at(0, "mut") {
            self.index += 1;
        }
        let token = self.tokens.get(self.index)?;
        if is_literal(token.kind) {
            self.index += 1;
        } else {
            if self.at(0, ":") && self.at(1, ":") {
                self.index += 2;
            }
            self.identifier()?;
            while self.at(0, ":") && self.at(1, ":") {
                self.index += 2;
                self.identifier()?;
            }
            if self.at(0, "(") {
                let close = matching(self.tokens, self.index)?;
                self.index = close + 1;
            }
        }
        Some(self.tokens[start].range.start..self.tokens[self.index - 1].range.end)
    }

    fn children(&mut self) -> Option<Vec<Child>> {
        let mut children = Vec::new();
        loop {
            children.extend(self.comments().map(Child::Comment));
            let closes = self.at(0, "<") && self.at(1, "/");
            if closes || self.index + 1 >= self.tokens.len() {
                break;
            }
            children.push(self.child()?);
        }
        Some(children)
    }

    fn child(&mut self) -> Option<Child> {
        let child = if self.at(0, "<") && self.at(1, ">") {
            self.index += 2;
            let children = self.children()?;
            self.expect("<")?;
            self.expect("/")?;
            self.expect(">")?;
            return Some(Child::Fragment(children));
        } else if self.at(0, "<") {
            return Some(Child::Element(self.element()?));
        } else if self.at(0, "{") {
            Child::Expr(self.group()?)
        } else {
            let token = self.tokens.get(self.index)?;
            if token.kind != SyntaxKind::STRING {
                return None;
            }
            self.index += 1;
            Child::Literal(token.range.clone())
        };
        let mut modifiers = Vec::new();
        while self.at(0, "@") {
            modifiers.push(self.attribute()?);
        }
        Some(if modifiers.is_empty() {
            child
        } else {
            Child::Modified(Box::new(child), modifiers)
        })
    }

    fn attribute(&mut self) -> Option<Attribute> {
        let special = self.eat("@");
        let key = if special {
            let absolute = self.eat(":");
            if absolute {
                self.expect(":")?;
            }
            let path = self.tag_path()?;
            if absolute { format!("::{path}") } else { path }
        } else {
            self.identifier()?
        };
        let value = if self.eat("=") {
            if self.at(0, "<") && !special {
                Some(Value::View(Box::new(self.child()?)))
            } else if self.at(0, "{") {
                Some(Value::Braced(self.group()?))
            } else {
                Some(Value::Bare(self.bare_value()?))
            }
        } else {
            None
        };
        Some(Attribute {
            special,
            key,
            value,
        })
    }

    fn element(&mut self) -> Option<Element> {
        self.expect("<")?;
        let tag = self.tag_path()?;
        let mut attributes = Vec::new();
        loop {
            attributes.extend(self.comments().map(Item::Comment));
            if self.at(0, ">") || self.at(0, "/") {
                break;
            }
            attributes.push(Item::Attribute(self.attribute()?));
        }
        if self.eat("/") {
            self.expect(">")?;
            return Some(Element {
                tag,
                attributes,
                head: None,
                children: None,
            });
        }
        self.expect(">")?;
        let mut head = self.head()?;
        let children = if let Some(block) = head.as_ref().and_then(|head| head.block.as_ref()) {
            let start = self
                .tokens
                .partition_point(|token| token.range.start < block.start);
            let end = self
                .tokens
                .partition_point(|token| token.range.end <= block.end);
            let nested = view_call_end(self.tokens, start, end)
                .filter(|last| last + 1 == end)
                .filter(|last| {
                    // A comment beside the view stays in the block with it.
                    let view = self.tokens[start].range.start..self.tokens[*last].range.end;
                    view == *block
                })
                .and_then(|last| parse_view(&self.tokens[start + 3..=last]));
            match nested {
                Some(children) => {
                    head.as_mut()?.block = None;
                    children
                }
                None => Vec::new(),
            }
        } else {
            self.children()?
        };
        self.expect("<")?;
        self.expect("/")?;
        if self.tag_path()? != tag {
            return None;
        }
        self.expect(">")?;
        Some(Element {
            tag,
            attributes,
            head,
            children: Some(children),
        })
    }

    fn head(&mut self) -> Option<Option<Head>> {
        let pattern = if self.eat("||") || (self.at(0, "|") && self.at(1, "|")) {
            if self.at(0, "|") {
                self.index += 2;
            }
            None
        } else if self.eat("|") {
            let start = self.index;
            while !self.at(0, "|") {
                let token = self.tokens.get(self.index)?;
                if !token.comments.is_empty() {
                    return None;
                }
                if matches!(
                    token.kind,
                    SyntaxKind::L_CURLY | SyntaxKind::L_PAREN | SyntaxKind::L_BRACK
                ) {
                    self.index = matching(self.tokens, self.index)? + 1;
                } else {
                    self.index += 1;
                }
            }
            if self.index == start {
                return None;
            }
            let pattern = self.tokens[start].range.start..self.tokens[self.index - 1].range.end;
            self.expect("|")?;
            Some(pattern)
        } else {
            return Some(None);
        };
        let mut block = None;
        if self.at(0, "{") {
            let close = matching(self.tokens, self.index)?;
            let ends = |offset: usize, expected: &str| {
                self.tokens
                    .get(close + offset)
                    .is_some_and(|token| token.text == expected)
            };
            if ends(1, "<") && ends(2, "/") {
                block = Some(self.group()?);
            }
        }
        Some(Some(Head { pattern, block }))
    }
}

fn is_literal(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        SyntaxKind::INT_NUMBER
            | SyntaxKind::FLOAT_NUMBER
            | SyntaxKind::STRING
            | SyntaxKind::BYTE_STRING
            | SyntaxKind::C_STRING
            | SyntaxKind::CHAR
            | SyntaxKind::BYTE
            | SyntaxKind::TRUE_KW
            | SyntaxKind::FALSE_KW
    )
}

struct Formatter<'a> {
    source: &'a [u8],
    tokens: &'a [Token],
}

impl Formatter<'_> {
    fn view_lines(&self, roots: &[Child], indent: usize) -> Vec<String> {
        if roots.is_empty() {
            return vec!["view! {}".to_owned()];
        }
        let mut lines = vec!["view! {".to_owned()];
        self.push_children(&mut lines, roots, indent + INDENT);
        lines.push(format!("{}}}", spaces(indent)));
        lines
    }

    /// Whether every comment of the view at `range` stands in `formatted`, in their order.
    fn keeps_comments(&self, range: &Range<usize>, formatted: &str) -> bool {
        let (from, to) = self.token_span(range);
        let mut rest = formatted;
        let mut comments = self.tokens[from + 1..to]
            .iter()
            .flat_map(|token| &token.comments);
        comments.all(|comment| {
            let comment = text(self.source, comment.range.clone());
            let found = rest.find(comment);
            rest = found.map_or(rest, |at| &rest[at + comment.len()..]);
            found.is_some()
        })
    }

    fn push_children(&self, lines: &mut Vec<String>, children: &[Child], indent: usize) {
        for child in children {
            match child {
                Child::Comment(comment) => self.push_comment(lines, comment, indent),
                child => push_block(lines, indent, self.child_lines(child, indent, indent)),
            }
        }
    }

    fn push_comment(&self, lines: &mut Vec<String>, comment: &Comment, indent: usize) {
        let written = text(self.source, comment.range.clone());
        match lines.last_mut().filter(|_| comment.beside) {
            Some(line) => {
                line.push(' ');
                line.push_str(written);
            }
            None => lines.push(format!("{}{written}", spaces(indent))),
        }
    }

    fn child_lines(&self, child: &Child, indent: usize, column: usize) -> Vec<String> {
        match child {
            Child::Fragment(children) => {
                if children.is_empty() {
                    return vec!["<></>".to_owned()];
                }
                let mut lines = vec!["<>".to_owned()];
                self.push_children(&mut lines, children, indent + INDENT);
                lines.push(format!("{}</>", spaces(indent)));
                lines
            }
            Child::Modified(child, modifiers) => {
                let mut lines = self.child_lines(child, indent, column);
                for modifier in modifiers {
                    let next_column = column + lines.last().map_or(0, String::len) + 1;
                    let modifier_lines = self.attribute_lines(modifier, indent, next_column);
                    let mut parts = modifier_lines.into_iter();
                    if let Some(first) = parts.next() {
                        let last = lines.last_mut().expect("a child has at least one line");
                        last.push(' ');
                        last.push_str(&first);
                    }
                    lines.extend(parts);
                }
                lines
            }
            Child::Element(element) => self.element_lines(element, indent, column),
            Child::Expr(range) => self.braced_lines(range, indent, column),
            Child::Literal(range) => vec![text(self.source, range.clone()).to_owned()],
            Child::Comment(comment) => {
                vec![text(self.source, comment.range.clone()).to_owned()]
            }
        }
    }

    fn element_lines(&self, element: &Element, indent: usize, column: usize) -> Vec<String> {
        if let Some(single) = self.element_text(element)
            && column + single.chars().count() <= MAX_WIDTH
        {
            return vec![single];
        }
        let open = match &element.head {
            Some(head) if head.block.is_some() => format!(">{} {{", self.head_text(head)),
            Some(head) => format!(">{}", self.head_text(head)),
            None => ">".to_owned(),
        };
        let (inline_close, broken_close) = match element.children.as_deref() {
            None => (" />".to_owned(), "/>".to_owned()),
            Some([]) if element.head.is_none() => {
                let empty = format!("></{}>", element.tag);
                (empty.clone(), empty)
            }
            Some(_) => (open.clone(), open),
        };
        let mut lines = Vec::new();
        let inline = self
            .attributes_text(element)
            .map(|head| format!("{head}{inline_close}"))
            .filter(|head| column + head.chars().count() <= MAX_WIDTH);
        match inline {
            Some(head) => lines.push(head),
            None => {
                lines.push(format!("<{}", element.tag));
                let inner = indent + INDENT;
                for item in &element.attributes {
                    match item {
                        Item::Attribute(attribute) => {
                            let parts = self.attribute_lines(attribute, inner, inner);
                            push_block(&mut lines, inner, parts);
                        }
                        Item::Comment(comment) => self.push_comment(&mut lines, comment, inner),
                    }
                }
                lines.push(format!("{}{broken_close}", spaces(indent)));
            }
        }
        if let Some(range) = element.head.as_ref().and_then(|head| head.block.as_ref()) {
            let parts = self.expr_lines(range, indent + INDENT, indent + INDENT);
            push_block(&mut lines, indent + INDENT, parts);
            lines.push(format!("{}}}</{}>", spaces(indent), element.tag));
            return lines;
        }
        match element.children.as_deref() {
            None => {}
            Some([]) if element.head.is_none() => {}
            Some(children) => {
                self.push_children(&mut lines, children, indent + INDENT);
                lines.push(format!("{}</{}>", spaces(indent), element.tag));
            }
        }
        lines
    }

    fn attribute_lines(&self, attribute: &Attribute, indent: usize, column: usize) -> Vec<String> {
        let key = attribute_key(attribute);
        let column = column + key.chars().count() + 1;
        match &attribute.value {
            None => vec![key],
            Some(Value::View(child)) => {
                prefix(self.child_lines(child, indent, column), &format!("{key}="))
            }
            Some(Value::Bare(range)) => {
                prefix(self.expr_lines(range, indent, column), &format!("{key}="))
            }
            Some(Value::Braced(range)) => {
                prefix(self.braced_lines(range, indent, column), &format!("{key}="))
            }
        }
    }

    fn child_text(&self, child: &Child) -> Option<String> {
        match child {
            Child::Fragment(children) => children.is_empty().then(|| "<></>".to_owned()),
            Child::Modified(child, modifiers) => {
                let mut text = self.child_text(child)?;
                for modifier in modifiers {
                    text.push(' ');
                    text.push_str(&self.attribute_text(modifier)?);
                }
                Some(text)
            }
            Child::Element(element) => self.element_text(element),
            Child::Expr(range) => Some(format!("{{{}}}", self.expr_text(range)?)),
            Child::Literal(range) => one_line(self.source, range.clone()).map(str::to_owned),
            Child::Comment(_) => None,
        }
    }

    fn element_text(&self, element: &Element) -> Option<String> {
        let head = self.attributes_text(element)?;
        let Some(children) = &element.children else {
            return Some(format!("{head} />"));
        };
        let mut text = format!("{head}>");
        if let Some(head) = &element.head {
            text.push_str(&self.head_text(head));
            if let Some(range) = &head.block {
                let body = self.expr_text(range)?;
                return Some(format!("{text} {{ {body} }}</{}>", element.tag));
            }
            if !children.is_empty() {
                text.push(' ');
            }
        }
        for child in children {
            if matches!(child, Child::Element(_) | Child::Fragment(_)) {
                return None;
            }
            text.push_str(&self.child_text(child)?);
        }
        text.push_str(&format!("</{}>", element.tag));
        Some(text)
    }

    fn head_text(&self, head: &Head) -> String {
        let pattern = head.pattern.as_ref().map_or(String::new(), |range| {
            text(self.source, range.clone())
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        });
        format!("|{pattern}|")
    }

    fn attributes_text(&self, element: &Element) -> Option<String> {
        let mut text = format!("<{}", element.tag);
        for item in &element.attributes {
            let Item::Attribute(attribute) = item else {
                return None;
            };
            text.push(' ');
            text.push_str(&self.attribute_text(attribute)?);
        }
        Some(text)
    }

    fn attribute_text(&self, attribute: &Attribute) -> Option<String> {
        let key = attribute_key(attribute);
        match &attribute.value {
            None => Some(key),
            Some(Value::View(child)) => Some(format!("{key}={}", self.child_text(child)?)),
            Some(Value::Bare(range)) => Some(format!("{key}={}", self.expr_text(range)?)),
            Some(Value::Braced(range)) => Some(format!("{key}={{{}}}", self.expr_text(range)?)),
        }
    }

    fn expr_text(&self, range: &Range<usize>) -> Option<String> {
        if !self.nested_views(range).is_empty() || self.edged_by_comments(range) {
            return None;
        }
        one_line(self.source, range.clone()).map(str::to_owned)
    }

    /// Whether what stands at `range` starts or ends with a comment.
    fn edged_by_comments(&self, range: &Range<usize>) -> bool {
        let (from, to) = self.token_span(range);
        let inside = self.tokens[from..to]
            .first()
            .zip(self.tokens[from..to].last());
        !range.is_empty()
            && inside.is_none_or(|(first, last)| {
                (first.range.start, last.range.end) != (range.start, range.end)
            })
    }

    /// The expression at `range` in its braces, which stand on lines of their own around
    /// comments at its edges.
    fn braced_lines(&self, range: &Range<usize>, indent: usize, column: usize) -> Vec<String> {
        if !self.edged_by_comments(range) {
            return brace(self.expr_lines(range, indent, column + 1));
        }
        let inner = indent + INDENT;
        let mut lines = vec!["{".to_owned()];
        push_block(&mut lines, inner, self.expr_lines(range, inner, inner));
        lines.push(format!("{}}}", spaces(indent)));
        lines
    }

    fn expr_lines(&self, range: &Range<usize>, indent: usize, column: usize) -> Vec<String> {
        if let Some(single) = self.expr_text(range)
            && column + single.chars().count() <= MAX_WIDTH
        {
            return vec![single];
        }
        let nested_views = self.nested_views(range);
        let shift = (!self.spans_lines_in_a_literal(range)).then(|| {
            let mut surrounding = String::new();
            let mut cursor = range.start;
            for view in &nested_views {
                surrounding.push_str(text(self.source, cursor..view.range.start));
                surrounding.push_str("view");
                cursor = view.range.end;
            }
            surrounding.push_str(text(self.source, cursor..range.end));
            (base_indent(&surrounding, indent), indent)
        });
        let mut lines = Vec::new();
        let mut current = String::new();
        let mut cursor = range.start;
        for nested in nested_views {
            self.push_source(&mut lines, &mut current, cursor..nested.range.start, shift);
            let nested_indent = if lines.is_empty() {
                indent
            } else {
                leading(&current)
            };
            let mut parts = self.view_lines(&nested.roots, nested_indent).into_iter();
            current.push_str(&parts.next().unwrap_or_default());
            for part in parts {
                lines.push(std::mem::replace(&mut current, part));
            }
            cursor = nested.range.end;
        }
        self.push_source(&mut lines, &mut current, cursor..range.end, shift);
        lines.push(current);
        lines
    }

    fn push_source(
        &self,
        lines: &mut Vec<String>,
        current: &mut String,
        range: Range<usize>,
        shift: Option<(usize, usize)>,
    ) {
        for (index, part) in text(self.source, range).split('\n').enumerate() {
            if index == 0 {
                current.push_str(part);
                continue;
            }
            let finished = std::mem::take(current);
            let Some((base, indent)) = shift else {
                lines.push(finished);
                current.push_str(part);
                continue;
            };
            lines.push(finished.trim_end().to_owned());
            let trimmed = part.trim_start();
            let original = part.len() - trimmed.len();
            current.push_str(&spaces(indent + original.saturating_sub(base)));
            current.push_str(trimmed);
        }
    }

    fn spans_lines_in_a_literal(&self, range: &Range<usize>) -> bool {
        let (from, to) = self.token_span(range);
        self.tokens[from..to]
            .iter()
            .any(|token| is_literal(token.kind) && token.text.contains('\n'))
    }

    fn token_span(&self, range: &Range<usize>) -> (usize, usize) {
        let from = self
            .tokens
            .partition_point(|token| token.range.start < range.start);
        let to = self
            .tokens
            .partition_point(|token| token.range.end <= range.end);
        (from, to)
    }

    fn nested_views(&self, range: &Range<usize>) -> Vec<ViewCall> {
        let (from, to) = self.token_span(range);
        scan_views(self.tokens, from, to)
    }
}

fn attribute_key(attribute: &Attribute) -> String {
    let marker = if attribute.special { "@" } else { "" };
    format!("{marker}{}", attribute.key)
}

fn one_line(source: &[u8], range: Range<usize>) -> Option<&str> {
    let slice = text(source, range);
    (!slice.contains('\n')).then_some(slice)
}

fn push_block(lines: &mut Vec<String>, indent: usize, parts: Vec<String>) {
    let mut parts = parts.into_iter();
    if let Some(first) = parts.next() {
        lines.push(format!("{}{first}", spaces(indent)));
    }
    lines.extend(parts);
}

fn brace(mut lines: Vec<String>) -> Vec<String> {
    lines[0].insert(0, '{');
    lines
        .last_mut()
        .expect("rendered lines are not empty")
        .push('}');
    lines
}

fn prefix(mut lines: Vec<String>, head: &str) -> Vec<String> {
    lines[0].insert_str(0, head);
    lines
}

fn base_indent(source: &str, fallback: usize) -> usize {
    source
        .split('\n')
        .skip(1)
        .filter(|line| !line.trim().is_empty())
        .map(leading)
        .min()
        .unwrap_or(fallback)
}

fn leading(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn spaces(count: usize) -> String {
    " ".repeat(count)
}
