use super::*;
use a_text_scrolled_just_before_the_window_closes_reopens_where_it_was::top_line;

/// The block stack stops as the account is left, and takes what the editors held back first.
#[test]
fn a_text_scrolled_just_before_another_account_is_chosen_reopens_where_it_was() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    let text = (1..=200).map(|line| format!("Line {line}\n"));
    host.run(&["clipboard", &text.collect::<String>()]);
    host.key("ctrl+v");
    host.pause(6000);
    host.run(&["scroll", "#text.surface", "-500"]);
    let first = top_line(&mut host);
    host.click("#file-tree.host-menu");
    host.run(&["scroll", "#text.surface", "-1000"]);
    let left = top_line(&mut host);
    assert!(
        left < first && first < 200,
        "it scrolled twice: {first}, {left}"
    );

    host.click("#host.menu.accounts");
    host.click("#account.open.Dev");
    host.click("TreeItem \"Line 1\"");
    host.wait("#text.surface");
    host.gone("#editor.loading");
    host.run(&["settle"]);
    assert_eq!(top_line(&mut host), left);
    host.close();
}
