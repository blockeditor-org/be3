//! A document as a tree, read from a stream of its tags that forgives what real books get wrong: an
//! element not closed or closed twice, HTML's void elements and named entities, a lone ampersand.

use quick_xml::{
    Reader, XmlVersion,
    escape::resolve_html5_entity,
    events::{BytesStart, Event},
};

/// How deep elements lie within one another. What lies in one deeper is put into the one around it,
/// so that a walk of the tree may call itself.
const DEEPEST: usize = 200;

/// An element, or a text when `name` is empty.
#[derive(Debug, Default)]
pub(crate) struct Node {
    /// In lower case, without its namespace's prefix.
    pub(crate) name: String,
    pub(crate) text: String,
    attributes: Vec<(String, String)>,
    pub(crate) children: Vec<Node>,
}

impl Node {
    /// The value of the attribute `name`, with its prefix if it has one. An empty one is none.
    pub(crate) fn attribute(&self, name: &str) -> Option<&str> {
        let (_, value) = self.attributes.iter().find(|(it, _)| it == name)?;
        Some(value.trim()).filter(|value| !value.is_empty())
    }

    /// Whether it has the attribute `name`, even one that is empty.
    pub(crate) fn has(&self, name: &str) -> bool {
        self.attributes.iter().any(|(it, _)| it == name)
    }

    /// Whether the attribute `name` has `word` among its words.
    pub(crate) fn says(&self, name: &str, word: &str) -> bool {
        let value = self.attribute(name).unwrap_or_default();
        value.split_ascii_whitespace().any(|it| it == word)
    }

    /// Every element within it, in the document's order.
    pub(crate) fn elements(&self) -> impl Iterator<Item = &Node> {
        let mut ahead = vec![self.children.iter()];
        std::iter::from_fn(move || {
            loop {
                match ahead.last_mut()?.next() {
                    Some(node) if node.name.is_empty() => {}
                    Some(node) => {
                        ahead.push(node.children.iter());
                        return Some(node);
                    }
                    None => {
                        ahead.pop();
                    }
                }
            }
        })
    }

    /// The first element within it that is called `name`.
    pub(crate) fn find(&self, name: &str) -> Option<&Node> {
        self.elements().find(|node| node.name == name)
    }

    /// The elements right within it that are called `name`.
    pub(crate) fn named(&self, name: &str) -> impl Iterator<Item = &Node> {
        self.children.iter().filter(move |node| node.name == name)
    }

    /// The text within it, as it stands.
    pub(crate) fn all_text(&self) -> String {
        let mut text = self.text.clone();
        for node in &self.children {
            text += &node.all_text();
        }
        text
    }

    /// The text within it as one line, if there is any.
    pub(crate) fn line(&self) -> Option<String> {
        one_line(&self.all_text())
    }
}

/// `text` with one space between its words, if it has any.
pub(crate) fn one_line(text: &str) -> Option<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    (!words.is_empty()).then(|| words.join(" "))
}

/// The elements that have nothing in them, whether or not they are closed.
const VOID: [&str; 8] = ["br", "col", "hr", "img", "input", "link", "meta", "wbr"];

/// The open element that `name` closes as it opens, and those it does not reach past.
fn closes(name: &str) -> Option<(&'static [&'static str], &'static [&'static str])> {
    Some(match name {
        "li" => (&["li"], &["ul", "ol"]),
        "dt" | "dd" => (&["dt", "dd"], &["dl"]),
        "tr" => (&["tr"], &["table"]),
        "td" | "th" => (&["td", "th"], &["tr", "table"]),
        _ if is_block(name) => (&["p"], &["td", "th", "li", "object", "svg", "math"]),
        _ => return None,
    })
}

/// Whether `name` is an element that stands on lines of its own.
pub(crate) fn is_block(name: &str) -> bool {
    matches!(
        name,
        "address"
            | "article"
            | "aside"
            | "blockquote"
            | "body"
            | "caption"
            | "center"
            | "dd"
            | "details"
            | "div"
            | "dl"
            | "dt"
            | "fieldset"
            | "figcaption"
            | "figure"
            | "footer"
            | "form"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "header"
            | "hr"
            | "li"
            | "main"
            | "nav"
            | "ol"
            | "p"
            | "pre"
            | "section"
            | "summary"
            | "table"
            | "td"
            | "th"
            | "tr"
            | "ul"
    )
}

/// The document `bytes` are, as its elements within one without a name.
pub(crate) fn read(bytes: &[u8]) -> Node {
    let text = without_lone_signs(&decoded(bytes));
    let mut reader = Reader::from_str(&text);
    let config = reader.config_mut();
    config.allow_dangling_amp = true;
    config.allow_unmatched_ends = true;
    config.check_end_names = false;
    let mut open = vec![Node::default()];
    // What is past a tag that can't be read is no more than what is before it.
    while let Ok(event) = reader.read_event() {
        match event {
            Event::Start(tag) => {
                start(&mut open, &tag);
                if VOID.contains(&open[open.len() - 1].name.as_str()) {
                    close(&mut open);
                }
            }
            Event::Empty(tag) => {
                start(&mut open, &tag);
                close(&mut open);
            }
            Event::End(tag) => {
                let name = tag.local_name().as_ref().to_ascii_lowercase();
                if let Some(at) = open.iter().skip(1).rposition(|node| node.name == name) {
                    close_to(&mut open, at + 1);
                }
            }
            Event::Text(text) => say(&mut open, &text),
            Event::CData(text) => say(&mut open, &text),
            Event::GeneralRef(entity) => match entity.resolve_char_ref() {
                Ok(Some(letter)) => say(&mut open, letter.encode_utf8(&mut [0; 4])),
                _ => match resolve_html5_entity(&entity) {
                    Some(text) => say(&mut open, text),
                    None => say(&mut open, &format!("&{};", &*entity)),
                },
            },
            Event::Eof => break,
            Event::Comment(_) | Event::Decl(_) | Event::DocType(_) | Event::PI(_) => {}
        }
    }
    close_to(&mut open, 1);
    open.remove(0)
}

/// `text` with each `<` that no tag, comment or the like begins at as the entity it should be.
fn without_lone_signs(text: &str) -> String {
    let mut mended = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        mended += &rest[..at];
        rest = &rest[at..];
        let past = |end: &str| rest.find(end).map_or(rest.len(), |at| at + end.len());
        // What is in these is no tag, whatever it looks like.
        let whole = match rest {
            _ if rest.starts_with("<!--") => past("-->"),
            _ if rest.starts_with("<![CDATA[") => past("]]>"),
            _ => 1,
        };
        let name = rest[1..].strip_prefix('/').unwrap_or(&rest[1..]);
        let begins = |it: char| it.is_alphabetic() || matches!(it, '_' | ':');
        match name.starts_with(begins) || rest[1..].starts_with(['!', '?']) {
            true => mended += &rest[..whole],
            false => mended += "&lt;",
        }
        rest = &rest[whole..];
    }
    mended + rest
}

/// The text `bytes` are, in UTF-8 or UTF-16, the two an EPUB may have.
pub(crate) fn decoded(bytes: &[u8]) -> String {
    let wide = |from: fn([u8; 2]) -> u16| {
        let units = bytes[2..].chunks_exact(2).map(|it| from([it[0], it[1]]));
        char::decode_utf16(units)
            .map(|letter| letter.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect()
    };
    match bytes {
        [0xff, 0xfe, ..] => wide(u16::from_le_bytes),
        [0xfe, 0xff, ..] => wide(u16::from_be_bytes),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

fn start(open: &mut Vec<Node>, tag: &BytesStart<'_>) {
    let name = tag.local_name().as_ref().to_ascii_lowercase();
    if let Some((closed, barriers)) = closes(&name) {
        let found = (1..open.len()).rev().find(|at| {
            let name = open[*at].name.as_str();
            closed.contains(&name) || barriers.contains(&name)
        });
        if let Some(at) = found.filter(|at| closed.contains(&open[*at].name.as_str())) {
            close_to(open, at);
        }
    }
    let mut attributes = tag.html_attributes();
    let attributes = attributes.with_checks(false).flatten();
    open.push(Node {
        name,
        attributes: attributes
            .map(|it| {
                let value = it
                    .normalized_value_with(XmlVersion::Implicit1_0, 1, resolve_html5_entity)
                    .unwrap_or_else(|_| it.value.clone());
                (it.key.as_ref().to_ascii_lowercase(), value.into_owned())
            })
            .collect(),
        ..Node::default()
    });
}

/// Closes the innermost element.
fn close(open: &mut Vec<Node>) {
    let at = open.len() - 1;
    close_to(open, at);
}

/// Closes the element at `at` of `open` and those within it.
fn close_to(open: &mut Vec<Node>, at: usize) {
    while open.len() > at {
        let Some(node) = open.pop() else { return };
        let deep = open.len() > DEEPEST;
        let Some(around) = open.last_mut() else {
            return;
        };
        match deep {
            true => around.children.extend(node.children),
            false => around.children.push(node),
        }
    }
}

fn say(open: &mut [Node], text: &str) {
    let Some(node) = open.last_mut() else { return };
    match node.children.last_mut() {
        Some(last) if last.name.is_empty() => last.text += text,
        _ => node.children.push(Node {
            text: text.to_owned(),
            ..Node::default()
        }),
    }
}
