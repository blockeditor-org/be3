use super::*;

/// A guest that spawns a guest of its own as it starts, on its own thread, and hands it every
/// frame it is handed, answering with what that guest answered, a step later.
struct Spawner {
    child: Option<Worker<Threaded<Infallible>>>,
}

impl Runnable for Spawner {
    type Presented = Infallible;

    fn start(&mut self) -> Result<Produced<Infallible>, String> {
        self.child = Some(teller("child"));
        Ok(Produced::sent(Vec::new(), StepTime::default()))
    }

    fn step(&mut self, frames: Vec<Vec<u8>>) -> Result<Produced<Infallible>, String> {
        let child = self.child.as_mut().expect("it started");
        if let Some(failure) = child.poll() {
            return Err(failure);
        }
        let answered = child.take_received();
        if let Some(failure) = child.queue(frames) {
            return Err(failure);
        }
        Ok(Produced::sent(answered, StepTime::default()))
    }

    fn take_wake(&mut self) -> bool {
        false
    }

    fn on_wake(&self, _wake: Wake) {}

    fn stop(&mut self) {}
}

/// A paced guest's thread runs under its pacer, so the guest it spawns there joins the same
/// rounds rather than running free: both step in rounds, and what the child answered reaches
/// the test through its parent.
#[test]
fn a_guest_a_paced_guest_spawns_steps_in_the_same_rounds() {
    let rounds = Rounds::new(Run::Parallel);
    let mut parent = paced(Arc::new(rounds.clone()), || {
        let waiting = Arc::new(AtomicBool::new(false));
        let channel = spawn(
            Spawn {
                name: "parent".to_owned(),
                wake: Arc::new(|| {}),
                waiting: Arc::clone(&waiting),
                interrupt: Box::new(|| {}),
            },
            || Ok(Spawner { child: None }),
        )
        .expect("the parent's thread starts");
        Worker::new(channel, waiting)
    });
    let mut heard = Vec::new();
    for round in 0..8 {
        rounds.round().expect("the round runs");
        assert_eq!(parent.poll(), None);
        heard.extend(parent.take_received());
        assert_eq!(parent.queue(vec![format!("{round}").into_bytes()]), None);
    }
    let stepped: Vec<String> = rounds.trace().into_iter().map(|step| step.guest).collect();
    assert!(
        stepped.iter().any(|guest| guest == "child"),
        "the child stepped in rounds: {stepped:?}"
    );
    assert!(
        heard.iter().any(|frame| frame.starts_with(b"child:")),
        "what the child answered reached the test: {heard:?}"
    );
}
