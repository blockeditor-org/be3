use be_sdk_beui::EditorExt;
use be_sdk_beui::be_block_content::{EditorView, ViewStateKind};
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use be_wasm_schema::Schema;

use super::*;

#[derive(PartialEq, Schema)]
#[schema(unfrozen)]
struct Scrolled(u32);

impl ViewStateKind for Scrolled {
    const ID: Uuid = Uuid::from_u128(1);
}

#[derive(PartialEq, Schema)]
#[schema(unfrozen)]
struct Numbered(bool);

impl ViewStateKind for Numbered {
    const ID: Uuid = Uuid::from_u128(2);
}

thread_local! {
    static EDITOR: Cell<Option<Editor>> = const { Cell::new(None) };
    /// What the reader of `Numbered` read, each time it was woken.
    static READ: RefCell<Vec<Option<bool>>> = const { RefCell::new(Vec::new()) };
}

struct KeepingRoot;

#[component]
impl BeuiRoot for KeepingRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        EDITOR.set(Some(editor));
        create_effect(move || {
            if let Ok(numbered) = editor.view_state::<Numbered>().get() {
                READ.with_borrow_mut(|read| read.push(numbered.map(|kept| kept.0)));
            }
        });
        view! {
            <Root>
                <Text>{"kept"}</Text>
            </Root>
        }
    }
}

#[test]
fn keeping_one_kind_of_view_state_wakes_no_reader_of_another() {
    let host = Host::default();
    let view = Uuid::new_v4();
    host.set_view_block(Some(view));
    let block = Uuid::new_v4();
    let mut test: BeuiTest<KeepingRoot> = BeuiTest::new(open(&host, block));
    test.hold(Some(view), EditorView::document(Some(block)));
    test.run();
    let editor = EDITOR.get().expect("the editor is shown");
    let read = || READ.with_borrow(Vec::clone);
    assert_eq!(read(), [None], "nothing is kept yet");

    for line in 1..4 {
        editor.view_state().set(Some(Scrolled(line)));
        test.run();
    }
    let scrolled = editor.view_state::<Scrolled>().get_untracked();
    assert!(scrolled.is_ok_and(|kept| kept == Some(Scrolled(3))));
    assert_eq!(read(), [None], "where it is scrolled is another kind");

    editor.view_state().set(Some(Numbered(true)));
    test.run();
    assert_eq!(read(), [None, Some(true)], "its own kind is heard");
}

test_editor!(KeepingRoot);
