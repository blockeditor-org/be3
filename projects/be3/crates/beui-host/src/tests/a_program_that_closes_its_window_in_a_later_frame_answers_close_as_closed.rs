use super::*;

/// Asked to close, it closes its window by itself in a frame soon after, as be-host does once its
/// root says it may.
#[derive(Default)]
struct ClosesItself {
    frames_left: Option<usize>,
}

impl Program for ClosesItself {
    fn update(&mut self, context: &Context, _rect: Rect) {
        match &mut self.frames_left {
            None => {}
            Some(0) => context.windows().close(),
            Some(left) => {
                *left -= 1;
                context.request_repaint();
            }
        }
    }

    fn busy(&self) -> Vec<String> {
        let waits = self.frames_left.is_some_and(|left| left > 0);
        waits
            .then(|| "it closes soon".to_owned())
            .into_iter()
            .collect()
    }

    fn close_requested(&mut self) -> bool {
        self.frames_left = Some(2);
        false
    }
}

#[test]
fn a_program_that_closes_its_window_in_a_later_frame_answers_close_as_closed() {
    let mut driven = headless(ClosesItself::default());
    let answered = driven.ask(&["close"]).expect("it answers");
    assert_eq!(answered, "The window closed.\n");
    assert!(driven.closed());
}
