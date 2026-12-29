use super::*;

#[test]
fn a_press_on_the_files_add_button_closes_a_canvas_menu_and_opens_theirs() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.click("#infinite-canvas.dock.block");
    host.wait("#picker.search");

    let (canvas_more_x, _, _, _) = host.place("#picker.search");
    open_add_to_my_files(&mut host);
    host.wait("#picker.search");
    let (files_x, _, files_width, _) = host.place("#workspace.files");
    let (more_x, _, _, _) = host.place("#picker.search");
    assert_eq!(host.count("#picker.search"), 1, "the canvas's menu closes");
    assert!(
        more_x < files_x + files_width && more_x != canvas_more_x,
        "and the press goes on to the files' button, which opens their own menu at {more_x}"
    );
    host.snapshot("a_press_on_the_files_add_button_closes_a_canvas_menu_and_opens_theirs");
    host.close();
}
