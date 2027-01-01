use super::*;

#[test]
fn a_window_the_host_runs_gets_a_tab_until_its_program_closes_it() {
    let (mut fixture, _) = editor();

    fixture.show_windows(&[window(7, "Terminal", None)]);
    fixture.settle();

    assert_eq!(
        placed_windows(&fixture)
            .iter()
            .map(|(id, _)| *id)
            .collect::<Vec<_>>(),
        vec![7],
        "the window is placed for the host to draw"
    );
    assert!(fixture.says("Terminal"), "its tab carries its title");
    assert!(
        !fixture.says("No files of your own"),
        "it takes the pane beside the files"
    );

    fixture.show_windows(&[window(7, "~ - Terminal", None)]);
    fixture.settle();
    assert!(
        fixture.says("Terminal \u{2014} ~"),
        "the tab follows the title"
    );

    fixture.show_windows(&[]);

    assert!(placed_windows(&fixture).is_empty());
    assert!(
        fixture.says("No files of your own"),
        "the tab goes with the window"
    );
}
