use std::io::Read as _;

use super::*;

/// While it records, a tap on the strip or Ctrl+Shift+F12 marks a moment, whose text is written
/// later and saved with it. The root's window is the rest, and hears nothing of any of it.
#[test]
fn a_moment_is_marked_by_a_tap_and_by_a_key_and_its_text_reads_from_the_saved_zip() {
    let mut host = HostTest::start(Options {
        reports: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("Notes");
    host.snapshot(
        "a_moment_is_marked_by_a_tap_and_by_a_key_and_its_text_reads_from_the_saved_zip_strip",
    );
    host.click("#reports.open");
    host.wait("No reports yet");
    host.snapshot("a_moment_is_marked_by_a_tap_and_by_a_key_and_its_text_reads_from_the_saved_zip_none_listed");
    host.click("#reports.back");
    host.wait("#reports.mark");

    host.run(&["tap", "#reports.mark"]);
    host.wait("Marked ");
    host.key("ctrl+shift+f12");
    host.wait("Reports (2)");
    host.snapshot(
        "a_moment_is_marked_by_a_tap_and_by_a_key_and_its_text_reads_from_the_saved_zip_marked",
    );
    // The text keeps the keyboard: neither took it.
    host.type_text(" on");
    host.wait("Notes on");

    host.click("#reports.open");
    let tree = host.tree();
    let first = tree.find("#reports.").map_or("", |at| &tree[at..]);
    assert!(first.contains(".text"), "each report has a text:\n{tree}");
    let ids: Vec<&str> = tree
        .split("#reports.")
        .filter_map(|part| {
            part.split_once(".text")?
                .0
                .parse::<u64>()
                .ok()
                .map(|_| part)
        })
        .filter_map(|part| Some(part.split_once('.')?.0))
        .collect();
    assert_eq!(ids.len(), 2, "both are listed:\n{tree}");
    host.click(&format!("#reports.{}.text", ids[1]));
    host.type_text("it froze as I typed");
    host.wait("it froze as I typed");
    host.snapshot(
        "a_moment_is_marked_by_a_tap_and_by_a_key_and_its_text_reads_from_the_saved_zip_listed",
    );

    host.click("#reports.save");
    let zip = std::env::temp_dir().join(format!("reports-{}.zip", std::process::id()));
    host.run(&["save", &zip.to_string_lossy()]);
    host.wait("#reports.saved.delete");
    let mut saved = zip::ZipArchive::new(std::fs::File::open(&zip).expect("the zip is saved"))
        .expect("it is a zip");
    let mut text = String::new();
    saved
        .by_name(&format!("{}/text.txt", ids[1]))
        .expect("the report has its text")
        .read_to_string(&mut text)
        .expect("it is text");
    assert_eq!(text, "it froze as I typed");
    for id in &ids {
        for file in ["report.json", "performance.txt"] {
            assert!(
                saved.by_name(&format!("{id}/{file}")).is_ok(),
                "{id}/{file}"
            );
        }
    }
    let recordings = saved.by_name("recordings.zst").expect("they are in it");
    assert!(recordings.size() > 100_000, "each guest's is");
    drop(recordings);
    std::fs::remove_file(&zip).expect("the zip goes");
    host.click("#reports.saved.delete");
    host.wait(&format!("#reports.{}.undo", ids[0]));
    host.click(&format!("#reports.{}.undo", ids[1]));
    host.wait(&format!("#reports.{}.delete", ids[1]));
    host.snapshot(
        "a_moment_is_marked_by_a_tap_and_by_a_key_and_its_text_reads_from_the_saved_zip_deleted",
    );
    host.click("#reports.back");
    host.wait("Reports (1)");
    host.gone("Marked ");
    host.wait("Notes on");

    let holds = |held: &[u8], text: &str| held.windows(text.len()).any(|at| at == text.as_bytes());
    for (guest, recording) in host.recordings() {
        assert!(
            !holds(&recording, "it froze"),
            "{guest} heard what was written of the report"
        );
    }
    host.close();
}
