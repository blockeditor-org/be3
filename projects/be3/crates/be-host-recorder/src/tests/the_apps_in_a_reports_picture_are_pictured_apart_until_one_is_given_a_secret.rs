use std::cell::Cell;

use be_host_root::keeper::{AppShot, Place, Shot};

use super::*;

const SIDE: u32 = 200;

fn shot(pixels: Vec<u8>) -> Shot {
    Shot {
        width: SIDE,
        height: SIDE,
        pixels,
    }
}

/// What no compression makes smaller.
fn textured() -> Vec<u8> {
    let pixels = (SIDE * SIDE * 4) as usize;
    noise(2, pixels + 8)[1..=pixels].to_vec()
}

/// Of the app in instance 7, of one that no recording is of, and of one whose texture was not read.
/// Answers whether the gpu was asked for them.
fn shown(run: &Run, report: u64) -> bool {
    let place = Place {
        matrix: [1.0, 0.0, 0.0, 1.0, 0.0, 40.0],
        clip: [0.0, 0.0, 200.0, 160.0],
    };
    let app = |instance, surface, read: bool| AppShot {
        instance,
        surface,
        places: vec![place.clone()],
        read: Box::new(move || read.then(|| shot(textured()))),
    };
    let asked = Cell::new(false);
    let apps = || {
        asked.set(true);
        vec![app(7, 3, true), app(8, 0, true), app(7, 4, false)]
    };
    let window = shot([10, 20, 30, 255].repeat((SIDE * SIDE) as usize));
    run.reports.shot(report, window, &apps);
    asked.get()
}

/// The names of the pictures in `zip`, and what its one report says of those of apps.
fn pictures(zip: Vec<u8>) -> (Vec<String>, Vec<InPicture>) {
    let read = zip::ZipArchive::new(std::io::Cursor::new(zip.clone())).expect("it is a zip");
    let names = read.file_names().filter(|name| name.ends_with(".png"));
    let mut names: Vec<_> = names.map(str::to_owned).collect();
    names.sort();
    let mut reports = Archive::open(zip).expect("it is a zip").reports().unwrap();
    (names, reports.remove(0).about.expect("it is read").apps)
}

#[test]
fn the_apps_in_a_reports_picture_are_pictured_apart_until_one_is_given_a_secret() {
    let run = Run::new("the_apps_in_a_reports_picture_are_pictured_apart");
    // The first byte of a frame that holds a secret.
    let held = "(i32.store8 (i32.const 7) (i32.const 0x80)) (call $send)";
    let mut app = recorded_at(vec![7], &guest(held), &run);
    app.start().unwrap();
    let report = run.reports.mark(moment(5_000, None));
    assert!(shown(&run, report));
    let (names, apps) = pictures(zip(&run, vec![report]).bytes);
    let [app_7] = apps.as_slice() else {
        panic!("only one is recorded and read: {names:?}");
    };
    let window = format!("{report}/picture.png");
    assert_eq!(names, [format!("{report}/{}", app_7.file), window.clone()]);
    assert_eq!((app_7.path.as_slice(), app_7.surface), (&[7][..], 3));
    assert_eq!(app_7.places[0].matrix[5], 40.0);
    let directory = run.data.0.join("reports");
    let kept = directory.join(report.to_string()).join(&app_7.file);
    let kept = image::open(kept).expect("it is a picture").to_rgba8();
    assert!(kept.into_raw() == textured(), "it is what was read");

    let full = archive::write(&directory, &[report], &BTreeMap::new(), 100_000);
    let full = full.expect("it zips");
    assert_eq!(full.small, [report], "all of them are too large");
    assert_eq!(pictures(full.bytes).0, [format!("{report}/small.png")]);

    app.step().unwrap();
    let after = run.reports.mark(moment(6_000, None));
    assert!(!shown(&run, after), "nothing is copied to be left out");
    for report in [report, after] {
        let (names, apps) = pictures(zip(&run, vec![report]).bytes);
        assert!(names.is_empty() && apps.is_empty(), "{names:?}");
    }
}
