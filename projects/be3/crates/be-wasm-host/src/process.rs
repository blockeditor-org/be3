use std::sync::{Arc, OnceLock};

/// What an instance granted the host's own process (`be3:sandbox`'s `Grant::Process`) has of it
/// through WASI: the arguments here, and its standard input, output and error. The code it exits
/// with is kept here for the host, which exits with it: nothing carries it.
#[derive(Clone, Debug)]
pub struct Process(Arc<Given>);

#[derive(Debug)]
struct Given {
    arguments: Vec<String>,
    exited: OnceLock<i32>,
}

impl Process {
    /// One started with `arguments`, the name of the program first, as every program is.
    pub fn new(arguments: Vec<String>) -> Self {
        Self(Arc::new(Given {
            arguments,
            exited: OnceLock::new(),
        }))
    }

    /// The code the instance exited with, once it did.
    pub fn exited(&self) -> Option<i32> {
        self.0.exited.get().copied()
    }

    pub(crate) fn arguments(&self) -> &[String] {
        &self.0.arguments
    }

    pub(crate) fn exit(&self, code: i32) {
        let _ = self.0.exited.set(code);
    }
}
