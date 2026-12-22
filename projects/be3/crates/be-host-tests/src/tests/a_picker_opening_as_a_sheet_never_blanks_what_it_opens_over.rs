use super::*;

/// Frames the opening may take, with presents late, before the picker shows.
const FRAMES: usize = 24;

/// A sheet's picker covers the whole window, and is placed frames before its app first draws it:
/// what it opens over shows meanwhile, and its first frame names where it adds.
#[test]
fn a_picker_opening_as_a_sheet_never_blanks_what_it_opens_over() {
    let mut host = HostTest::start(Options {
        gpu: true,
        ..Options::default()
    });
    host.run(&["resize", "390x800"]);
    host.click(NEW);
    host.wait_still("#sheet.handle");
    host.run(&["present", "late"]);
    host.run(&["step", "on"]);
    host.run(&["--no-settle", "click", NEW_IN_MY_FILES]);
    let mut opened = false;
    for frame in 0..FRAMES {
        let (width, height, pixels) = host.shot();
        let above = &pixels[..(width * height / 4) as usize * 4];
        assert!(
            above.chunks_exact(4).any(|pixel| pixel != &above[..4]),
            "frame {frame} shows nothing above the picker"
        );
        let tree = host.tree();
        assert!(
            !tree.contains("Untitled"),
            "the picker names where it adds as it opens:\n{tree}"
        );
        if tree.contains("#picker.location") {
            opened = true;
            break;
        }
    }
    assert!(opened, "the opening took more than {FRAMES} frames");
    host.run(&["step", "off"]);
    host.run(&["present", "now"]);
    host.close();
}
