use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use super::*;
use crate::reactive::*;
use crate::styled::{List, ListItem, SelectableText, Space, Text, TextArea, TextInput};
use crate::unstyled::{Definition, Definitions, Meaning, PartOfSpeech, provide_dictionary};

/// What the dictionary of these tests says: that `light` is a lamp, and nothing of any other word.
fn said_of(text: &str) -> Definitions {
    let lamp = Definition {
        word: "light".to_owned(),
        part: PartOfSpeech::Noun,
        meanings: vec![Meaning {
            text: "a lamp".to_owned(),
            examples: vec!["turn off the light".to_owned()],
        }],
    };
    Definitions {
        entries: Some(lamp).filter(|_| text == "light").into_iter().collect(),
        credit: "Those who made it".to_owned(),
    }
}

/// An area, a field, a masked field and a selectable text, each of the words `light Haus`.
struct Texts {
    harness: Harness,
    nodes: [NodeRef; 4],
    asked: Rc<RefCell<Vec<String>>>,
}

impl Texts {
    fn new() -> Self {
        let nodes: [NodeRef; 4] = std::array::from_fn(|_| NodeRef::new());
        let [area, field, masked, selectable] = nodes;
        let asked = Rc::<RefCell<Vec<String>>>::default();
        let asking = Rc::clone(&asked);
        let document = build_node(move || {
            provide_dictionary(move |text: String| {
                let said = said_of(&text);
                asking.borrow_mut().push(text);
                std::future::ready(Ok(said))
            });
            let written = Arc::new(beui_text_editor_core::TextBuffer::new(&b"light Haus"[..]));
            let state = TextAreaState::new(written);
            let words = || create_signal("light Haus".to_owned());
            view! {
                <List spacing=Space::Xl2>
                    <ListItem length=60.0>
                        <TextArea @node_ref=&area state line_numbers=false />
                    </ListItem>
                    <TextInput @node_ref=&field label="Field" value={words()} />
                    <TextInput
                        @node_ref=&masked
                        label="Masked"
                        kind={crate::unstyled::InputKind::Password}
                        value={words()}
                    />
                    <SelectableText @node_ref=&selectable>
                        <Text>"light Haus"</Text>
                    </SelectableText>
                </List>
            }
        });
        let mut harness = Harness::sized(document, vec2(400.0, 700.0));
        harness.settle();
        Self { harness, nodes, asked }
    }

    fn shown(&self, text: &str) -> Option<Pos2> {
        let document = self.harness.document();
        let found = find_text(document, document.root()?, text, Match::Exact)?;
        Some(self.harness.center(found))
    }

    /// Where the first word of a text is.
    fn first_word(&self, text: NodeRef) -> Pos2 {
        let rect = self.harness.rect(text.get());
        let down = match text == self.nodes[3] {
            true => rect.center().y,
            false => rect.top() + 18.0,
        };
        pos2(rect.left() + 20.0, down)
    }

    fn press(&mut self, at: Pos2, button: PointerButton) {
        self.harness.frame(vec![Input::PointerMoved(at)]);
        for pressed in [true, false] {
            self.harness.frame(vec![Input::PointerButton {
                pos: at,
                button,
                pressed,
            }]);
        }
        self.harness.settle();
    }

    fn tap(&mut self, at: Pos2) {
        self.harness.touch(TouchPhase::Start, at);
        self.harness.touch(TouchPhase::End, at);
        self.harness.settle();
    }
}

#[test]
fn a_selected_word_is_looked_up_from_the_menu_of_every_text_but_a_masked_one() {
    let _root = crate::reactive::RootScope::new();
    for (text, masked) in [(0, false), (1, false), (2, true), (3, false)] {
        let mut texts = Texts::new();
        let at = texts.first_word(texts.nodes[text]);
        texts.press(at, PointerButton::Primary);
        texts.press(at, PointerButton::Primary);
        texts.press(at, PointerButton::Secondary);
        assert!(
            texts.shown("Select All").is_some(),
            "text {text} opens its menu"
        );
        let item = texts.shown("Look Up");
        assert_eq!(item.is_some(), !masked, "text {text} by a right click");
        if let Some(item) = item {
            texts.press(item, PointerButton::Primary);
            assert_eq!(*texts.asked.borrow(), ["light"], "text {text}");
            for shown in ["a lamp", "turn off the light", "Those who made it"] {
                assert!(texts.shown(shown).is_some(), "text {text} shows {shown}");
            }
        }
    }
}

#[test]
fn a_finger_looks_a_word_up_from_the_toolbar_over_it_in_a_sheet() {
    let _root = crate::reactive::RootScope::new();
    for (text, masked) in [(0, false), (1, false), (2, true), (3, false)] {
        let mut texts = Texts::new();
        let at = texts.first_word(texts.nodes[text]);
        texts.harness.touch(TouchPhase::Start, at);
        texts.harness.advance(Duration::from_millis(600));
        texts.harness.frame(Vec::new());
        texts.harness.touch(TouchPhase::End, at);
        texts.harness.settle();
        let item = texts.shown("Look Up");
        assert_eq!(item.is_some(), !masked, "text {text} by a held finger");
        if let Some(item) = item {
            texts.tap(item);
            assert_eq!(*texts.asked.borrow(), ["light"], "text {text}");
            assert!(texts.shown("a lamp").is_some(), "text {text} shows it");
            let credit = texts
                .shown("Those who made it")
                .expect("the credit is shown");
            assert!(credit.y > 500.0, "in a sheet from the window's bottom");
        }
    }
}

#[test]
fn a_word_the_dictionary_lacks_is_said_to_be_lacking() {
    let _root = crate::reactive::RootScope::new();
    let mut texts = Texts::new();
    let rect = texts.harness.rect(texts.nodes[3].get());
    let at = pos2(rect.left() + 45.0, rect.center().y);
    texts.press(at, PointerButton::Primary);
    texts.press(at, PointerButton::Primary);
    texts.press(at, PointerButton::Secondary);
    let item = texts.shown("Look Up").expect("the menu offers it");
    texts.press(item, PointerButton::Primary);
    assert!(
        texts
            .shown("\u{201c}Haus\u{201d} isn't in the English dictionary.")
            .is_some()
    );
}

#[test]
fn what_is_selected_over_lines_or_is_long_is_not_looked_up() {
    let _root = crate::reactive::RootScope::new();
    for (words, offered) in [
        ("give up".to_owned(), true),
        ("one\ntwo".to_owned(), false),
        ("a".repeat(60), true),
        ("a".repeat(61), false),
    ] {
        let said = words.clone();
        let mut text = TouchedText::placed(&words, |state, area| {
            provide_dictionary(|_: String| std::future::ready(Ok(said_of(""))));
            view! {
                <TextArea @node_ref=&area state={state} />
            }
        });
        let at = text.at(0, 4.0);
        text.tap(at);
        text.harness.key(Key::A, Modifiers::CTRL);
        text.harness.frame(vec![Input::PointerMoved(at)]);
        for pressed in [true, false] {
            text.harness.frame(vec![Input::PointerButton {
                pos: at,
                button: PointerButton::Secondary,
                pressed,
            }]);
        }
        text.harness.settle();
        let document = text.harness.document();
        let item = find_text(document, text.root, "Look Up", Match::Exact);
        assert_eq!(item.is_some(), offered, "{said:?}");
    }
}

#[test]
fn without_a_dictionary_nothing_offers_to_look_a_word_up() {
    let _root = crate::reactive::RootScope::new();
    let mut text = TouchedText::new("light");
    let at = text.at(0, 8.0);
    text.hold(at);
    text.harness.touch(TouchPhase::End, at);
    assert_eq!(text.offers(), ["Copy", "Cut", "Paste"]);
    let document = text.harness.document();
    assert!(find_text(document, text.root, "Look Up", Match::Exact).is_none());
}
