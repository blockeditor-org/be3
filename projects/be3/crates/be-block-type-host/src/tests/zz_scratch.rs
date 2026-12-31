use super::fleet::{Step::*, *};

#[test]
fn zz_scratch() {
    let runs: [&[Step]; 2] = [
        &[Add(0), Settle, Tell(0, Told::Seal), Crash(0)],
        &[Add(2), Settle, Add(2), Stop(2), Stop(0)],
    ];
    let which: usize = 0;
    let ran = run(runs[which]);
    panic!("{ran:?}");
}
