use super::*;

/// A dialog whose app stopped too often, was ended or could not start has nobody left to answer a
/// dismissal, so its placer hears it dismissed; one still opening stays.
#[test]
fn a_dialog_that_shows_nothing_closes() {
    let answer = |error: Option<&str>| {
        let child = ShownChild {
            shows: Some(Shown::Dialog(be_wasm_stack_api::ShownDialog {
                content: Vec::new(),
                sheet: false,
                done: false,
            })),
            shown_in: None,
            error: error.map(str::to_owned),
            ..shown_in(1, 3, 4)
        };
        let facts = ChildFacts::<crate::instance_host::InstanceHost> {
            shown: None,
            will_show: None,
            creation: None,
            by_shell: false,
            desktop: false,
        };
        child_status((1, 2, 10), &child, facts).answer
    };
    assert_eq!(answer(None), None);
    assert_eq!(
        answer(Some("Text was ended")),
        Some(DialogAnswer::Dismissed)
    );
}
