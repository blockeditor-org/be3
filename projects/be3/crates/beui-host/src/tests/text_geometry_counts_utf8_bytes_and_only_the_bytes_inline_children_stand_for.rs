use super::*;
use crate::icons::ICON_STAR;
use crate::primitives::*;
use crate::primitives::{Gap, Icon, Span};
use crate::reactive::*;
use crate::{Color32, FontId, TextGlyph};

struct Laid {
    harness: Harness,
    text: NodeId,
}

impl Laid {
    fn read<R>(&mut self, read: impl FnOnce(&TextGeometry) -> R) -> R {
        let text = self.text;
        crate::native::with_reactive_scope(self.harness.document_mut(), || {
            measure_text(text)
                .with_untracked(|laid| read(laid.as_ref().expect("a laid-out text is measured")))
        })
    }
}

fn laid_out(document: Document, text: NodeRef) -> Laid {
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    Laid {
        harness,
        text: text.get(),
    }
}

fn bytes(geometry: &TextGeometry) -> std::ops::Range<usize> {
    let lines = geometry.lines();
    lines[0].bytes.start..lines[lines.len() - 1].bytes.end
}

fn carets(geometry: &TextGeometry, end: usize) -> Vec<Option<Rect>> {
    (0..=end)
        .map(|index| geometry.caret_rect(index, 1.0))
        .collect()
}

#[test]
fn text_geometry_counts_utf8_bytes_and_only_the_bytes_inline_children_stand_for() {
    let _root = crate::reactive::RootScope::new();
    let font = FontId::proportional(14.0);

    let text = NodeRef::new();
    let mut wide = laid_out(
        build_node(move || {
            view! {
                <List spacing=0.0>
                    <Text @node_ref=&text color=Color32::WHITE>"a\u{e9}\u{20ac}b"</Text>
                </List>
            }
        }),
        text,
    );
    assert_eq!(
        wide.read(bytes),
        0..7,
        "offsets are UTF-8 bytes: a, \u{e9} (2), \u{20ac} (3), b"
    );
    let after_e = wide
        .read(|laid| laid.caret_rect(3, 1.0))
        .expect("a byte index has a caret");
    let after_euro = wide
        .read(|laid| laid.caret_rect(6, 1.0))
        .expect("a byte index has a caret");
    assert!(after_e.min.x < after_euro.min.x);
    assert_eq!(
        wide.read(|laid| laid.index_at(after_euro.center())),
        Some(6),
        "the index under a caret is its byte offset"
    );

    let text = NodeRef::new();
    let mut gapped = laid_out(
        build_node(move || {
            view! {
                <List spacing=0.0>
                    <Text @node_ref=&text color=Color32::WHITE>
                        "ab"
                        <Gap width=20.0 />
                        <Icon glyph={Some(ICON_STAR)} />
                        "cd"
                    </Text>
                </List>
            }
        }),
        text,
    );
    assert_eq!(gapped.read(bytes), 0..4, "a Gap and an Icon hold no bytes");

    let text = NodeRef::new();
    let mut item = laid_out(
        build_node(move || {
            view! {
                <List spacing=0.0>
                    <Text @node_ref=&text color=Color32::WHITE>
                        "ab"
                        <TextItem>
                            <Frame width=10.0 height=10.0 />
                        </TextItem>
                        "cd"
                    </Text>
                </List>
            }
        }),
        text,
    );
    assert_eq!(
        item.read(bytes),
        0..7,
        "an inline TextItem with no text stands for U+FFFC, three bytes"
    );

    let text = NodeRef::new();
    let mut described = laid_out(
        build_node(move || {
            let stands = Some(std::rc::Rc::<str>::from("- "));
            view! {
                <List spacing=0.0>
                    <Text @node_ref=&text color=Color32::WHITE>
                        <TextItem text={stands}>
                            <Frame width=10.0 height=10.0 />
                        </TextItem>
                        "cd"
                    </Text>
                </List>
            }
        }),
        text,
    );
    assert_eq!(
        described.read(bytes),
        0..4,
        "an inline TextItem given text stands for that text's bytes"
    );

    let text = NodeRef::new();
    let mut anchored = laid_out(
        build_node(move || {
            view! {
                <List spacing=0.0>
                    <Text @node_ref=&text color=Color32::WHITE>
                        "abcd"
                        <TextItem at={Some(1)}>
                            <Frame width=10.0 height=10.0 />
                        </TextItem>
                    </Text>
                </List>
            }
        }),
        text,
    );
    assert_eq!(
        anchored.read(bytes),
        0..4,
        "a TextItem placed at an index holds no bytes"
    );

    let text = NodeRef::new();
    let mut plain = laid_out(
        build_node(move || {
            view! {
                <List spacing=0.0>
                    <Text @node_ref=&text color=Color32::WHITE>
                        <Span>"a b\tc"</Span>
                    </Text>
                </List>
            }
        }),
        text,
    );
    let text = NodeRef::new();
    let mut marked = laid_out(
        build_node(move || {
            let glyphs = vec![
                TextGlyph::new(1..2, "\u{b7}", font, Color32::WHITE),
                TextGlyph::new(3..4, "\u{2192}", font, Color32::WHITE),
            ];
            view! {
                <List spacing=0.0>
                    <Text @node_ref=&text color=Color32::WHITE glyphs={glyphs}>
                        <Span>"a b\tc"</Span>
                    </Text>
                </List>
            }
        }),
        text,
    );
    assert_eq!(
        marked.read(bytes),
        plain.read(bytes),
        "a glyph counts as the bytes it is drawn over"
    );
    assert_eq!(
        marked.read(|laid| carets(laid, 5)),
        plain.read(|laid| carets(laid, 5)),
        "a glyph takes no room: every caret sits where it would without it"
    );
}
