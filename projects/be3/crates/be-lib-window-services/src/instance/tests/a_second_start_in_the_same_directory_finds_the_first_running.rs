use super::*;

#[test]
fn a_second_start_in_the_same_directory_finds_the_first_running() {
    let here = directory("running");
    let Ok(Claim::First(first)) = claim(&here) else {
        panic!("the first start claims the directory");
    };
    let Ok(Claim::Running(_)) = claim(&here) else {
        panic!("a second start in the same directory finds the first running");
    };
    let Ok(Claim::First(_)) = claim(&directory("running-elsewhere")) else {
        panic!("a start in another directory is not stopped by the first");
    };
    drop(first);
    let Ok(Claim::First(_)) = claim(&here) else {
        panic!("the directory is free once the first start is gone");
    };
}
