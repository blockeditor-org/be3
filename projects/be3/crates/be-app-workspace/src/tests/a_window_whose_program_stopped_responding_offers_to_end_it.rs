use super::*;

fn ask(fixture: &mut Fixture) {
    fixture.test.click("dock.editors.menu");
    fixture.settle();
    let row = {
        let document = fixture.test.document();
        let root = document.root().expect("the workspace has a root");
        let row = find_text(&document, root, "End program", Match::Contains)
            .expect("the window's menu offers to end its program");
        document.node_rect(row).expect("the row is laid out")
    };
    fixture.test.click(row.center());
    fixture.settle();
}

fn says(fixture: &Fixture, words: &str) -> bool {
    let document = fixture.test.document();
    let root = document.root().expect("the workspace has a root");
    find_text(&document, root, words, Match::Contains).is_some()
}

#[test]
fn a_window_whose_program_stopped_responding_offers_to_end_it() {
    let (mut fixture, _) = editor();
    let hung = TestWindow {
        unresponsive: true,
        ..window(3, "Terminal", None)
    };
    fixture.show_windows(std::slice::from_ref(&hung));
    fixture.settle();
    ask(&mut fixture);
    assert!(says(&fixture, "whatever it hasn't saved is lost"));
    fixture.test.click("workspace.end-program.cancel");
    fixture.settle();

    let foreign = TestWindow {
        foreign: true,
        ..hung
    };
    fixture.show_windows(&[foreign]);
    fixture.settle();
    ask(&mut fixture);
    assert!(
        says(&fixture, "it may go on running"),
        "one started from somewhere else is only disconnected"
    );
    fixture
        .test
        .snapshot("asking_to_end_a_program_started_from_somewhere_else");
    fixture.test.click("workspace.end-program.end");
    fixture.settle();
    let ended = fixture
        .test
        .take_host_calls(be_sdk_test::requested::end_program);
    assert_eq!(ended, [HostWindowId(3)]);
}
