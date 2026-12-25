use super::*;

/// An artifact whose settings change as it is made is made again with the last of them, and is not
/// done until that is, whether or not the editor had taken them when it answered for others.
#[test]
fn an_artifact_asked_for_again_as_it_is_made_is_answered_once() {
    let again = |settings: u8| EditorEvent::RegenerateArtifact(vec![settings]);
    let mut editing = Editing::open();
    editing.asks();
    for settings in 1..=3 {
        editing.happens(again(settings));
        assert!(editing.answers().is_empty());
    }
    assert!(
        editing.regenerates(1, Ok(())).is_empty(),
        "made with the first"
    );
    assert!(editing.asks().is_empty());
    assert_eq!(editing.took.take(), [vec![again(1)], vec![again(3)]]);
    assert!(
        editing.regenerates(1, Ok(())).is_empty(),
        "made with the first, said once the last are taken"
    );
    assert_eq!(
        editing.regenerates(3, Ok(())),
        [EditorAnswer::Regenerated(Ok(()))]
    );
}
