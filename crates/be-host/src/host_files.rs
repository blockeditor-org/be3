//! The host's own state (`host.sqlite3`), before and beside any block stack.
//!
//! The host reads it from the copy it holds (`HostStateStore`), and each change goes to the copy
//! at once and to where it is kept. A native host keeps it itself, in this process. On the web
//! the page makes no file call (decisions/the_web_page_never_waits.md): the host's worker
//! (`web/be-worker.js`, which runs the block stacks too) opens it, hands the page what it holds
//! once (`open`), and keeps each change the page sends after
//! (decisions/web_host_state_in_a_worker.md).

#[cfg(target_arch = "wasm32")]
pub(crate) use web::{ENTRY, Unkept, keep, open};

#[cfg(target_arch = "wasm32")]
mod web {
    use std::{cell::RefCell, path::PathBuf, rc::Rc};

    use be_host_base::host_state::{HOST_STATE_FILE, Held, HostStateStore, Keeper, Write};
    use tokio::sync::{mpsc, oneshot};

    /// A change the host's worker could not keep: what it was, in words for the person
    /// (`Write::what`), and why.
    #[derive(serde::Deserialize, serde::Serialize)]
    pub(crate) struct Unkept {
        pub(crate) what: String,
        pub(crate) error: String,
    }

    type Opened = Result<Held, String>;

    /// Starts the host's worker on the host's state in `data_dir`, and waits, without blocking
    /// the page, for what it holds. A change it cannot keep is told to `report`, from the first
    /// one on.
    pub(crate) async fn open(
        data_dir: PathBuf,
        report: be_host_base::host::Post<Unkept>,
    ) -> Result<HostStateStore, String> {
        // The worker answers what the state holds on the port, its first message, and takes
        // each change after from it. A worker that drops the port unanswered drops `answer`.
        let (answer, answered) = oneshot::channel::<Vec<u8>>();
        let answer = Rc::new(RefCell::new(Some(answer)));
        let start = Start {
            data_dir,
            report: report.across(),
        };
        let mut port = be_host_stack::start_in_worker(
            ENTRY,
            postcard::to_stdvec(&start).expect("what the host's worker starts from encodes"),
        );
        port.listen(
            {
                let answer = Rc::clone(&answer);
                move |bytes| {
                    if let Some(answer) = answer.borrow_mut().take() {
                        let _ = answer.send(bytes);
                    }
                }
            },
            // The worker went: before it answered, `open` fails; after, each change from then on
            // is lost, which the person hears of once, as of a change the worker could not keep.
            move || {
                if answer.borrow_mut().take().is_none() {
                    report.send(Unkept {
                        what: "anything you change from now on".to_owned(),
                        error: "be-host's worker stopped".to_owned(),
                    });
                }
            },
        );
        let (writes, mut taken) = mpsc::unbounded_channel::<Vec<u8>>();
        // Each change goes to the worker as it is sent, for as long as the page sends them.
        wasm_bindgen_futures::spawn_local(async move {
            while let Some(write) = taken.recv().await {
                port.post(&write);
            }
        });
        let answered = answered
            .await
            .map_err(|_| "the host's worker stopped before it read the host's state".to_owned())?;
        let held = postcard::from_bytes::<Opened>(&answered)
            .expect("what the host's worker answers decodes")?;
        Ok(HostStateStore::kept_elsewhere(held, move |write| {
            let _ = writes.send(postcard::to_stdvec(&write).expect("a host state write encodes"));
        }))
    }

    /// The name the host's worker keeps the host's state under (`keep`).
    pub(crate) const ENTRY: &str = "host-files";

    /// What the host's worker starts keeping the host's state from, as its bytes.
    #[derive(serde::Deserialize, serde::Serialize)]
    struct Start {
        data_dir: PathBuf,
        report: be_host_base::host::Across<Unkept>,
    }

    /// What the host's worker keeps the host's state with.
    struct Kept {
        keeper: Keeper,
        taken: mpsc::UnboundedReceiver<Vec<u8>>,
        report: be_host_base::host::Across<Unkept>,
    }

    impl Kept {
        fn run(&mut self, write: Write) {
            if let Err(error) = self.keeper.keep(&write) {
                self.report.send(Unkept {
                    what: write.what(),
                    error: error.to_string(),
                });
            }
        }

        /// Keeps every change sent so far.
        fn run_sent(&mut self) {
            while let Ok(write) = self.taken.try_recv() {
                self.run(decode(&write));
            }
        }
    }

    /// A change the page encoded from a `Write`: bytes that do not decode are a bug.
    fn decode(write: &[u8]) -> Write {
        postcard::from_bytes(write).expect("a host state write decodes")
    }

    /// In the host's worker, started as `ENTRY` from the bytes `open` sent: opens the state,
    /// answers what it holds on `port`, then keeps each change the page posts when the worker
    /// next yields or starts a stack's pass (`be_host_stack::run_first`), whichever comes first:
    /// a change waits at most for the synchronous stretch it arrived in.
    pub(crate) async fn keep(mut port: be_host_stack::Port, bytes: Vec<u8>) {
        // The page encoded them from a `Start`: bytes that do not decode are a bug.
        let Start { data_dir, report } =
            postcard::from_bytes(&bytes).expect("what the host's worker starts from decodes");
        let (sender, taken) = mpsc::unbounded_channel();
        // Dropped as the page's port goes, which ends the keeping.
        let sender = Rc::new(RefCell::new(Some(sender)));
        port.listen(
            {
                let sender = Rc::clone(&sender);
                move |write| {
                    if let Some(sender) = sender.borrow().as_ref() {
                        let _ = sender.send(write);
                    }
                }
            },
            move || drop(sender.borrow_mut().take()),
        );
        let opened = (|| {
            std::fs::create_dir_all(&data_dir).map_err(|error| error.to_string())?;
            let keeper =
                Keeper::open(data_dir.join(HOST_STATE_FILE)).map_err(|error| error.to_string())?;
            let held = keeper.read().map_err(|error| error.to_string())?;
            Ok::<_, String>((keeper, held))
        })();
        let encoded =
            |opened: Opened| postcard::to_stdvec(&opened).expect("the host's state encodes");
        let kept = match opened {
            Ok((keeper, held)) => {
                port.post(&encoded(Ok(held)));
                Kept {
                    keeper,
                    taken,
                    report,
                }
            }
            Err(error) => {
                port.post(&encoded(Err(error)));
                return;
            }
        };
        let kept = Rc::new(RefCell::new(kept));
        be_host_stack::run_first({
            let kept = Rc::clone(&kept);
            move || kept.borrow_mut().run_sent()
        });
        loop {
            let write =
                std::future::poll_fn(|context| kept.borrow_mut().taken.poll_recv(context));
            match write.await {
                Some(write) => kept.borrow_mut().run(decode(&write)),
                None => return,
            }
        }
    }
}
