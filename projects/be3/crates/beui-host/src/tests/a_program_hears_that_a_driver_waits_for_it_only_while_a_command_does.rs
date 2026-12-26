use super::*;

/// Keeps whether each frame was drawn with a driver waiting for it (`Drive::waits`), and takes a
/// few frames to be done with a key.
#[derive(Default)]
struct Asked {
    waited: Vec<bool>,
    working: u32,
}

impl Program for Asked {
    fn update(&mut self, context: &Context, _rect: Rect) {
        self.waited.push(context.drive().waits());
        self.working = self.working.saturating_sub(1);
        if self.working > 0 {
            context.request_repaint();
        }
    }

    fn busy(&self) -> Vec<String> {
        match self.working {
            0 => Vec::new(),
            _ => vec!["it works".to_owned()],
        }
    }
}

/// A program finds out what only a driver reads (how all it runs stands) while one waits for it:
/// on every frame of a hurried stretch, and with `hurry off` only while a command that did not say
/// `--no-settle` does, from the frame that takes it.
#[test]
fn a_program_hears_that_a_driver_waits_for_it_only_while_a_command_does() {
    let _root = crate::reactive::RootScope::new();
    let mut driven = headless(Asked::default());
    let mut frames = |driven: &mut _, words: &[&str], working| {
        let driven: &mut Driven<Asked> = driven;
        let program = driven.program_mut();
        program.waited.clear();
        program.working = working;
        driven.ask(words).expect("it answers");
        std::mem::take(&mut driven.program_mut().waited)
    };
    let hurried = frames(&mut driven, &["key", "a"], 3);
    assert!(hurried.iter().all(|waited| *waited), "{hurried:?}");
    frames(&mut driven, &["hurry", "off"], 0);
    let typed = frames(&mut driven, &["--no-settle", "key", "a"], 3);
    assert!(
        !typed.is_empty() && !typed.contains(&true),
        "no one waits for what a person would type: {typed:?}"
    );
    let settled = frames(&mut driven, &["key", "a"], 3);
    assert!(
        settled.len() >= 3 && !settled.contains(&false),
        "the key waits until it is done: {settled:?}"
    );
}
