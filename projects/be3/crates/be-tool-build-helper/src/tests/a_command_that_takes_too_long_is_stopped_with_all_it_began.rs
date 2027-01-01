use super::*;

use std::{process::Command, time::Instant};

use crate::host::Stop;

#[test]
fn a_command_that_takes_too_long_is_stopped_with_all_it_began() {
    let host = host("too-long");
    fs::create_dir_all(&host.state).unwrap();
    let mut command = Command::new("sh");
    // Its child holds the pipes too, so reading them ends only once both are gone.
    command.args(["-c", "echo begun; sleep 1000 & sleep 1000"]);
    let stop = Stop {
        at: Instant::now(),
        free: 0,
    };

    let stopped = host.run(&mut command, &stop, &mut |_| {});

    let why = "It took too long, so sh was stopped".to_owned();
    assert_eq!(stopped, Err(why));
    fs::remove_dir_all(directory(&host)).unwrap();
}
