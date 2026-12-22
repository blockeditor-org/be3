//! `be3:root/compositor`, served to a root that shows another root's windows
//! (`Root::showing_compositor`): what the host last showed it of them, and what it asked.

use be_wasm_ops::{Connection, OpError, OpId, Reply};
use be_wasm_root_api::{Picture, Pictures, PlacedWindow, compositor::embed::Call, input::FileDrag};

#[derive(Default)]
pub(crate) struct Compositor {
    pictures: Pictures,
    /// The `pictures` calls waiting for one it has not seen.
    watchers: Vec<Reply<Pictures, be_wasm_ops::wire::Schema>>,
    asked: Vec<Asked>,
}

/// What a root asked of the compositor's windows (`Root::take_asked_of_compositor`).
#[derive(Clone, Debug, PartialEq)]
pub enum Asked {
    /// `compositor.set-windows`: all its windows, and be-lib-ui-types' `WindowReport`s, encoded.
    Windows {
        windows: Vec<PlacedWindow>,
        reports: Vec<u8>,
    },
    /// `compositor.deliver`: input, as `Root::input` hands it.
    Input {
        window: Option<u64>,
        scale: f32,
        events: Vec<u8>,
    },
    /// `compositor.drag-files`.
    Files { window: Option<u64>, drag: FileDrag },
}

impl Compositor {
    pub(crate) fn call(&mut self, call: Call, connection: &mut Connection) {
        match call {
            Call::SetWindows {
                windows,
                reports,
                reply,
            } => {
                self.asked.push(Asked::Windows { windows, reports });
                reply.send(connection, &());
            }
            Call::Deliver {
                window,
                scale,
                events,
                reply,
            } => {
                self.asked.push(Asked::Input {
                    window,
                    scale,
                    events,
                });
                reply.send(connection, &());
            }
            Call::DragFiles {
                window,
                drag,
                reply,
            } => {
                self.asked.push(Asked::Files { window, drag });
                reply.send(connection, &());
            }
            Call::Pictures { seen, reply } => {
                self.watchers.push(reply);
                if seen != self.pictures.generation {
                    self.answer(connection);
                }
            }
        }
    }

    /// Shows the root `windows`, and what the compositor asked of its windows in the frame that
    /// drew them. Answers whether the root waited for it.
    pub(crate) fn show(
        &mut self,
        windows: Vec<Picture>,
        requests: Option<Vec<u8>>,
        connection: &mut Connection,
    ) -> bool {
        if windows == self.pictures.windows && requests.is_none() {
            return false;
        }
        self.pictures.generation += 1;
        self.pictures.windows = windows;
        self.pictures.requests.extend(requests);
        self.answer(connection)
    }

    fn answer(&mut self, connection: &mut Connection) -> bool {
        if self.watchers.is_empty() {
            return false;
        }
        for reply in std::mem::take(&mut self.watchers) {
            reply.send(connection, &self.pictures);
            self.pictures.requests.clear();
        }
        true
    }

    pub(crate) fn canceled(&mut self, op: OpId, connection: &mut Connection) -> bool {
        let Some(at) = self.watchers.iter().position(|reply| reply.op() == op) else {
            return false;
        };
        self.watchers.remove(at).fail(connection, OpError::Canceled);
        true
    }

    pub(crate) fn take_asked(&mut self) -> Vec<Asked> {
        std::mem::take(&mut self.asked)
    }
}
