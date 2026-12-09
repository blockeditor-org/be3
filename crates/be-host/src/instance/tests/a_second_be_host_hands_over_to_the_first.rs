use super::*;

#[test]
fn a_second_be_host_hands_over_to_the_first() {
    let dir = data_dir("hands-over");
    let Ok(Claim::First(first)) = claim(&dir) else {
        panic!("the first be-host claims its data");
    };
    let (handed, heard) = std::sync::mpsc::channel();
    first.serve(move || {
        let _ = handed.send(());
    });
    let Ok(Claim::Running(running)) = claim(&dir) else {
        panic!("a second be-host finds the first running");
    };
    running.hand_over().expect("the first be-host answers");
    heard.recv().expect("the first be-host heard the second");
    running
        .hand_over()
        .expect("the first be-host answers every second be-host");
    heard
        .recv()
        .expect("the first be-host heard the second again");
}
