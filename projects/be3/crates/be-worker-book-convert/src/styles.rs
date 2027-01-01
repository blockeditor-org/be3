//! What of a book's style sheets becomes Markdown: whether an element is italic, bold, preformatted
//! or hidden. Read for selectors of an element, a class or both; any other rule is passed over.

use std::collections::HashMap;

use crate::xml::Node;

/// What a rule, or an element's own `style`, says; none is nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Looks {
    pub(crate) italic: Option<bool>,
    pub(crate) bold: Option<bool>,
    pub(crate) preformatted: Option<bool>,
    /// By `display`.
    pub(crate) hidden: Option<bool>,
    /// By `visibility`.
    pub(crate) unseen: Option<bool>,
}

impl Looks {
    /// What `self` says, and where it says nothing what `under` does.
    fn over(self, under: Looks) -> Looks {
        Looks {
            italic: self.italic.or(under.italic),
            bold: self.bold.or(under.bold),
            preformatted: self.preformatted.or(under.preformatted),
            hidden: self.hidden.or(under.hidden),
            unseen: self.unseen.or(under.unseen),
        }
    }

    fn of(declarations: &str) -> Looks {
        let mut looks = Looks::default();
        for declaration in declarations.split(';') {
            let Some((property, value)) = declaration.split_once(':') else {
                continue;
            };
            let value = value.to_ascii_lowercase();
            let words = || value.split(|it: char| it.is_ascii_whitespace() || it == '!');
            let slant = || {
                let mut words = words();
                let word = words.find(|it| matches!(*it, "italic" | "oblique" | "normal"));
                word.map(|word| word != "normal")
            };
            match property.trim().to_ascii_lowercase().as_str() {
                "font-style" => looks.italic = slant().or(looks.italic),
                "font-weight" => looks.bold = words().find_map(heavy).or(looks.bold),
                // What the shorthand does not name is normal, unless it is one word for all.
                "font" if words().any(|it| matches!(it, "inherit" | "unset" | "revert")) => {}
                "font" => {
                    looks.italic = Some(words().any(|it| matches!(it, "italic" | "oblique")));
                    looks.bold = Some(words().any(|it| heavy(it) == Some(true)));
                }
                "white-space" => {
                    let kept = |it: &str| matches!(it, "pre" | "pre-wrap" | "break-spaces");
                    looks.preformatted = Some(words().any(kept));
                }
                "display" => looks.hidden = Some(words().any(|it| it == "none")),
                "visibility" => looks.unseen = Some(words().any(|it| it == "hidden")),
                _ => {}
            }
        }
        looks
    }
}

/// Whether the word of a font's weight is a bold one.
fn heavy(word: &str) -> Option<bool> {
    match word {
        "bold" | "bolder" => Some(true),
        "normal" | "lighter" => Some(false),
        _ if word.len() == 3 => word.parse::<u32>().ok().map(|weight| weight >= 600),
        _ => None,
    }
}

/// The rules of a chapter's style sheets.
#[derive(Default)]
pub(crate) struct Styles {
    /// By the element's name and the class, either of which may be empty.
    rules: HashMap<(String, String), Looks>,
}

impl Styles {
    pub(crate) fn add(&mut self, sheet: &str) {
        let sheet = without_comments(sheet);
        let mut rest = sheet.as_str();
        while let Some((selectors, after)) = rest.split_once('{') {
            // An `@import` and the like ends before the rule whose selectors these are.
            let selectors = selectors.rsplit(';').next().unwrap_or_default().trim();
            let inner = block(after);
            if !selectors.starts_with('@') {
                let looks = Looks::of(inner);
                for selector in selectors.split(',').map(str::trim) {
                    self.rule(selector, looks);
                }
            }
            rest = after.get(inner.len() + 1..).unwrap_or_default();
        }
    }

    fn rule(&mut self, selector: &str, looks: Looks) {
        let (element, class) = selector.split_once('.').unwrap_or((selector, ""));
        let plain = |name: &str| {
            let letter = |it: char| it.is_alphanumeric() || matches!(it, '-' | '_');
            name.chars().all(letter)
        };
        if looks == Looks::default() || selector.is_empty() || !plain(element) || !plain(class) {
            return;
        }
        let key = (element.to_ascii_lowercase(), class.to_owned());
        let rule = self.rules.entry(key).or_default();
        *rule = looks.over(*rule);
    }

    /// What the sheets and its own `style` say of `node`.
    pub(crate) fn of(&self, node: &Node) -> Looks {
        let rule = |element: &str, class: &str| {
            let key = (element.to_owned(), class.to_owned());
            self.rules.get(&key).copied().unwrap_or_default()
        };
        let classes = || {
            let classes = node.attribute("class").unwrap_or_default();
            classes.split_ascii_whitespace()
        };
        let mut looks = rule(&node.name, "");
        for class in classes() {
            looks = rule("", class).over(looks);
        }
        for class in classes() {
            looks = rule(&node.name, class).over(looks);
        }
        Looks::of(node.attribute("style").unwrap_or_default()).over(looks)
    }
}

fn without_comments(sheet: &str) -> String {
    let mut parts = sheet.split("/*");
    let mut kept = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        kept += part.split_once("*/").map_or("", |(_, after)| after);
    }
    kept
}

/// What `after`, the text past a `{`, has before the `}` that closes it.
fn block(after: &str) -> &str {
    let mut depth = 1;
    let end = after.find(|it| {
        match it {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
        depth == 0
    });
    &after[..end.unwrap_or(after.len())]
}
