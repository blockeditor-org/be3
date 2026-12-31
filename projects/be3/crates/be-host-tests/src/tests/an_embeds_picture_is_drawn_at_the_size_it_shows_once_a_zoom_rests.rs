use super::*;

/// The image embedded: checks of `CHECK` pixels, which blurred would run together.
const SIZE: (usize, usize) = (640, 400);
const CHECK: usize = 4;

/// How many image editors the host's root has open (`drive running`).
fn editors(host: &mut HostTest) -> usize {
    let running = host.run(&["running"]);
    running
        .lines()
        .filter(|line| line.contains("image"))
        .count()
}

/// Zooms the canvas about its middle by `steps` of ctrl and the wheel, and lets it rest.
fn zoom(host: &mut HostTest, steps: &str) {
    let stage = host.place("#infinite-canvas.canvas");
    let middle = format!(
        "{:.0},{:.0}",
        stage.0 + stage.2 * 0.5,
        stage.1 + stage.3 * 0.5
    );
    host.run(&["keydown", "ctrl"]);
    host.run(&["wheel", &middle, steps]);
    host.run(&["keyup", "ctrl"]);
    host.pause(200);
    host.run(&["settle"]);
}

/// A picture on a canvas opened again is drawn by its editor at the size it shows at, not
/// stretched from the small picture kept of it: that one it shows zoomed out, with no editor
/// open for it, and zoomed in again it is sharp again.
#[test]
fn an_embeds_picture_is_drawn_at_the_size_it_shows_once_a_zoom_rests() {
    let folder = std::env::temp_dir().join(format!("be3-checks-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the test makes a folder for the image it drops");
    let file = folder.join("Checks.bmp");
    std::fs::write(&file, checks()).expect("the test writes the image it drops");
    let path = file.to_string_lossy().into_owned();
    let mut host = HostTest::start(Options {
        // A preview is a texture.
        gpu: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.canvas");
    host.run(&["settle"]);
    host.run(&["grab", &path]);
    host.run(&["drop", "#infinite-canvas.canvas"]);
    host.wait("GenericContainer #infinite-canvas.entity.");
    host.run(&["settle"]);
    // Small, it is kept as its block's thumbnail.
    zoom(&mut host, "8");
    host.synced();
    assert_eq!(editors(&mut host), 0, "its thumbnail shows, small as it is");

    host.restart();
    host.wait("#infinite-canvas.canvas");
    host.run(&["settle"]);
    assert_eq!(editors(&mut host), 1, "it is larger than its thumbnail");
    host.snapshot("an_embeds_picture_in_a_canvas_opened_again");

    zoom(&mut host, "8");
    assert_eq!(editors(&mut host), 0, "its thumbnail shows again");
    host.snapshot("an_embeds_picture_zoomed_out");

    zoom(&mut host, "-8");
    assert_eq!(
        editors(&mut host),
        1,
        "it is larger than its thumbnail again"
    );
    host.snapshot("an_embeds_picture_zoomed_in_again");
    host.close();
    let _ = std::fs::remove_dir_all(&folder);
}

/// The image, as a BMP file.
fn checks() -> Vec<u8> {
    let (width, height) = SIZE;
    let pixels = width * height * 3;
    let mut file = b"BM".to_vec();
    file.extend((54 + pixels as u32).to_le_bytes());
    file.extend([0; 4]);
    file.extend(54_u32.to_le_bytes());
    file.extend(40_u32.to_le_bytes());
    file.extend((width as u32).to_le_bytes());
    file.extend((height as u32).to_le_bytes());
    file.extend(1_u16.to_le_bytes());
    file.extend(24_u16.to_le_bytes());
    file.extend([0; 4]);
    file.extend((pixels as u32).to_le_bytes());
    file.extend([0; 16]);
    for y in 0..height {
        for x in 0..width {
            file.extend(match (x / CHECK + y / CHECK) % 2 {
                0 => [160, 30, 30],
                _ => [255, 255, 255],
            });
        }
    }
    file
}
