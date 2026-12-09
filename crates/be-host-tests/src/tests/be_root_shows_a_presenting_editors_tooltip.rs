use super::*;

#[test]
fn be_root_shows_a_presenting_editors_tooltip() {
    // A deck presenting fills the window, and the views it anchors outside its screen show over
    // it, as under be-host's own UI: the tooltip of its playback bar's Stop button.
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Presentation");
    host.click("#presentation.add");
    host.wait("#picker.slides");
    host.click("MenuItem \"Title page\"");
    host.gone("#picker.slides");
    host.wait("Slide 1 of 1");
    host.click("#presentation.present");
    host.wait("#presentation.playback");
    let bar = host.place("#presentation.playback");
    let at = format!("{:.0},{:.0}", bar.0 + bar.2 / 2.0, bar.1 + bar.3 / 2.0);
    host.run(&["move", &at]);
    host.wait("#presentation.stop");
    let stop = host.place("#presentation.stop");
    let at = format!("{:.0},{:.0}", stop.0 + stop.2 / 2.0, stop.1 + stop.3 / 2.0);
    host.run(&["move", &at]);
    // The tooltip opens once the pointer has rested on the button a while.
    host.pause(1500);
    host.wait("#tooltip");
    host.run(&["settle"]);
    host.crop("0,820,400,80");
    host.snapshot("be_root_shows_a_presenting_editors_tooltip");
    host.close();
}
