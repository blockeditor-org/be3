use super::*;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn escape_and_back_end_a_rename_before_selecting_with_a_finger() {
    let _root = crate::reactive::RootScope::new();
    let editing = create_signal(None::<usize>);
    let selected = create_signal(Vec::<usize>::new());
    let document = build_node(move || {
        view! {
            <Collection
                item={|key: usize| CollectionItem {
                    label: format!("row {key}"),
                    ..CollectionItem::default()
                }}
                editing
                on_edit={move |key: usize| editing.set(Some(key))}
                on_rename={move |_: (usize, String)| editing.set(None)}
                on_cancel_edit={move |_: usize| editing.set(None)}
                selected={create_memo(move || selected.get())}
                on_select={selected}
            >||
                <CollectionList
                    keys={vec![0usize, 1, 2]}
                    entry_test_id={|key: usize| format!("row.{key}")}
                />
            </Collection>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let selecting = |harness: &Harness| {
        (harness
            .document()
            .find_test_id("collection.selection.count"))
        .is_some()
    };
    let ends: [fn(&mut Harness); 2] = [
        |harness| harness.key(Key::Escape, Modifiers::NONE),
        |harness| {
            harness.frame(vec![Input::Back(BackGesture::Invoked)]);
        },
    ];
    for end in ends {
        let at = harness.center(harness.find("row.1"));
        harness.touch(TouchPhase::Start, at);
        harness.advance(crate::input::LONG_PRESS_DELAY);
        harness.frame(Vec::new());
        harness.touch(TouchPhase::End, at);
        harness.settle();
        harness.key(Key::F2, Modifiers::NONE);
        harness.settle();
        assert_eq!(editing.get_untracked(), Some(1));

        end(&mut harness);
        harness.settle();
        assert_eq!(editing.get_untracked(), None);
        assert!(selecting(&harness));
        end(&mut harness);
        harness.settle();
        assert!(!selecting(&harness));
        assert_eq!(selected.get_untracked(), [1], "still selected");
    }
}
