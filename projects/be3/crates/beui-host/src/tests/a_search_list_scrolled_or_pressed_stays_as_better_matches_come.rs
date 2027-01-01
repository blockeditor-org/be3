use super::*;
use crate::reactive::*;
use crate::styled::*;

fn item(key: String) -> CommandPaletteItem {
    CommandPaletteItem {
        title: key.clone(),
        key,
        ..CommandPaletteItem::default()
    }
}

/// What is under the finger, or was scrolled to, stays there as more is found, and above it.
#[test]
fn a_search_list_scrolled_or_pressed_stays_as_better_matches_come() {
    let _root = crate::reactive::RootScope::new();
    let numbered = |name: &'static str| (0..60).map(move |at| item(format!("{name} {at:02}")));
    let listed = create_signal(numbered("plum").collect::<Vec<_>>());
    let document = build_node(move || {
        view! {
            <SearchList items={listed} focused=true id="list" />
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    harness.type_text("p");
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    let top = |harness: &Harness, key: &str| {
        let row = harness
            .document()
            .find_test_id(&format!("list.item.{key}"))
            .expect("it is listed");
        harness.rect(row).top()
    };
    let better_come = |harness: &mut Harness, name: &'static str| {
        listed.update(|listed| {
            listed.splice(0..0, numbered(name));
        });
        harness.frame(Vec::new());
        harness.frame(Vec::new());
    };
    let pressed = harness
        .document()
        .find_test_id("list.item.plum 03")
        .expect("it is listed");
    let pressed = harness.center(pressed);
    let was = top(&harness, "plum 03");
    harness.touch(TouchPhase::Start, pressed);
    harness.frame(Vec::new());
    better_come(&mut harness, "p0");
    assert_eq!(top(&harness, "plum 03"), was, "it stays under the finger");
    harness.touch(TouchPhase::Cancel, pressed);
    harness.frame(Vec::new());

    harness.key(Key::Backspace, Modifiers::NONE);
    harness.type_text("p");
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    let up = pos2(pressed.x, pressed.y - 100.0);
    harness.touch(TouchPhase::Start, pressed);
    harness.touch(TouchPhase::Move, up);
    harness.touch(TouchPhase::End, up);
    harness.frames_to_settle();
    let was = top(&harness, "p0 08");
    better_come(&mut harness, "p ");
    assert_eq!(
        top(&harness, "p0 08"),
        was,
        "it stays where it was scrolled to"
    );
}
