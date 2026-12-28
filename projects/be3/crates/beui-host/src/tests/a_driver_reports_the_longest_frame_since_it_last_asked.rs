use super::*;
use crate::native::Document;
use crate::native::FrameTimes;
use crate::primitives::*;
use std::time::Duration;

struct Hosting(Document);

impl Program for Hosting {
    fn update(&mut self, context: &Context, rect: Rect) {
        self.0.show(context, rect);
    }

    fn other_frames(&mut self) -> Vec<(String, FrameTimes)> {
        vec![(
            "app".to_owned(),
            FrameTimes {
                count: 1,
                longest: Duration::from_millis(40),
                painted: 5,
            },
        )]
    }
}

fn counted(line: &str) -> Option<(String, u64, f64)> {
    let (name, rest) = line.split_once(": ")?;
    let (count, rest) = rest.split_once(" frames, the longest ")?;
    let (longest, rest) = rest.split_once(" ms, half within ")?;
    let (half, rest) = rest.split_once(" ms, nine in ten within ")?;
    let (most, painted) = rest.split_once(" ms")?;
    assert_eq!(painted.is_empty(), name == "window", "{line}");
    let app = name == "app";
    assert!(!app || (half, most) == ("40.00", "40.00"), "{line}");
    Some((name.to_owned(), count.parse().ok()?, longest.parse().ok()?))
}

#[test]
fn a_driver_reports_the_longest_frame_since_it_last_asked() {
    let document = build_node(|| {
        view! {
            <Text>"Frames"</Text>
        }
    });
    let mut driven = stepped(Hosting(document));
    driven.ask(&["frames"]).expect("the frames are read");
    driven.ask(&["clock", "stop"]).expect("the clock stops");
    driven.ask(&["pause", "100"]).expect("time passes");

    let frames = driven.ask(&["frames"]).expect("the frames are read");
    let lines: Vec<(String, u64, f64)> = frames.lines().filter_map(counted).collect();
    let [(window, ran, longest), (app, stepped, slowest)] = &lines[..] else {
        panic!("frames answers a line for the window and one for the app:\n{frames}");
    };
    assert_eq!(
        (window.as_str(), app.as_str()),
        ("window", "app"),
        "{frames}"
    );
    assert!(
        *ran >= 6,
        "a pause of 100 ms with the clock stopped takes a frame for each 16.7 ms of it:\n{frames}"
    );
    assert!(*longest > 0.0, "{frames}");
    assert_eq!(
        (*stepped, *slowest),
        (*ran, 40.0),
        "what the program ran elsewhere is counted with the window's frames, and its longest kept:\n{frames}"
    );
}
