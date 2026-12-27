use super::*;

/// A guest that counts its steps, and wakes itself in the one that brings it a frame.
#[derive(Default)]
struct Counting {
    steps: usize,
    wake: Mutex<Option<Wake>>,
}

impl Runnable for Counting {
    type Presented = Infallible;

    fn start(&mut self) -> Result<Produced<Infallible>, String> {
        Ok(Produced::sent(Vec::new(), Default::default()))
    }

    fn step(&mut self, frames: Vec<Vec<u8>>) -> Result<Produced<Infallible>, String> {
        self.steps += 1;
        if !frames.is_empty() {
            self.wake.lock().unwrap().as_ref().expect("it started")();
        }
        Ok(Produced::sent(Vec::new(), Default::default()))
    }

    fn on_wake(&self, wake: Wake) {
        *self.wake.lock().unwrap() = Some(wake);
    }

    fn stop_recording(&mut self) {}

    fn stop(&mut self) {}
}

/// What a guest was granted asks for a step as anything of its moves on, an instance the guest
/// spawned taking in what it was sent for one: what that changes is told, and the guest itself
/// runs only for what it takes in, or once it woke itself.
#[test]
fn a_step_with_nothing_for_the_guest_runs_none_of_it() {
    let work = Arc::new(Mutex::new(None));
    let make: MakeInterface = {
        let work = Arc::clone(&work);
        Arc::new(move |_| Box::new(Working(Arc::clone(&work))))
    };
    let mut guest = Capable::new(
        Counting::default(),
        false,
        Grants {
            extensions: vec![("working".to_owned(), make)],
            ..Grants::default()
        },
        Clock::default(),
        (Arc::default(), Arc::new(AtomicBool::new(true))),
        Regrants::default(),
    );
    guest.on_wake(Arc::new(|| {}));
    guest.start().unwrap();

    *work.lock().unwrap() = Some("a type module's step is in flight");
    guest.step(Vec::new()).unwrap();
    assert!(guest.take_changed(), "the interface's work began");
    assert_eq!(guest.guest.steps, 0, "which is nothing the guest takes in");

    guest.step(vec![vec![1]]).unwrap();
    assert_eq!(guest.guest.steps, 1, "it takes in what it was sent");
    guest.step(Vec::new()).unwrap();
    assert_eq!(guest.guest.steps, 2, "it woke itself");
    guest.step(Vec::new()).unwrap();
    assert_eq!(guest.guest.steps, 2);
}
