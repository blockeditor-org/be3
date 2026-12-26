use super::*;
use crate::primitives::*;
use crate::reactive::*;

#[test]
fn two_rows_tapped_quickly_are_clicked_once_each() {
    let _root = crate::reactive::RootScope::new();
    let around = create_signal(Vec::new());
    let clicked = create_signal(Vec::new());
    let document = build_node(move || {
        let list = beui::styled::Press::new().on_click_at(move |press: PointerPress| {
            around.update(|around| around.push(press.clicks));
        });
        view! {
            <Interactive presses={list.presses()} on_pointer={list.on_pointer()}>
                <List spacing=0.0>
                    <ForEach value={indices(2)}>|row: usize| {
                        let press = beui::styled::Press::new().on_click_at(
                            move |press: PointerPress| {
                                clicked.update(|clicked| clicked.push((row, press.clicks)));
                            },
                        );
                        view! {
                            <Interactive presses={press.presses()} on_pointer={press.on_pointer()}>
                                <Frame @test_id={format!("row.{row}")} height=40.0 />
                            </Interactive>
                        }
                    }</ForEach>
                </List>
            </Interactive>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    for row in [0, 1, 1, 0] {
        let at = harness.center(harness.find(&format!("row.{row}")));
        harness.touch(TouchPhase::Start, at);
        harness.touch(TouchPhase::End, at);
    }
    assert_eq!(
        clicked.get_untracked(),
        vec![(0, 1), (1, 1), (1, 2), (0, 1)]
    );
    assert_eq!(
        around.get_untracked(),
        vec![1, 2, 3, 4],
        "what holds both rows heard every tap"
    );
}
