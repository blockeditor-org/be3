use super::*;
use crate::native::Document;
use crate::primitives::*;

/// Shows a press three frames after its own.
struct Late {
    document: Document,
    shown: Signal<bool>,
    left: Option<usize>,
}

impl Program for Late {
    fn update(&mut self, context: &Context, rect: Rect) {
        let released = |event: &crate::Event| {
            matches!(event, crate::Event::PointerButton { pressed: false, .. })
        };
        if context.input(|input| input.events.iter().any(released)) {
            self.left = Some(3);
        } else if let Some(left) = self.left.take() {
            match left - 1 {
                0 => {
                    let shown = self.shown;
                    crate::native::enter(&mut self.document, || shown.set(true));
                }
                left => self.left = Some(left),
            }
        }
        if self.left.is_some() {
            context.request_repaint();
        }
        self.document.show(context, rect);
    }
}

#[test]
fn a_driver_reports_how_long_input_took_to_show() {
    let mut signal = None;
    let document = build_node(|| {
        let shown = create_signal(false);
        signal = Some(shown);
        let text = create_memo(move || match shown.get() {
            true => "Shown".to_owned(),
            false => "Waiting".to_owned(),
        });
        view! {
            <Text>{text}</Text>
        }
    });
    let mut driven = stepped(Late {
        document,
        shown: signal.expect("the document was built"),
        left: None,
    });
    driven.ask(&["frames"]).expect("the frames are read");
    let still = driven.ask(&["frames"]).expect("the frames are read");
    assert!(!still.contains("input: "), "no input came:\n{still}");

    driven.ask(&["click", "Waiting"]).expect("it is pressed");

    let frames = driven.ask(&["frames"]).expect("the frames are read");
    let answered = frames
        .lines()
        .find_map(|line| line.strip_prefix("input: what shows changed at most "))
        .and_then(|rest| rest.split_once(" frames and "))
        .and_then(|(count, _)| count.parse::<usize>().ok());
    // The click's own frames come before its release, which `Late` waits on.
    assert!(answered.is_some_and(|frames| frames >= 3), "{frames}");
}
