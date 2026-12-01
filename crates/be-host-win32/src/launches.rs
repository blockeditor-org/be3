use std::collections::HashSet;
use std::path::{Path, PathBuf};

const UNCLAIMED_KEPT: usize = 32;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Launch {
    pub process_id: Option<u32>,
    /// When that process started (`Desktop::process_started`), so a pid Windows reuses after it
    /// exits is never taken for it: a launch with a process and no start time is let go.
    pub started: Option<u64>,
    pub program: Option<String>,
    pub command: Vec<String>,
    pub launch: Option<u64>,
    pub target: Option<PathBuf>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Origin {
    pub program: Option<String>,
    pub command: Vec<String>,
    pub launch: Option<u64>,
}

#[derive(Clone, Debug)]
struct Started {
    launch: Launch,
    claimed: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Launches {
    started: Vec<Started>,
}

impl Launches {
    pub fn add(&mut self, launch: Launch) {
        self.started.push(Started {
            launch,
            claimed: false,
        });
        let unclaimed = self
            .started
            .iter()
            .filter(|started| !started.claimed)
            .count();
        if unclaimed > UNCLAIMED_KEPT
            && let Some(oldest) = self.started.iter().position(|started| !started.claimed)
        {
            self.started.remove(oldest);
        }
    }

    pub fn origin(&mut self, process_id: u32, exe: Option<&Path>) -> Origin {
        let by_process = self
            .started
            .iter()
            .rposition(|started| started.launch.process_id == Some(process_id));
        let by_target = || {
            let exe = exe?;
            self.started.iter().position(|started| {
                !started.claimed
                    && started
                        .launch
                        .target
                        .as_deref()
                        .is_some_and(|target| same_path(target, exe))
            })
        };
        let Some(index) = by_process.or_else(by_target) else {
            return Origin {
                program: None,
                command: exe
                    .map(|exe| vec![exe.to_string_lossy().into_owned()])
                    .unwrap_or_default(),
                launch: None,
            };
        };
        let started = &mut self.started[index];
        started.claimed = true;
        started.launch.process_id = Some(process_id);
        Origin {
            program: started.launch.program.clone(),
            command: started.launch.command.clone(),
            launch: started.launch.launch,
        }
    }

    pub fn retain_processes(&mut self, processes: &HashSet<u32>) {
        self.started.retain(|started| {
            !started.claimed
                || started
                    .launch
                    .process_id
                    .is_some_and(|process| processes.contains(&process))
        });
    }

    /// Drops each launch whose process has exited, or whose pid now names another process.
    pub fn retain_alive(&mut self, alive: impl Fn(u32, Option<u64>) -> bool) {
        self.started.retain(|started| {
            started
                .launch
                .process_id
                .is_none_or(|process| alive(process, started.launch.started))
        });
    }

    /// The processes of the programs launched, whose windows are shown as they open.
    pub fn processes(&self) -> impl Iterator<Item = u32> + '_ {
        self.started
            .iter()
            .filter_map(|started| started.launch.process_id)
    }

    pub fn len(&self) -> usize {
        self.started.len()
    }

    pub fn is_empty(&self) -> bool {
        self.started.is_empty()
    }
}

pub fn same_path(a: &Path, b: &Path) -> bool {
    let fold = |path: &Path| path.to_string_lossy().replace('/', "\\").to_lowercase();
    fold(a) == fold(b)
}
