use super::*;
use crate::types::{CaretHandle, TextCaret};

/// Each row's text is in a layer, as a text area's lines are, which keeps what it raises to
/// itself: the row is raised over the next, whose selection the handle hangs over.
#[test]
fn a_row_with_a_handle_in_a_layer_lies_over_the_rows_after_it() {
    let caret = |handle| TextCaret {
        handle: Some(handle),
        ..TextCaret::new(0, INK, 0.0)
    };
    let carets = move |row| match row {
        0 => vec![caret(CaretHandle::Start)],
        1 => vec![caret(CaretHandle::End)],
        _ => Vec::new(),
    };
    let markup = crate::running::render_to_string(|| {
        view! {
            <Root clear_color={PAPER}>
                <Offset offset={0.0}>
                    <VirtualList value={vec![0, 1, 2]} item_size={24.0}>|row: ReadSignal<i32>|
                        <Layers @test_id={format!("row.{}", row.get_untracked())}>
                            <Frame>
                                <Text carets={carets(row.get_untracked())}>"Row"</Text>
                            </Frame>
                        </Layers>
                    </VirtualList>
                </Offset>
            </Root>
        }
    });
    let raised = |row| {
        let (before, after) = markup.split_once(&format!("row.{row}")).expect("the row");
        let from = before.rfind('<').expect("its element");
        let tag = &before[from..].to_owned();
        let tag = format!("{tag}{}", after.split('>').next().unwrap_or_default());
        let (_, rise) = tag.split_once("z-index: ")?;
        rise.chars().next()
    };
    assert_eq!([0, 1, 2].map(raised), [Some('2'), Some('1'), None]);
}
