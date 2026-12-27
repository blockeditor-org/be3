use super::*;

const REFRESH: u64 = 8_000;
/// A host frame waits this long for its apps, of the microseconds in `REFRESH`.
const WAIT: u64 = 4_500;
/// What the root does of its own once it waits no more.
const ROOT: u64 = 700;

fn us(microseconds: u64) -> Duration {
    Duration::from_micros(microseconds)
}

/// Host frames of an app that moves, as a native host runs them: the root hears a picture only
/// while a frame runs, so one done after that is heard as the next begins, however long ago it was
/// done.
struct Moving {
    pacing: Pacing,
    frame: u64,
    /// The frame whose picture shows.
    shown: u64,
    /// The frame the picture under way is for, and when it is done.
    under_way: Option<(u64, u64)>,
    /// How many refreshes late each frame showed the app, and which stood still by the pacing.
    late: Vec<u64>,
    stood: Vec<bool>,
}

impl Moving {
    fn new() -> Self {
        Self {
            pacing: Pacing::default(),
            frame: 0,
            shown: 0,
            under_way: None,
            late: Vec::new(),
            stood: Vec::new(),
        }
    }

    /// The root hears the picture under way if it is done by `at`: when it was done.
    fn hears(&mut self, at: u64) -> Option<u64> {
        let (frame, done) = self.under_way.take_if(|(_, done)| *done <= at)?;
        let now = us(self.frame * REFRESH);
        (self.pacing).presented(now, true, Some(Duration::ZERO), false);
        self.shown = frame;
        Some(done)
    }

    /// A host frame, whose picture takes the app `takes`. Another app holds it up to its deadline if
    /// `held`.
    fn draw(&mut self, takes: u64, held: bool) {
        self.frame += 1;
        let begins = self.frame * REFRESH;
        let deadline = begins + WAIT;
        self.hears(begins);
        let earlier = self.pacing.shows_earlier(us(begins), false);
        let mut at = begins;
        if self.under_way.is_some() {
            at = self.hears(deadline).unwrap_or(deadline);
        }
        if self.under_way.is_none() {
            self.pacing.need();
            let asked = self.pacing.ask(Asking {
                drawing: true,
                now: us(begins),
                pass: self.frame,
                held: false,
                holds_input: false,
            });
            assert_eq!(asked, Ask::Draw);
            self.under_way = Some((self.frame, at + takes));
            match earlier {
                true => self.pacing.let_go(us(begins)),
                false => at = self.hears(deadline).unwrap_or(deadline),
            }
        }
        if !earlier && self.under_way.is_some() {
            self.pacing.went_without(us(begins));
        }
        if held {
            at = deadline;
        }
        self.hears(at + ROOT);
        self.stood.push(self.pacing.frame_ended(us(begins)));
        self.late.push(self.frame - self.shown);
    }

    /// A host frame that asks the app for nothing.
    fn rest(&mut self) {
        self.frame += 1;
        let begins = self.frame * REFRESH;
        self.hears(begins);
        self.pacing.shows_earlier(us(begins), false);
        self.pacing.frame_ended(us(begins));
    }
}

/// From just under to well over what a frame waits.
fn slow(at: u64) -> u64 {
    4_000 + at * 1_237 % 3_000
}

/// Pictures that don't fit come one a refresh, each one refresh late, and no refresh is said to
/// stand still. It lasts for as long as the app moves, even once its pictures would fit.
#[test]
fn a_moving_app_that_does_not_fit_shows_one_picture_a_refresh() {
    let mut app = Moving::new();
    for at in 0..500 {
        app.draw(slow(at), false);
    }
    let uneven = app.late[..20].windows(2).filter(|pair| pair[0] != pair[1]);
    assert!(uneven.count() <= 10, "{:?}", &app.late[..20]);
    assert_eq!(app.late[20..], [1; 480]);
    assert!(app.stood[..20].contains(&true));
    assert!(!app.stood[20..].contains(&true));

    app.late.clear();
    for _ in 0..200 {
        app.draw(1_500, false);
    }
    assert_eq!(app.late, [1; 200]);
    app.rest();
    app.rest();
    app.late.clear();
    for _ in 0..200 {
        app.draw(1_500, false);
    }
    assert_eq!(app.late, [0; 200], "it rested");
}

/// One that takes long now and then keeps showing each picture in its own frame.
#[test]
fn an_app_that_is_late_now_and_then_shows_each_picture_in_its_own_frame() {
    let mut app = Moving::new();
    for at in 0..1000 {
        app.draw(if at % 50 == 49 { 6_000 } else { 1_500 }, false);
    }
    assert!(!app.pacing.behind());
    assert_eq!(app.late.iter().filter(|late| **late > 0).count(), 20);
    assert_eq!(app.stood.iter().filter(|stood| **stood).count(), 20);
}

/// Another app holds the frames up, so a late app's pictures come in their own: they show in it, and
/// each frame after waits for its own too, rather than show nothing new.
#[test]
fn a_late_app_whose_pictures_come_in_their_own_frames_shows_them_there() {
    let mut app = Moving::new();
    for at in 0..50 {
        app.draw(slow(at), false);
    }
    app.late.clear();
    app.stood.clear();
    for _ in 0..200 {
        app.draw(3_000, true);
    }
    assert_eq!(app.late, [0; 200]);
    assert!(!app.stood.contains(&true));
}
