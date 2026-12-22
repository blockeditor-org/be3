use std::sync::mpsc;

use super::*;

/// What a be-host in process on its own thread is asked to do, with what it answers.
type Job = Box<dyn FnOnce(&mut InHost) -> String + Send>;

/// be-host in process on a thread of its own, as each is a be-host of its own there
/// (`be_host::testing`), stepped only as the test hands it a job: one after another with others.
struct OnItsThread {
    jobs: Option<mpsc::Sender<Job>>,
    answers: mpsc::Receiver<String>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl OnItsThread {
    fn start(app: &'static str) -> Self {
        let (jobs, taken) = mpsc::channel::<Job>();
        let (answer, answers) = mpsc::channel();
        let thread = std::thread::spawn(move || {
            let mut running = in_host(app, Run::OneAtATime);
            for job in taken {
                if answer.send(job(&mut running)).is_err() {
                    return;
                }
            }
        });
        Self {
            jobs: Some(jobs),
            answers,
            thread: Some(thread),
        }
    }

    /// Runs `job` on the host's thread, and answers what it answered.
    fn run(&self, job: impl FnOnce(&mut InHost) -> String + Send + 'static) -> String {
        let sent = self.jobs.as_ref().map(|jobs| jobs.send(Box::new(job)));
        assert!(matches!(sent, Some(Ok(()))), "the host's thread stopped");
        self.answers
            .recv()
            .expect("the host's thread answers, unless it panicked")
    }

    /// Runs drive's `words` on the host.
    fn drive(&self, words: &'static [&'static str]) -> String {
        self.run(move |running| running.host.drive(words))
    }
}

impl Drop for OnItsThread {
    fn drop(&mut self) {
        self.jobs = None;
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
            && !std::thread::panicking()
        {
            panic!("the host's thread panicked");
        }
    }
}

/// A notice only the first host shows.
const FIRST_ONLY: &str = "Only the first be-host says this";

/// Two be-hosts run in one process, each on its own thread and stepped in turn: a notice one
/// shows (be-host-base's `notices`, kept by the be-host its thread works for) the other never
/// does, and the other goes on settled beside it.
#[test]
fn two_be_hosts_in_process_stepped_in_turn_keep_their_notices_apart() {
    let first = OnItsThread::start(be_host::BE_ROOT);
    let second = OnItsThread::start(be_host::BE_ROOT);
    first.drive(&["settle"]);
    second.drive(&["settle"]);
    first.run(|_| {
        be_host_base::notices::report(FIRST_ONLY.to_owned());
        String::new()
    });
    first.drive(&["settle"]);
    second.drive(&["settle"]);
    let shown = first.drive(&["tree"]);
    let not_shown = second.drive(&["tree"]);
    assert!(
        shown.contains(FIRST_ONLY),
        "the first be-host shows its notice:\n{shown}"
    );
    assert!(
        !not_shown.contains(FIRST_ONLY) && !not_shown.contains("Alert"),
        "the second shows no notice of the first's:\n{not_shown}"
    );
}
