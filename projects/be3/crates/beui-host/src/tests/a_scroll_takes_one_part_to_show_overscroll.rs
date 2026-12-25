use super::*;
use crate::reactive::*;

#[test]
#[should_panic(expected = "a Scroll takes one ScrollOverscroll")]
fn a_scroll_takes_one_part_to_show_overscroll() {
    let _root = crate::reactive::RootScope::new();
    build_node(move || {
        view! {
            <unstyled::Scroll>|_: crate::unstyled::ScrollHandle|
                <unstyled::ScrollViewport>
                    <unstyled::ScrollOverscroll>|_: ScrollOverscrollHandle|
                        <unstyled::ScrollOverscroll>|_: ScrollOverscrollHandle|
                            <Frame height=20.0 />
                        </unstyled::ScrollOverscroll>
                    </unstyled::ScrollOverscroll>
                </unstyled::ScrollViewport>
            </unstyled::Scroll>
        }
    });
}
