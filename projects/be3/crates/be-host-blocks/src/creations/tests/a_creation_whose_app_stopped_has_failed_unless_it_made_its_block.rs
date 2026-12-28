use be_sdk_api::CreationProgress;

use super::*;

/// A placer waiting for a creation it committed hears it failed once the app making it stops,
/// not that it is still being made; a block it made already stays made.
#[test]
fn a_creation_whose_app_stopped_has_failed_unless_it_made_its_block() {
    let status = |progress| {
        let target = CreationTarget {
            editor: Uuid::nil(),
            template: "canvas".into(),
            name: "Canvas".into(),
            dialog: false,
        };
        let creation = Creation {
            progress: Some(progress),
            ..Creation::new(target)
        };
        creation_status(Some(&creation), Some(&"the app stopped".to_owned()), None)
    };
    assert_eq!(
        status(CreationProgress::Working),
        Some(CreationProgress::Failed(
            "Canvas could not be created: the app stopped".to_owned()
        ))
    );
    let made = CreationProgress::Created(Uuid::from_bytes([7; 16]));
    assert_eq!(status(made.clone()), Some(made));
}
