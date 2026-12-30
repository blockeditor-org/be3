use std::{cell::RefCell, rc::Rc};

use be_sdk_api::{
    PresentCommit,
    app::exports::{Guest, GuestEditor, dispatch},
    ops::{
        Connection, Incoming, OpError, OpId, Outcome, Side,
        guest::{Executor, LocalFuture, Serve, spawn},
    },
};
use be_wasm_sandbox_api::sandbox::embed::Call;

use super::*;

const EDITOR: EditorInstanceId = EditorInstanceId(1);

type Log = Rc<RefCell<Vec<String>>>;

/// An app that logs what it hears of its editor.
struct App(Log);

struct Open(Log);

impl GuestEditor for Open {
    fn on_drop(&self) -> LocalFuture<()> {
        self.0.borrow_mut().push("closed".to_owned());
        Box::pin(std::future::ready(()))
    }
}

impl Guest for App {
    type Editor = Open;

    fn new_editor(&self, _: OpId, _: EditorInstanceId, _: String) -> Open {
        Open(Rc::clone(&self.0))
    }

    fn screens(&self, screens: Vec<ScreenRequest>) -> LocalFuture<()> {
        self.0
            .borrow_mut()
            .push(format!("{} screens", screens.len()));
        Box::pin(std::future::ready(()))
    }

    fn surface_event(&self, _: EditorInstanceId, _: SurfaceEvent) -> LocalFuture<()> {
        unreachable!("nothing happens to it")
    }

    fn configure(&self, _: u64) -> LocalFuture<()> {
        Box::pin(std::future::ready(()))
    }

    fn draw(&self, _: u64, _: u64) -> LocalFuture<PresentCommit> {
        Box::pin(std::future::pending())
    }

    fn put_away(&self) -> LocalFuture<()> {
        unreachable!("it is not put away")
    }

    fn shutdown(&self) -> LocalFuture<()> {
        unreachable!("it is not shut down")
    }
}

/// The app of the root's one editor, as the root's host would run it.
struct Running {
    root: Executor,
    host: Connection,
    app: Executor,
    log: Log,
}

impl Running {
    fn new() -> Self {
        let log = Log::default();
        let guest = Rc::new(App(Rc::clone(&log)));
        let app = Executor::new(Box::new(move |resources, mut started| {
            dispatch(&guest, resources, &mut started)
                .unwrap_or(Serve::Done(Outcome::Err(OpError::Unsupported)))
        }));
        let taken = Rc::clone(&log);
        app.enter(|| {
            let mut input = be_sdk_api::host::guest::input();
            spawn(async move {
                while let Some(input) = input.recv().await {
                    let commands = input.into_iter().map(|input| match input {
                        AppInput::RunAction { id, .. } => id,
                        other => panic!("{other:?} is no command"),
                    });
                    taken.borrow_mut().extend(commands);
                }
            });
        });
        Self {
            root: Executor::new(Box::new(|_, _| {
                Serve::Done(Outcome::Err(OpError::Canceled))
            })),
            host: Connection::new(Side::Host),
            app,
            log,
        }
    }

    /// Has the app take in what `embedded` sent it: what it says to that.
    fn step(&mut self) -> Vec<Vec<u8>> {
        let mut sent = Vec::new();
        self.root.step(Vec::new(), &mut sent).expect("it steps");
        let mut frames = Vec::new();
        for frame in sent {
            self.host.receive(&frame).expect("the root's frames decode");
            while let Some(event) = self.host.next_event() {
                if let Incoming::Started(started) = event
                    && Call::accepts(&started)
                    && let Some(Call::InstanceSend { frames: sent, .. }) =
                        Call::accept(&mut self.host, started)
                {
                    frames.extend(sent.0);
                }
            }
        }
        let mut said = Vec::new();
        self.app
            .step(frames, &mut said)
            .expect("the host's frames decode");
        said
    }

    fn log(&self) -> Vec<String> {
        self.log.take()
    }
}

fn command(id: &str) -> AppCall {
    AppCall::Input(AppInput::RunAction {
        view: ViewRef {
            instance: EDITOR,
            view: be_sdk_api::ViewId::MAIN,
        },
        id: id.to_owned(),
        anchor: None,
    })
}

/// What a person does while the app is busy with what they did before waits at the root, and so
/// does the close of the editor they did it in. An app that never takes it is closed all the same,
/// once the root gives up on it.
#[test]
fn what_a_person_does_and_closes_at_once_reaches_the_editor_before_it_closes() {
    for hangs in [false, true] {
        let mut running = Running::new();
        let embedded = running.root.enter(|| {
            let embedded = super::running("app", &[]);
            let mut state = embedded.state.quietly();
            state.served.insert(EDITOR, "grant".to_owned());
            state.open(EDITOR);
            drop(state);
            embedded.show_editor(EDITOR, vec![crate::children::tests::screen()]);
            embedded
        });
        let did = |running: &Running, id: &str| {
            running.root.enter(|| {
                let mut state = embedded.state.quietly();
                state.wire.send([command(id)]);
                state.flush();
            });
        };
        let hears = |running: &Running, said: Vec<Vec<u8>>| {
            running
                .root
                .enter(|| embedded.state.quietly().receive(said));
        };
        let said = running.step();
        hears(&running, said);
        did(&running, "first");
        let said = running.step();
        assert!(running.log().ends_with(&["first".to_owned()]));

        did(&running, "second");
        running.root.enter(|| embedded.close_editor(EDITOR));
        running.step();
        assert!(
            running.log().is_empty(),
            "it has yet to say it took the first"
        );

        if hangs {
            let given_up = crate::now() + crate::children::IDLE_TIMEOUT;
            running.root.enter(|| embedded.give_up_closes(given_up));
            running.step();
            assert_eq!(running.log(), ["0 screens", "closed"]);
        } else {
            hears(&running, said);
            running.step();
            assert_eq!(running.log(), ["second", "0 screens", "closed"]);
        }
    }
}
