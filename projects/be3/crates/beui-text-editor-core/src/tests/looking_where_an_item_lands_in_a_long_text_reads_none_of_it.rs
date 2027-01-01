use std::borrow::Cow;
use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

use super::*;
use crate::document::{DocumentEdit, DocumentRead, TextIndentation};
use crate::rich::Formats;

/// A text that counts the bytes read of it.
struct Counted {
    text: TextBuffer,
    read: Rc<Cell<usize>>,
}

struct CountedRead<'a> {
    text: Box<dyn DocumentRead + 'a>,
    read: Rc<Cell<usize>>,
}

impl DocumentRead for CountedRead<'_> {
    fn len(&self) -> usize {
        self.text.len()
    }

    fn chunk(&self, index: usize) -> &[u8] {
        self.text.chunk(index)
    }

    fn anchor(&self, index: usize) -> Option<Pos> {
        self.text.anchor(index)
    }

    fn anchor_index(&self, anchor: Pos) -> Option<usize> {
        self.text.anchor_index(anchor)
    }

    fn deleted_anchor_index(&self, anchor: Pos) -> Option<usize> {
        self.text.deleted_anchor_index(anchor)
    }

    fn formats(&self) -> Option<Arc<Formats>> {
        self.text.formats()
    }

    fn language(&self) -> TextLanguage {
        self.text.language()
    }

    fn indentation(&self) -> TextIndentation {
        self.text.indentation()
    }

    fn slice(&self, range: Range<usize>) -> Cow<'_, [u8]> {
        self.read.set(self.read.get() + range.len());
        self.text.slice(range)
    }
}

impl Document for Counted {
    fn read(&self) -> Option<Box<dyn DocumentRead + '_>> {
        Some(Box::new(CountedRead {
            text: self.text.read()?,
            read: Rc::clone(&self.read),
        }))
    }

    fn revision(&self) -> u64 {
        self.text.revision()
    }

    fn changes_since(&self, revision: u64) -> Option<TextChanges> {
        self.text.changes_since(revision)
    }

    fn set_language(&self, language: TextLanguage) {
        self.text.set_language(language);
    }

    fn set_indentation(&self, indentation: TextIndentation) {
        self.text.set_indentation(indentation);
    }

    fn edit(&self, cursors: Vec<CursorPosition>, edit: &mut dyn FnMut(&mut dyn DocumentEdit)) {
        self.text.edit(cursors, edit);
    }

    fn finish_history_group(&self) {
        self.text.finish_history_group();
    }

    fn undo(&self) -> Option<Vec<CursorPosition>> {
        self.text.undo()
    }

    fn redo(&self) -> Option<Vec<CursorPosition>> {
        self.text.redo()
    }
}

#[test]
fn looking_where_an_item_lands_in_a_long_text_reads_none_of_it() {
    let item = "- an item\n";
    let read = Rc::new(Cell::new(0));
    let mut editor = Core::new(Arc::new(Counted {
        text: TextBuffer::new(item.repeat(20_000)),
        read: Rc::clone(&read),
    }));
    editor.set_language(TextLanguage::Markdown);
    // How many times over it was read.
    let reads = |editor: &mut Core, act: &dyn Fn(&mut Core)| {
        read.set(0);
        act(editor);
        // As a text area does after each change.
        editor.highlight();
        editor.lines();
        read.get() as f32 / (item.len() * 20_000) as f32
    };
    let type_one = |editor: &mut Core| editor.execute_command(EditorCommand::InsertText(b"a"));
    reads(&mut editor, &type_one);
    let typed = reads(&mut editor, &type_one);
    let asked = reads(&mut editor, &|editor| {
        let item = editor.list_item(10_000).expect("it is one");
        for line in 10_010..10_050 {
            assert!(editor.list_gap(&item, line).is_some());
        }
    });
    let moved = reads(&mut editor, &|editor| {
        let lines = editor.lines();
        let [item, to] = [10_000, 10_010].map(|line| editor.position(lines.start(line)));
        editor.execute_command(EditorCommand::MoveItem { item, to, depth: 0 });
    });
    assert!(
        asked == 0.0 && moved <= typed + 1.0,
        "typing reads it {typed} times, looking for a gap {asked}, moving {moved}"
    );
}
