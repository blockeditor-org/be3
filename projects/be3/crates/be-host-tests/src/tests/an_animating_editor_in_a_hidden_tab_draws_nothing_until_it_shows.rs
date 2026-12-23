use super::*;

#[test]
fn an_animating_editor_in_a_hidden_tab_draws_nothing_until_it_shows() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Checklist");
    open_triangle(&mut host, "Three");
    host.key("a");
    let drawn = |host: &mut HostTest| {
        host.run(&["settle"]);
        host.run(&["frames"]);
        host.run(&["pause", "500"]);
        let frames = host.run(&["frames"]);
        let counted = |line: &str| {
            let (_, rest) = line.split_once(": ")?;
            rest.split(' ').next()?.parse::<u32>().ok()
        };
        let line = frames.lines().find(|line| line.starts_with("be3.triangle"));
        line.and_then(counted).unwrap_or(0)
    };
    assert!(drawn(&mut host) > 10, "shown, it animates");
    host.click("Tab \"Checklist\"");
    assert_eq!(drawn(&mut host), 0, "nothing shows it");
    host.click("Tab \"Three\"");
    assert!(drawn(&mut host) > 10, "shown again, it goes on");
    host.close();
}
