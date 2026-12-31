use super::*;

/// Where the sheet's grip stood after each frame, in milliseconds since what set the sheet moving.
struct Moved(Vec<(u32, f32)>);

impl Moved {
    /// Steps frames of `frame` milliseconds until the sheet rests or is gone.
    fn of(host: &mut HostTest, frame: u32) -> Self {
        let mut at: Vec<(u32, f32)> = Vec::new();
        let mut still = 0;
        for index in 0..100 {
            let tree = host.tree();
            let grip = tree.lines().find(|line| line.contains("#sheet.handle"));
            // Beneath the screen too, where it rises from.
            let Some([_, y, _, _]) = grip.and_then(place_in) else {
                if at.is_empty() {
                    host.pause(frame);
                    continue;
                }
                break;
            };
            still = match at.last() {
                Some((_, last)) if *last == y => still + 1,
                _ => 0,
            };
            if still > 5 {
                break;
            }
            at.push((index * frame, y));
            host.pause(frame);
        }
        Self(at)
    }

    /// When it had gone `share` of its way for good, or all but a point of it.
    fn gone(&self, share: f32) -> u32 {
        let (from, to) = (self.0[0].1, self.0.last().unwrap().1);
        let left = ((1.0 - share) * (to - from).abs()).max(1.0);
        let away = self.0.iter().rposition(|(_, at)| (at - to).abs() > left);
        self.0[away.map_or(0, |away| away + 1)].0
    }

    #[track_caller]
    fn is_quick(&self, what: &str) {
        let (most, all) = (self.gone(0.9), self.gone(1.0));
        assert!(
            most <= 104 && all <= 208,
            "{what}: most of the way after {most} ms and there after {all}: {:?}",
            self.0
        );
    }
}

/// A finger that speeds up all the way over `far` points and lifts after `lasts` milliseconds.
fn swipe(host: &mut HostTest, from: f32, far: f32, lasts: u32, frame: u32) {
    let at = |y: f32| format!("0=200,{y}");
    host.run(&["--no-settle", "touch", "down", &at(from)]);
    for passed in (frame..=lasts).step_by(frame as usize) {
        host.pause(frame);
        let share = passed as f32 / lasts as f32;
        host.run(&[
            "--no-settle",
            "touch",
            "move",
            &at(from + far * share * share),
        ]);
    }
    host.run(&["--no-settle", "touch", "up"]);
}

const FILES_MENU: &str = "#file-tree.6d792d66-696c-6573-2d6f-662d61636374.more";

/// Has `opens` raise a sheet and a quick, short swipe lower it, in frames of `frame`
/// milliseconds: how it rose.
fn rises_and_leaves(host: &mut HostTest, opens: &str, frame: u32) -> Moved {
    host.run(&["step", "on"]);
    host.run(&["--no-settle", "tap", opens]);
    let rose = Moved::of(host, frame);
    rose.is_quick(&format!("{opens} raises a sheet in frames of {frame} ms"));
    let (_, stood, _, _) = host.place("#sheet.handle");
    swipe(host, stood + 8.0, 45.0, 64, frame);
    let left = Moved::of(host, frame);
    left.is_quick(&format!(
        "the sheet of {opens} leaves in frames of {frame} ms"
    ));
    host.run(&["step", "off"]);
    host.gone("#sheet.handle");
    host.pause(500);
    rose
}

/// The root's own menu rises over the phone's gesture bar, and the sheet a row of another menu
/// opens, which another app draws, takes that menu's place; a flick lowers each.
#[test]
fn a_sheet_gets_where_it_goes_within_a_quarter_second_at_any_frame_rate() {
    let mut host = HostTest::start(Options::default());
    host.restart_on_a_phone("Pane \"Files\"");
    host.wait("#file-tree.search");
    host.pause(500);
    let [fast, slow] = [8, 16].map(|frame| {
        let rose = rises_and_leaves(&mut host, "#dock.menu", frame);
        host.run(&["tap", FILES_MENU]);
        host.wait_still("#sheet.handle");
        rises_and_leaves(&mut host, "MenuItem \"Icon and color…\"", frame);
        rose
    });
    for (at, stood) in slow.0 {
        if let Some((_, other)) = fast.0.iter().find(|(other, _)| *other == at) {
            assert!(
                (stood - other).abs() <= 1.0,
                "after {at} ms it is at {other} in frames of 8 ms and at {stood} in frames of 16"
            );
        }
    }
    host.close();
}
