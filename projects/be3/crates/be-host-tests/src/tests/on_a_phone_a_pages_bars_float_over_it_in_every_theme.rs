use super::*;

const THEMES: [(&str, &str); 3] = [
    ("Light", "light"),
    ("OLED dark", "oled"),
    ("E-paper", "e_paper"),
];
/// What each page is called in the files, the pane it shows in, and its painting's name.
const PAGES: [(&str, &str, &str); 2] = [("Line 1", "Text", "text"), ("Canvas", "Canvas", "canvas")];

#[test]
fn on_a_phone_a_pages_bars_float_over_it_in_every_theme() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    let lines: Vec<String> = (1..=30).map(|line| format!("Line {line}")).collect();
    host.type_text(&lines.join("\n"));
    host.become_a_phone(WIDE);
    for (theme, named) in THEMES {
        open_settings(&mut host);
        host.pause(600);
        host.click("#settings.display");
        host.wait("#display.theme");
        host.pause(600);
        host.click("#display.theme");
        host.pause(600);
        host.click(&format!("ListBoxOption \"{theme}\""));
        host.pause(600);
        for (page, pane, name) in PAGES {
            host.click(&format!("TreeItem \"{page}\""));
            host.wait(&format!("Pane \"{pane}\""));
            host.run(&["resize", "390x500"]);
            host.pause(900);
            host.run(&["settle"]);
            host.snapshot(&format!(
                "on_a_phone_a_pages_bars_float_over_it_in_every_theme_{name}_{named}"
            ));
            host.run(&["resize", WIDE]);
            host.pause(600);
        }
    }
    host.close();
}

const WIDE: &str = "1200x800";
