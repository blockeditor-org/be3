use super::*;

/// Though the host records no more, so nothing shows it any longer.
#[test]
fn a_reports_file_asked_for_as_the_list_closes_is_saved() {
    let mut host = HostTest::start(Options {
        reports: true,
        ..Options::default()
    });
    host.click("#reports.mark");
    host.wait("Reports (1)");
    opens_the_performance_panel(&mut host);
    host.click("#performance.record");
    host.gone("#reports.mark");
    host.click("#performance.reports");
    host.wait("#reports.save");
    host.run(&["--no-settle", "click", "#reports.save"]);
    host.run(&["--no-settle", "click", "#reports.back"]);
    let zip = std::env::temp_dir().join(format!("closed-{}.zip", std::process::id()));
    host.run(&["save", &zip.to_string_lossy()]);
    host.gone("#reports.back");
    let saved = zip::ZipArchive::new(std::fs::File::open(&zip).expect("the zip is saved"));
    assert!(saved.is_ok());
    std::fs::remove_file(&zip).expect("the zip goes");
    host.close();
}
