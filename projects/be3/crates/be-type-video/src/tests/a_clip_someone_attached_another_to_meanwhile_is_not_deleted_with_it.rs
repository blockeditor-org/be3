use super::*;
use crate::{VideoClip, VideoContent, VideoOperation, VideoProject};

#[test]
fn a_clip_someone_attached_another_to_meanwhile_is_not_deleted_with_it() {
    let first = VideoClip::new(Uuid::new_v4(), 10);
    let second = VideoClip::new(Uuid::new_v4(), 5);
    let (first_id, second_id) = (first.id, second.id);
    let mut base = VideoContent::default();
    for (index, clip) in [first, second.clone()].into_iter().enumerate() {
        let insert = VideoOperation::InsertClip { clip, index };
        base = edited(&base, [VideoProject::edit_for(&base, &insert)]);
    }
    let attach = VideoProject::edit_for(
        &base,
        &VideoOperation::UpdateClips {
            clips: vec![second.attached_to(first_id, 1)],
        },
    );
    let delete = |of: &VideoContent| {
        VideoProject::edit_for(
            of,
            &VideoOperation::RemoveClips {
                ids: vec![first_id],
            },
        )
    };
    let attached = edited(&base, [attach]);

    let unseen = edited(&attached, [delete(&base)]);
    let seen = edited(&attached, [delete(&attached)]);

    let left: Vec<Uuid> = (unseen.root().video().clips().iter().map(|clip| clip.id)).collect();
    assert_eq!(left, [first_id, second_id]);
    assert!(seen.root().video().clips().is_empty());
}
