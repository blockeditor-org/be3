use std::ops::Range;

use super::*;

const LONG: &str = "a paragraph with a word as long as antidisestablishmentarianism in it, which wraps to a few rows, **bold** and `code`";
const TABLE: &str = "| one | two |\n| --- | :-: |\n| a | much wider than that |\n| b |\n";

/// A text with every kind of line, and of blocks that stand in place of one, each between others.
fn every_kind_of_line() -> (Host, String) {
    let host = Host::default();
    host.set_editable(true);
    host.set_organization_id(ORGANIZATION_ID);
    let ids = [0x0a, 0x0b, 0x0c, 0x0d, 0x0e].map(Uuid::from_u128);
    let [large, small, canvas, chip, gone] = ids;
    let link = |id: Uuid| block_url("https://example.com/", ORGANIZATION_ID, id);
    let shown = |name: &str, id: Uuid| format!("![{name}]({})", link(id));
    let of = |id: Uuid, mut info: BlockInfo| {
        info.id = id;
        info
    };
    let blocks = vec![
        of(large, picture([240, 120])),
        of(small, picture([12, 8])),
        of(canvas, linked(Uuid::from_u128(7), "Canvas")),
        of(chip, linked(Uuid::from_u128(7), "Chip")),
    ];
    host.set_blocks(BlockQuery::References(BLOCK_ID), blocks);
    host.set_blocks(BlockQuery::Block(gone), Vec::new());
    let lines = [
        "# A heading".to_owned(),
        shown("large.png", large),
        LONG.to_owned(),
        "## Another *one*".to_owned(),
        "- item".to_owned(),
        "  - within [a link](https://example.com/of_some_length) it".to_owned(),
        "- [ ] a task".to_owned(),
        "- [x] done".to_owned(),
        shown("small.png", small),
        "1. one".to_owned(),
        "2. two".to_owned(),
        "> quoted".to_owned(),
        "> - in a list".to_owned(),
        "> > twice".to_owned(),
        shown("Canvas", canvas),
        "```rust".to_owned(),
        "fn main() {".to_owned(),
        format!("    // {LONG}"),
        "}".to_owned(),
        "```".to_owned(),
        "".to_owned(),
        TABLE.to_owned(),
        "---".to_owned(),
        shown("Gone", gone),
        shown("large.png", large),
        format!("beside {} here", link(chip)),
        "tabs\there\u{1}  ".to_owned(),
        "- ".to_owned(),
        "-".to_owned(),
        "last".to_owned(),
    ];
    (host, lines.join("\n"))
}

/// Shows it all, on a phone or not.
fn opened(phone: bool) -> (BeuiTest<TextRoot>, String) {
    let (host, text) = every_kind_of_line();
    let editor = BeuiTest::<TextRoot>::new(open(&host, BLOCK_ID));
    let editor = match phone {
        true => editor.with_size(Vec2::new(411.0, 3000.0)).on_phone(),
        false => editor.with_size(Vec2::new(500.0, 3000.0)),
    };
    let mut editor = editor;
    editor.hold(None, TextBlock::of(&text));
    editor.run();
    (editor, text)
}

/// The lines of a text, without their newlines.
fn lines(text: &str) -> Vec<Range<usize>> {
    let mut start = 0;
    text.split('\n')
        .map(|line| {
            let range = start..start + line.len();
            start = range.end + 1;
            range
        })
        .collect()
}

/// Where everything of the text is, and what stands in it.
#[derive(Debug, PartialEq)]
struct Places {
    carets: Vec<Option<beui::Rect>>,
    blocks: Vec<beui::Rect>,
}

fn places(editor: &mut BeuiTest<TextRoot>) -> Places {
    let blocks = editor.every_child().into_iter().map(|child| child.rect);
    // Down the text, whichever is drawn last.
    let mut blocks: Vec<beui::Rect> = blocks.collect();
    blocks.sort_by(|one, other| one.min.y.total_cmp(&other.min.y));
    Places {
        carets: carets(editor),
        blocks,
    }
}

/// The lines that are elsewhere than they were, and what brought them there.
struct Shifts<'a> {
    text: &'a str,
    rest: Places,
    told: Vec<String>,
}

impl Shifts<'_> {
    fn look(&mut self, editor: &mut BeuiTest<TextRoot>, by: &str) {
        editor.run();
        let now = places(editor);
        if now == self.rest {
            return;
        }
        let moved = |line: &Range<usize>| {
            let own = |places: &Places| places.carets[line.start..=line.end].to_vec();
            own(&now) != own(&self.rest)
        };
        let first = lines(self.text).into_iter().find(moved);
        let line = first.map_or("a block", |line| &self.text[line]);
        self.told.push(format!("{by}: {line:?} moved"));
    }

    fn none(self) {
        assert!(self.told.is_empty(), "{:#?}", self.told);
    }
}

fn shifts<'a>(editor: &mut BeuiTest<TextRoot>, text: &'a str) -> Shifts<'a> {
    let rest = places(editor);
    assert_eq!(rest.carets.len(), text.len() + 1);
    assert_eq!(rest.blocks.len(), 4);
    Shifts {
        text,
        rest,
        told: Vec::new(),
    }
}

#[test]
fn moving_the_caret_by_keys_or_with_a_mouse_shifts_nothing() {
    let (mut editor, text) = opened(false);
    let mut shifts = shifts(&mut editor, &text);
    editor.click("text.surface");
    shifts.look(&mut editor, "a click");
    editor.key(Key::Home, Modifiers::CTRL);
    let selected = |editor: &BeuiTest<TextRoot>| area(editor).selection_ranges();
    // Into the text of a block from its end, and back through all of it.
    for (key, end) in [(Key::ArrowRight, text.len()), (Key::ArrowLeft, 0)] {
        loop {
            let before = selected(&editor);
            editor.key(key, Modifiers::NONE);
            if selected(&editor) == before {
                break;
            }
            let by = format!("{key:?} to {:?}", selected(&editor));
            shifts.look(&mut editor, &by);
        }
        assert_eq!(selected(&editor), [end..end]);
    }
    for modifiers in [Modifiers::NONE, Modifiers::SHIFT] {
        editor.key(Key::End, Modifiers::CTRL);
        for _ in 0..80 {
            editor.key(Key::ArrowUp, modifiers);
            let by = format!("up to {:?}", selected(&editor));
            shifts.look(&mut editor, &by);
        }
        assert_eq!(selected(&editor)[0].start, 0);
    }
    for line in lines(&text) {
        area(&editor).select(line.start..line.start);
        shifts.look(&mut editor, &format!("the caret put at {}", line.start));
        others(&mut editor, &[(6, line.start, line.end)]);
        shifts.look(&mut editor, &format!("another's at {line:?}"));
        let at = shifts.rest.carets[line.start].expect("it is laid out");
        let on = editor.rect_of("text.surface").min + at.center().to_vec2();
        editor.hover(on);
        shifts.look(&mut editor, &format!("the pointer over {line:?}"));
        editor.click(on);
        shifts.look(&mut editor, &format!("a click on {line:?}"));
    }
    editor.key(Key::A, Modifiers::CTRL);
    shifts.look(&mut editor, "all of it selected");
    shifts.none();
}

#[test]
fn moving_the_caret_with_a_finger_shifts_nothing() {
    let (mut editor, text) = opened(true);
    let mut shifts = shifts(&mut editor, &text);
    for line in lines(&text) {
        let at = shifts.rest.carets[line.end].expect("it is laid out");
        let on = editor.rect_of("text.surface").min + at.center().to_vec2();
        editor.tap(on);
        shifts.look(&mut editor, &format!("a tap on {line:?}"));
        editor.tap(on);
        shifts.look(&mut editor, &format!("another on {line:?}"));
        area(&editor).select(line.start..line.start);
        shifts.look(&mut editor, &format!("the caret put at {}", line.start));
    }
    for block in shifts.rest.blocks.clone() {
        editor.tap(block.center());
        shifts.look(&mut editor, &format!("a tap on the block at {block:?}"));
    }
    shifts.none();
}
