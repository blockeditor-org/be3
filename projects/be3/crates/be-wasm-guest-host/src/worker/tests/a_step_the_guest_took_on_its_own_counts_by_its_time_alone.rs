use super::*;

struct Queued(Vec<Event<std::convert::Infallible>>);

impl Channel for Queued {
    type Presented = std::convert::Infallible;

    fn step(&mut self, _frames: Vec<Vec<u8>>) -> bool {
        true
    }

    fn receive(&mut self) -> Received<Self::Presented> {
        match self.0.pop() {
            Some(event) => Received::Event(event),
            None => Received::Empty,
        }
    }

    fn take_woken(&mut self) -> bool {
        false
    }
}

#[test]
fn a_step_the_guest_took_on_its_own_counts_by_its_time_alone() {
    let took = |millis| StepTime {
        step: Duration::from_millis(millis),
        wall: Duration::from_millis(millis + 1),
        ..StepTime::default()
    };
    let ran = |millis| Event::Ran(Produced::sent(Vec::new(), took(millis)));
    let ready = Event::Ready(Produced::sent(Vec::new(), took(9)));
    let mut worker = Worker::new(Queued(vec![ran(2), ran(5), ready]), Arc::default());
    for _ in 0..3 {
        assert_eq!(worker.poll(), None);
    }
    let steps = Steps {
        count: 0,
        longest: Duration::from_millis(5),
        cpu: Duration::from_millis(7),
        wall: Duration::from_millis(9),
        core: None,
        thread: None,
        painted: 0,
    };
    assert_eq!(worker.take_stepped(), steps);
    assert_eq!(worker.take_stepped(), Steps::default());
}
