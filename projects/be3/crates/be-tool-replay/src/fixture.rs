use std::time::Duration;

use be_host_recorder::{Header, Step};
use be_sim_host::fixture::{Fixture, Given, GivenFrame, Made, hex};
use be_wasm_host::tape::Call;
use be_wasm_ops::FrameHead;

use crate::{Modules, frames::Names, play};

/// What the guest of `recording` was given up to `to` since it began, for a test to give a build of
/// it again. One that spawns others is no such guest: they would answer it.
pub fn fixture(
    recording: Vec<u8>,
    modules: &Modules,
    to: Option<Duration>,
) -> Result<Fixture, String> {
    let header = Header::read(&recording)?;
    if header.path.is_empty() {
        return Err("the root is tested with its apps, in a host test".to_owned());
    }
    if header.from.is_some() {
        return Err(
            "the recording begins with a copy of its guest's memory, which no other build can go \
             on with: its start is gone"
                .to_owned(),
        );
    }
    let played = play(recording, None, modules, to, |_| ())?;
    let mut names = Names::of([]);
    let mut made = Made::default();
    let steps = played
        .steps
        .iter()
        .filter(|step| step.call != Call::Shutdown);
    Ok(Fixture {
        app: header.name,
        memory_limit: header.memory_limit,
        steps: steps
            .map(|step| given(step, &mut names, &mut made))
            .collect(),
    })
}

fn given(step: &Step, names: &mut Names, made: &mut Made) -> Given {
    let frames = step.delivered.iter().map(|frame| GivenFrame {
        is: names.frame(frame),
        answers: FrameHead::of(frame)
            .ok()
            .and_then(|head| made.call(head.op())),
        frame: hex(frame),
    });
    let given = Given {
        frames: frames.collect(),
        clocks: step.clocks.clone(),
        random: step.random.iter().map(|drawn| hex(drawn)).collect(),
    };
    for frame in &step.sent {
        names.frame(frame);
        made.sent(frame);
    }
    given
}
