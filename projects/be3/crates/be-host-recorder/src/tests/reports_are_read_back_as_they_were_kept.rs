use std::{io::Read as _, sync::mpsc, time::Duration};

use be_host_root::keeper::{Fault, Moment, Shot, Told, ZIP};

use super::Directory;
use crate::Reports;

pub(super) fn moment(at: u64, fault: Option<Fault>) -> Moment {
    Moment {
        at: Duration::from_millis(at),
        fault,
        performance: "be-host performance report".to_owned(),
        device: be_wasm_root_api::Device {
            class: be_wasm_root_api::DeviceClass::Desktop,
            name: "a test".to_owned(),
            desktop: false,
            origin: None,
        },
        memory: Some((vec![7; 70_000], Duration::from_millis(3))),
    }
}

#[test]
fn reports_are_read_back_as_they_were_kept() {
    let data = Directory::new("reports_are_read_back_as_they_were_kept");
    let reports = Reports::open(&data.0);
    assert!(!reports.recording().now && !reports.recording().next);
    assert!(
        !data.0.join("reports").exists(),
        "nothing is made before it is asked"
    );
    reports.record(true);
    let first = reports.mark(moment(5_000, None));
    let again = reports.mark(moment(5_000, None));
    assert_ne!(first, again, "two of one moment are two");
    reports.shot(
        first,
        Shot {
            width: 960,
            height: 480,
            pixels: [10, 20, 30, 255].repeat(960 * 480),
        },
    );
    reports.write(first, "it fr".to_owned());
    reports.write(first, "it froze".to_owned());
    let fault = Fault {
        guest: "be_app_text.wasm".to_owned(),
        why: "it panicked".to_owned(),
    };
    let faulted = reports.mark(moment(9_000, Some(fault)));
    reports.finish();
    drop(reports);

    let reports = Reports::open(&data.0);
    assert!(
        reports.recording().now,
        "it was to record from the next start"
    );
    let (changed, changes) = mpsc::channel();
    reports.watch(std::sync::Arc::new(move |told| {
        let _ = changed.send(told);
    }));
    reports.read();
    while changes.recv().expect("the reports are read") != Told::Done {}
    let listed = reports.reports();
    assert_eq!(listed.len(), 3);
    assert_eq!(listed[0].id, faulted, "the newest is first");
    let why = "be_app_text.wasm stopped: it panicked";
    assert_eq!(listed[0].fault.as_deref(), Some(why));
    let read = listed.iter().find(|report| report.id == first);
    let read = read.expect("the first is there");
    assert_eq!((read.text.as_str(), read.pictured), ("it froze", true));

    let (answers, answered) = mpsc::channel();
    let pictures = answers.clone();
    reports.picture(
        first,
        Box::new(move |picture| {
            let picture = picture.expect("it has a picture");
            let _ = pictures.send(vec![picture.width, picture.height]);
        }),
    );
    assert_eq!(
        answered.recv(),
        Ok(vec![480, 240]),
        "small enough for the list"
    );
    let (zips, zipped) = mpsc::channel();
    reports.zip(
        vec![first, faulted],
        Box::new(move |zip| {
            let _ = zips.send(zip);
        }),
    );
    let zip = zipped.recv().expect("it answers").expect("it zips");
    assert!(zip.without.is_empty() && zip.small.is_empty());
    let (keeps, kept) = mpsc::channel();
    let keep = |bytes: Vec<u8>| {
        let keeps = keeps.clone();
        reports.keep(bytes, Box::new(move |kept| drop(keeps.send(kept))));
        kept.recv().expect("it answers").expect("it is kept")
    };
    let beside = keep(zip.bytes.clone());
    assert_eq!(beside, data.0.join("reports").join(ZIP));
    assert_eq!(std::fs::read(&beside).ok().as_ref(), Some(&zip.bytes));
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(zip.bytes)).expect("it is a zip");
    let mut names: Vec<_> = zip.file_names().map(str::to_owned).collect();
    names.sort();
    assert_eq!(
        names,
        [
            format!("{first}/performance.txt"),
            format!("{first}/picture.png"),
            format!("{first}/report.json"),
            format!("{first}/text.txt"),
            format!("{faulted}/performance.txt"),
            format!("{faulted}/report.json"),
        ]
    );
    let mut about = String::new();
    zip.by_name(&format!("{first}/report.json"))
        .expect("it says what it is of")
        .read_to_string(&mut about)
        .expect("it is text");
    assert!(about.contains("\"bytes\": 70000"), "{about}");
    reports.delete(vec![first, again, faulted]);
    reports.finish();
    assert!(reports.reports().is_empty());
    std::fs::create_dir(data.0.join("reports/12")).expect("one cut off as it was written");
    drop(reports);

    let reports = Reports::open(&data.0);
    reports.read();
    reports.finish();
    let left = std::fs::read_dir(data.0.join("reports")).expect("the directory");
    assert_eq!(left.count(), 1, "only the switch is left");
}
