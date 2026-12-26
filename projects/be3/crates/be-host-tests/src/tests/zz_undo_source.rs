use super::*;

fn moved(undone_on_the_target: bool) {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.dock");
    eprintln!("XX 1");
    add_to_canvas(&mut host, "Checklist");
    start_adding_to_my_files(&mut host, "Canvas");
    host.type_text("Sketch");
    eprintln!("XX 2");
    host.key("Enter");
    eprintln!("XX 3");
    host.wait("TreeItem \"Sketch\"");
    eprintln!("XX 4");
    host.wait("Tab \"Sketch\" selected");
    eprintln!("XX 5");
    host.run(&["drag", "Tab \"Sketch\"", "1090,400"]);
    eprintln!("XX 6");
    host.run(&["settle"]);
    eprintln!("XX 7");
    host.pause(2000);
    eprintln!("XX 8");
    host.synced();
    eprintln!("XX 9");
    let panes: Vec<[f32; 4]> = host
        .tree()
        .lines()
        .filter(|line| line.contains("Pane \"Canvas\""))
        .filter_map(place_in)
        .collect();
    let [canvas, sketch] = panes[..] else {
        panic!("the canvases are side by side: {panes:?}");
    };
    let [(_, card)] = &cards(&mut host)[..] else {
        panic!("one card:\n{}", host.tree());
    };
    let from = (card[0] + card[2] / 3.0, card[1] + 26.0);
    let to = middle(sketch);
    host.run(&["down", &format!("{},{}", from.0, from.1)]);
    eprintln!("XX 10");
    for to in [(from.0 + 30.0, from.1 + 30.0), to] {
        host.run(&["move", &format!("{},{}", to.0, to.1)]);
    }
    host.wait("#root.carried");
    eprintln!("XX 11");
    host.run(&["up"]);
    eprintln!("XX 12");
    glide(&mut host);
    host.synced();
    eprintln!("XX 13");
    let was = host.tree();
    let on = if undone_on_the_target { sketch } else { canvas };
    host.run(&["click", &format!("{},{}", on[0] + 24.0, on[1] + on[3] - 90.0)]);
    eprintln!("XX 14");
    host.key("ctrl+z");
    eprintln!("XX 15");
    host.run(&["settle"]);
    eprintln!("XX 16");
    host.synced();
    eprintln!("XX 17");
    let undone = host.tree();
    host.click("#file-tree.orphans.chevron");
    eprintln!("XX 18");
    host.run(&["settle"]);
    eprintln!("XX 19");
    panic!("MOVED\n{was}\nUNDONE\n{undone}\nDELETED\n{}", host.tree());
}

#[test]
fn zz_undo_source() {
    moved(false);
}
