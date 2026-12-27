use super::*;

const DRAWINGS: [&str; 6] = ["Ash", "Beech", "Cedar", "Elm", "Fir", "Hazel"];

/// How many canvas editors the host's root has open (`drive running`).
fn canvases(host: &mut HostTest) -> usize {
    let running = host.run(&["running"]);
    let canvases = running
        .lines()
        .filter(|line| line.contains("infinite-canvas"));
    canvases.count()
}

/// Large icons of blocks whose content is not on this device show their icons while it is
/// offline, with next to no editors running, and are drawn once it is online again.
#[test]
fn a_folder_of_blocks_an_offline_device_never_read_runs_few_editors_and_shows_them_once_online() {
    let server = server();
    // A thumbnail is a texture.
    let mut laptop = HostTest::drawn_device(&server.account("Dev"));
    let mut phone = laptop.another_device();
    for name in DRAWINGS {
        start_adding_to_my_files(&mut laptop, "Canvas");
        laptop.type_text(name);
        laptop.key("Enter");
        laptop.wait(&format!("TreeItem \"{name}\""));
        laptop.wait("#infinite-canvas.canvas");
        let (x, y, width, height) = laptop.place("#infinite-canvas.canvas");
        let at = |part: f32| format!("{:.0},{:.0}", x + width * part, y + height * part);
        laptop.click("#infinite-canvas.dock.tool.Rectangle");
        laptop.run(&["drag", &at(0.2), &at(0.5)]);
        laptop.click("Button \"Close tab\"");
        laptop.gone("#infinite-canvas.canvas");
    }
    laptop.synced();
    phone.wait("TreeItem \"Hazel\"");
    phone.synced();

    phone.offline();
    phone.click("TreeItem \"My files\"");
    phone.wait("#file-tree.view");
    phone.click("#file-tree.view");
    phone.click("#file-tree.display.large-icons");
    phone.wait("ListBoxOption \"Hazel\"");
    for _ in 0..4 {
        phone.pause(11_000);
        let running = canvases(&mut phone);
        assert!(running <= 4, "{running} editors run for blocks not here");
    }

    phone.online();
    phone.synced();
    // Their content comes from the server, a few at a time.
    for _ in 0..100 {
        if canvases(&mut phone) == 0 {
            break;
        }
        phone.pause(100);
    }
    assert_eq!(
        canvases(&mut phone),
        0,
        "each closed once its picture was kept"
    );
    phone.run(&["leave"]);
    phone.snapshot("a_folder_of_blocks_never_read_offline_shows_them_once_online");
    phone.close();
    laptop.close();
}
