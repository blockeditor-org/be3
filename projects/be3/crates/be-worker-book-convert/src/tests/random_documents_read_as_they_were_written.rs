use rand::{Rng as _, SeedableRng as _, rngs::StdRng, seq::IndexedRandom as _};

use super::*;

/// A document being made, with each letter of its text that is no space, and whether that is
/// emphasized.
struct Random {
    rng: StdRng,
    html: String,
    letters: Vec<(char, bool)>,
    /// How many of those come before each of its ids, which are numbers in order.
    ids: Vec<usize>,
}

const LETTERS: [char; 46] = [
    'a', 'b', 'c', 'é', '漢', '「', '“', '”', '—', '€', ' ', ' ', ' ', ' ', '\n', '1', '2', '.',
    ')', '(', '-', '+', '=', ':', '*', '*', '_', '`', '~', '#', '[', ']', '!', '|', '\\', '/', '&',
    '<', '>', '"', '\'', '$', '^', '{', ',', '\u{a0}',
];

impl Random {
    fn text(&mut self, emphasized: bool) {
        for _ in 0..self.rng.random_range(0..5) {
            let letter = *LETTERS.choose(&mut self.rng).unwrap();
            match letter {
                '&' => self.html += "&amp;",
                '<' => self.html += "&lt;",
                _ => self.html.push(letter),
            }
            if !letter.is_whitespace() {
                self.letters.push((letter, emphasized));
            }
        }
    }

    fn inline(&mut self, depth: usize, emphasized: bool, linked: bool) {
        for _ in 0..self.rng.random_range(1..4) {
            self.text(emphasized);
            if depth == 0 {
                continue;
            }
            if self.rng.random_bool(0.2) {
                self.html += &format!("<span id='{}'/>", self.ids.len());
                self.ids.push(self.letters.len());
            }
            let tag = *["b", "i", "b", "i", "code", "sup", "sub", "a", "br"]
                .choose(&mut self.rng)
                .unwrap();
            match tag {
                "br" => self.html += "<br/>",
                "a" if linked => {}
                _ => {
                    let attributes = if tag == "a" { " href='#x'" } else { "" };
                    self.html += &format!("<{tag}{attributes}>");
                    let emphasized = emphasized || matches!(tag, "b" | "i");
                    self.inline(depth - 1, emphasized, linked || tag == "a");
                    self.html += &format!("</{tag}>");
                }
            }
        }
    }

    fn blocks(&mut self, depth: usize) {
        for _ in 0..self.rng.random_range(1..4) {
            match self.rng.random_range(0..if depth == 0 { 5 } else { 9 }) {
                0 | 1 => self.element("p", |it| it.inline(3, false, false)),
                2 => self.element("h3", |it| it.inline(2, false, false)),
                3 => self.element("pre", |it| {
                    (0..3).for_each(|_| it.text(false));
                }),
                4 => {
                    self.html += "<hr/>";
                    self.letters.push(('\x01', false));
                }
                5 => self.element("blockquote", |it| it.blocks(depth - 1)),
                6 | 7 => {
                    let tag = if self.rng.random() { "ul" } else { "ol" };
                    self.element(tag, |it| {
                        for _ in 0..it.rng.random_range(1..4) {
                            it.element("li", |it| match it.rng.random() {
                                true => it.inline(2, false, false),
                                false => it.blocks(depth - 1),
                            });
                        }
                    });
                }
                _ => self.element("table", |it| {
                    for _ in 0..it.rng.random_range(1..4) {
                        it.element("tr", |it| {
                            (0..3).for_each(|_| it.element("td", |it| it.inline(2, false, false)));
                        });
                    }
                }),
            }
        }
    }

    fn element(&mut self, tag: &str, within: impl FnOnce(&mut Self)) {
        self.html += &format!("<{tag}>");
        within(self);
        self.html += &format!("</{tag}>");
    }
}

/// The letters comrak reads in `node` that are no space, and whether each is emphasized; none of
/// those in code and headings say so.
fn letters<'a>(node: &'a AstNode<'a>, emphasized: bool, found: &mut Vec<(char, Option<bool>)>) {
    let value = &node.data().value;
    let emphasized = emphasized || matches!(value, NodeValue::Emph | NodeValue::Strong);
    if node.first_child().is_some() {
        return node
            .children()
            .for_each(|it| letters(it, emphasized, found));
    }
    let heading = node
        .ancestors()
        .any(|it| matches!(it.data().value, NodeValue::Heading(_)));
    let says = !heading && matches!(value, NodeValue::Text(_));
    let text = text(node);
    let read = text.chars().filter(|it| !it.is_whitespace());
    found.extend(read.map(|it| (it, says.then_some(emphasized))));
}

#[test]
fn random_documents_read_as_they_were_written() {
    for seed in 0..3000 {
        let mut random = Random {
            rng: StdRng::seed_from_u64(seed),
            html: String::new(),
            letters: Vec::new(),
            ids: Vec::new(),
        };
        random.blocks(2);
        let chapter = chapter(&Made::new().chapter("a.xhtml", &random.html), 0);
        let arena = Arena::new();
        let root = parse_document(&arena, &chapter.markdown, &options());
        let mut read = Vec::new();
        letters(root, false, &mut read);
        let said = |html: &str| format!("seed {seed}: {html}\n{}", chapter.markdown);
        let letter = |it: &(char, _)| it.0;
        assert_eq!(
            read.iter().map(|(it, _)| *it).collect::<String>(),
            random.letters.iter().map(letter).collect::<String>(),
            "{}",
            said(&random.html)
        );
        let text = text(root);
        for (id, at) in &chapter.ids {
            let before = random.ids[id.parse::<usize>().unwrap()];
            let read = text[..*at as usize]
                .chars()
                .filter(|it| !it.is_whitespace());
            // One past the end is at the last block.
            let past = before == random.letters.len();
            assert!(
                past || read.count() == before,
                "{id} {}",
                said(&random.html)
            );
        }
        // Only a sign may have lost its emphasis.
        for ((letter, says), (_, emphasized)) in read.iter().zip(&random.letters) {
            let Some(says) = *says else { continue };
            assert!(
                says == *emphasized || !says && !letter.is_alphanumeric(),
                "{letter} in {}",
                said(&random.html)
            );
        }
    }
}
