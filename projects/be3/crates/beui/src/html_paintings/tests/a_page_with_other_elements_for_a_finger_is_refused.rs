use super::*;
use crate::MainPointer;
use crate::reactive::view;

/// A server sends one page for every pointer, so what it holds can't go by the pointer.
#[test]
#[should_panic(expected = "only styles can go by the main pointer")]
fn a_page_with_other_elements_for_a_finger_is_refused() {
    crate::html::render_to_string(|| {
        let pointer = use_main_pointer();
        let name = create_memo(move || match pointer.get() {
            MainPointer::Fine => "Click".to_owned(),
            MainPointer::Coarse => "Tap".to_owned(),
        });
        view! {
            <Root>
                <Text>{name}</Text>
            </Root>
        }
    });
}
