use super::*;

#[test]
fn a_second_start_hands_over_what_it_was_opened_with() {
    let directory = directory("hands-over");
    let Ok(Claim::First(first)) = claim(&directory) else {
        panic!("the first start claims the directory");
    };
    let (opened, heard) = std::sync::mpsc::channel();
    first.hand_to(move |with| {
        let _ = opened.send(with);
    });
    let Ok(Claim::Running(running)) = claim(&directory) else {
        panic!("a second start finds the first running");
    };
    let all = vec![
        OpenedWith::Link("https://example.com/?a b#\n".to_owned()),
        OpenedWith::File(file(directory.join("two\nlines"))),
        OpenedWith::Notification("7f".to_owned()),
    ];
    for with in [all, Vec::new()] {
        running.hand_over(&with).expect("the first start answers");
        let opened = heard.recv().expect("the first start heard it");
        assert_eq!(opened, Opened { window: None, with });
    }
}
