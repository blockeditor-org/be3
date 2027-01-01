use super::*;
use crate::MainPointer;
use crate::reactive::*;
use crate::styled::{List, Space, Text, TextSize};

/// Every named size is drawn in whole points, each larger than the one before, and changes with
/// the main pointer while it is shown.
#[test]
fn text_grows_as_a_finger_takes_the_mouses_place() {
    let _root = crate::reactive::RootScope::new();
    let scale = std::rc::Rc::new(std::cell::Cell::new(None));
    let seen = std::rc::Rc::clone(&scale);
    let line = NodeRef::new();
    let shown = line.clone();
    let document = build_node(move || {
        seen.set(Some(use_text_scale()));
        view! {
            <List spacing=Space::None>
                <Text @node_ref=&line>"A line of text"</Text>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    let scale = scale.get().unwrap();
    let mut sizes = |pointer| {
        harness.main_pointer(pointer);
        harness.settle();
        let sizes = TextSize::ALL.map(|size| size.at(scale.get_untracked()));
        (sizes, harness.rect(shown.get()).height())
    };
    let desktop = sizes(MainPointer::Fine);
    let phone = sizes(MainPointer::Coarse);
    assert_eq!(desktop.0, [12.0, 13.0, 14.0, 16.0, 18.0, 26.0, 36.0, 48.0]);
    assert_eq!(phone.0, [14.0, 15.0, 16.0, 18.0, 20.0, 28.0, 38.0, 50.0]);
    assert!(phone.1 > desktop.1, "{} to {}", desktop.1, phone.1);
    assert_eq!(sizes(MainPointer::Fine), desktop, "and back");

    for permille in 500..=3000 {
        let scale = crate::TextScale::new(permille as f32 / 1000.0);
        let sizes = TextSize::ALL.map(|size| size.at(scale));
        // Smaller than usual, sizes a point apart may be drawn as one.
        let apart = |a: &f32, b: &f32| a < b || (permille < 1000 && a == b);
        assert!(sizes.is_sorted_by(apart), "{permille}: {sizes:?}");
    }
}
