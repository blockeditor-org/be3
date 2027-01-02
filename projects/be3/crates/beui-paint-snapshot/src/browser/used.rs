//! Which of a page's style rules it uses, so a browser painting holds those alone: one of another
//! component, or a colour that nothing on the page has, changes without changing the painting.

use std::collections::BTreeSet;

/// What a colour variable's name begins with (`ColorVar::css_name`). A theme defines them all on
/// every page.
const COLOR: &str = "--v-";

/// `document` without the rules and colours of its `<style>`s that nothing in it uses. A rule is
/// kept when each tag, class, id and attribute that its selector names is on some element,
/// whichever, so a rule for an element in a place where the page has none may stay.
pub(super) fn only_used(document: &str) -> String {
    let elements = Elements::of(document);
    let kept = in_styles(document, |css| elements.rules(css));
    let read: BTreeSet<&str> = (kept.split("var(").skip(1))
        .map(|after| &after[..name_len(after)])
        .collect();
    in_styles(&kept, |css| read_in(css, &kept, &read))
}

/// `css`, of `document`, without the animations and fonts that the document doesn't name, and the
/// colour variables not in `read`.
fn read_in(css: &str, document: &str, read: &BTreeSet<&str>) -> String {
    each_rule(css, |rule| match rule.at_rule() {
        Some("keyframes") => {
            let name = rule.prelude.trim_start_matches("@keyframes").trim();
            rule.when(mentioned(document, rule.text, name))
        }
        Some("font-face") => {
            let family = (rule.body.split("font-family:").nth(1))
                .and_then(|after| after.split(';').next())
                .unwrap_or_default();
            rule.when(mentioned(document, rule.text, family.trim()))
        }
        Some(_) if rule.holds_rules() => rule.with(&read_in(rule.body, document, read)),
        Some(_) => rule.text.to_owned(),
        None => colors_read(rule, read),
    })
}

/// Whether the document names `name` anywhere but in `rule`, which defines it.
fn mentioned(document: &str, rule: &str, name: &str) -> bool {
    document.split(rule).any(|around| around.contains(name))
}

/// `rule` without the colour variables that nothing reads, or nothing if it has only those.
fn colors_read(rule: &Rule, read: &BTreeSet<&str>) -> String {
    if !rule.body.contains(COLOR) {
        return rule.text.to_owned();
    }
    let declarations = rule.body.split_inclusive(';').filter(|declaration| {
        let declared = declaration.trim_start();
        let name = &declared[..name_len(declared)];
        !name.starts_with(COLOR) || read.contains(name)
    });
    rule.with(&declarations.collect::<String>())
}

/// `document` with what each of its `<style>`s holds put through `change`.
fn in_styles(document: &str, change: impl Fn(&str) -> String) -> String {
    let mut out = String::new();
    let mut rest = document;
    while let Some(open) = rest.find("<style") {
        let Some(start) = rest[open..].find('>').map(|end| open + end + 1) else {
            break;
        };
        let Some(end) = rest[start..].find("</style").map(|end| start + end) else {
            break;
        };
        out.push_str(&rest[..start]);
        out.push_str(&change(&rest[start..end]));
        rest = &rest[end..];
    }
    out + rest
}

struct Rule<'a> {
    text: &'a str,
    prelude: &'a str,
    body: &'a str,
}

impl Rule<'_> {
    /// The name of the at-rule it is (`media`), if it is one.
    fn at_rule(&self) -> Option<&str> {
        let name = self.prelude.strip_prefix('@')?;
        Some(&name[..name_len(name)])
    }

    /// Whether it is an at-rule around other rules (`@media`), rather than one of declarations
    /// (`@font-face`) or of an animation's steps.
    fn holds_rules(&self) -> bool {
        self.body.contains('{') && !matches!(self.at_rule(), None | Some("keyframes"))
    }

    fn when(&self, kept: bool) -> String {
        match kept {
            true => self.text.to_owned(),
            false => String::new(),
        }
    }

    /// It with `body`, or nothing if that is empty.
    fn with(&self, body: &str) -> String {
        match body.trim() {
            "" => String::new(),
            body => format!("{} {{ {body} }}", self.prelude),
        }
    }
}

/// What `change` makes of each rule of `css`, a line each.
fn each_rule(css: &str, change: impl Fn(&Rule) -> String) -> String {
    let mut out = String::new();
    let mut rest = css.trim_start();
    while let Some(open) = rest.find('{') {
        let close = closing(rest, open, ['{', '}']);
        assert!(
            !rest[..open].contains(';'),
            "a page's style has a statement that is no rule: {}",
            &rest[..open]
        );
        let changed = change(&Rule {
            text: &rest[..=close],
            prelude: rest[..open].trim(),
            body: &rest[open + 1..close],
        });
        if !changed.is_empty() {
            out.push_str(&changed);
            out.push('\n');
        }
        rest = rest[close + 1..].trim_start();
    }
    assert!(rest.is_empty(), "a page's style ends in no rule: {rest}");
    out
}

/// Where the bracket that `text` opens at `open` is closed.
fn closing(text: &str, open: usize, [opens, closes]: [char; 2]) -> usize {
    let mut depth = 0;
    for (at, character) in text[open..].char_indices() {
        if character == opens {
            depth += 1;
        } else if character == closes {
            depth -= 1;
            if depth == 0 {
                return open + at;
            }
        }
    }
    panic!("a page's style leaves {opens:?} open: {text}");
}

/// How much of `text` is a name, from its start.
fn name_len(text: &str) -> usize {
    text.find(|character: char| !character.is_alphanumeric() && !matches!(character, '-' | '_'))
        .unwrap_or(text.len())
}

/// What a selector can name of the elements of a page, each as a selector writes it: `div`,
/// `.class`, `#id`, `[name` and `[name=value`.
struct Elements(BTreeSet<String>);

impl Elements {
    fn of(document: &str) -> Self {
        let mut names = BTreeSet::new();
        let mut rest = document;
        while let Some(open) = rest.find('<') {
            rest = &rest[open + 1..];
            let tag = &rest[..name_len(rest)];
            if tag.is_empty() {
                continue;
            }
            names.insert(tag.to_owned());
            rest = rest[tag.len()..].trim_start();
            while !rest.is_empty() && !rest.starts_with('>') {
                let name = &rest[..rest.find(['=', '>', ' ', '/']).unwrap_or(rest.len())];
                rest = &rest[name.len()..];
                names.insert(format!("[{name}"));
                if let Some(quoted) = rest.strip_prefix("=\"") {
                    let value = &quoted[..quoted.find('"').unwrap_or(quoted.len())];
                    rest = quoted[value.len()..].trim_start_matches('"');
                    names.insert(format!("[{name}={value}"));
                    match name {
                        "class" => names.extend(value.split(' ').map(|class| format!(".{class}"))),
                        "id" => _ = names.insert(format!("#{value}")),
                        _ => {}
                    }
                }
                rest = rest.trim_start_matches([' ', '\n', '/', '=']);
            }
            if matches!(tag, "style" | "script") {
                rest = &rest[rest.find("</").unwrap_or(rest.len())..];
            }
        }
        Self(names)
    }

    /// The rules of `css` whose selectors name only what is there, and every at-rule that holds
    /// none.
    fn rules(&self, css: &str) -> String {
        each_rule(css, |rule| match rule.at_rule() {
            Some(_) if rule.holds_rules() => rule.with(&self.rules(rule.body)),
            Some(_) => rule.text.to_owned(),
            None => rule.when(self.any_matches(rule.prelude)),
        })
    }

    /// Whether one of a list of selectors names only what is there.
    fn any_matches(&self, selectors: &str) -> bool {
        let mut depth = 0;
        selectors
            .split(|character| {
                depth += match character {
                    '(' => 1,
                    ')' => -1,
                    _ => 0,
                };
                character == ',' && depth == 0
            })
            .any(|selector| self.matches(selector))
    }

    fn matches(&self, selector: &str) -> bool {
        let mut rest = selector;
        while let Some(first) = rest.chars().next() {
            let after = match first {
                ':' => rest.trim_start_matches(':'),
                _ => &rest[first.len_utf8()..],
            };
            let name = &after[..name_len(after)];
            let (named, next) = match first {
                '.' | '#' => (Some(format!("{first}{name}")), &after[name.len()..]),
                '[' => {
                    let end = closing(rest, 0, ['[', ']']);
                    // Of a comparison other than `=`, only the attribute's name.
                    let whole = after[name.len()..].starts_with(['=', ']']);
                    let named = &rest[..if whole { end } else { 1 + name.len() }];
                    (Some(named.replace('"', "")), &rest[end + 1..])
                }
                ':' if after[name.len()..].starts_with('(') => {
                    let open = rest.len() - after.len() + name.len();
                    let end = closing(rest, open, ['(', ')']);
                    if name == "is" && !self.any_matches(&rest[open + 1..end]) {
                        return false;
                    }
                    (None, &rest[end + 1..])
                }
                ':' => (None, &after[name.len()..]),
                _ if first.is_alphabetic() => {
                    let tag = &rest[..name_len(rest)];
                    (Some(tag.to_owned()), &rest[tag.len()..])
                }
                _ => (None, after),
            };
            if named.is_some_and(|named| !self.0.contains(&named)) {
                return false;
            }
            rest = next;
        }
        true
    }
}
