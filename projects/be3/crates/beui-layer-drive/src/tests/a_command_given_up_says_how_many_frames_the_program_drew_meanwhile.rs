use super::*;

#[test]
fn a_command_given_up_says_how_many_frames_the_program_drew_meanwhile() {
    let inbox = Inbox::default();
    let busy = ["an app starts".to_owned()];
    inbox.note_frame(&busy, None);
    let drawn = inbox.drawn();
    let given_up = || timed_out(Duration::from_secs(30), &inbox, drawn);
    assert_eq!(
        given_up(),
        "timed out after 30 seconds, in which the program drew 0 frames; the program was still \
         busy: an app starts"
    );
    inbox.note_frame(&busy, None);
    inbox.note_frame(&busy, None);
    assert_eq!(
        given_up(),
        "timed out after 30 seconds, in which the program drew 2 frames; the program was still \
         busy: an app starts"
    );
}
