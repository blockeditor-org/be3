//! An app's lifecycle as its host sees it: starting, running, shutting down, and failing when
//! it takes too long at either end.
use be_sdk_api::{Hello, HelloAccepted, SurfaceSpec, SurfaceSupport, Surroundings};

const LIFECYCLE_TIMEOUT_MILLISECONDS: u64 = 5_000;

/// How long a host may take to load and link an app's module, from its spawn, before it takes the
/// load to be hung and stops the app: its session, and the while it has to say hello, start only
/// once it loaded. On the web the module is fetched and linked in a worker of its own, and a page
/// loading every app under a software renderer (SwiftShader, as in web host tests) took over a
/// minute, so the bound is only for loads that never finish, not a budget for slow ones.
pub const LOAD_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(300);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionState {
    Idle,
    Starting,
    Running,
    ShuttingDown,
    Closed,
    Failed(SessionFailure),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionFailure {
    Protocol(String),
    StartupTimedOut,
    ShutdownTimedOut,
}

pub struct Session {
    state: SessionState,
    host_name: String,
    surface: Option<SurfaceSpec>,
    granted: Option<SurfaceSpec>,
    deadline: Option<u64>,
}

impl Session {
    pub fn new(host_name: impl Into<String>, surface: Option<SurfaceSpec>) -> Self {
        Self {
            state: SessionState::Idle,
            host_name: host_name.into(),
            surface,
            granted: None,
            deadline: None,
        }
    }

    pub fn state(&self) -> &SessionState {
        &self.state
    }

    pub fn running(&self) -> bool {
        self.state == SessionState::Running
    }

    pub fn granted_surface(&self) -> Option<SurfaceSpec> {
        self.granted
    }

    pub fn start(&mut self, now_milliseconds: u64) {
        self.granted = None;
        self.state = SessionState::Starting;
        self.deadline = Some(now_milliseconds + LIFECYCLE_TIMEOUT_MILLISECONDS);
    }

    pub fn connect(&mut self, hello: &Hello, surroundings: Surroundings) -> HelloAccepted {
        if self.state != SessionState::Starting {
            self.fail(SessionFailure::Protocol(
                "the app connected twice".to_owned(),
            ));
        } else {
            self.state = SessionState::Running;
            self.deadline = None;
        }
        self.granted = match hello.surface {
            SurfaceSupport::Texture => self.surface,
            SurfaceSupport::None => None,
        };
        HelloAccepted {
            host_name: self.host_name.clone(),
            surface: self.granted,
            surroundings,
        }
    }

    pub fn shutdown(&mut self, now_milliseconds: u64) -> bool {
        match self.state {
            SessionState::Idle | SessionState::Closed | SessionState::Failed(_) => {
                self.state = SessionState::Closed;
                self.deadline = None;
                false
            }
            SessionState::Starting | SessionState::Running => {
                self.state = SessionState::ShuttingDown;
                self.deadline = Some(now_milliseconds + LIFECYCLE_TIMEOUT_MILLISECONDS);
                true
            }
            SessionState::ShuttingDown => false,
        }
    }

    pub fn shut_down(&mut self) {
        match self.state {
            SessionState::ShuttingDown => {
                self.state = SessionState::Closed;
                self.deadline = None;
            }
            SessionState::Failed(_) | SessionState::Closed => {}
            _ => self.fail(SessionFailure::Protocol(
                "the app shut down without being asked".to_owned(),
            )),
        }
    }

    pub fn fail(&mut self, failure: SessionFailure) {
        self.state = SessionState::Failed(failure);
        self.deadline = None;
    }

    pub fn next_deadline(&self) -> Option<u64> {
        self.deadline
    }

    pub fn tick(&mut self, now_milliseconds: u64) {
        if self
            .deadline
            .is_some_and(|deadline| now_milliseconds >= deadline)
        {
            let failure = match self.state {
                SessionState::Starting => SessionFailure::StartupTimedOut,
                SessionState::ShuttingDown => SessionFailure::ShutdownTimedOut,
                _ => return,
            };
            self.fail(failure);
        }
    }
}
