use super::*;

use crate::child_status::relay_shell_tell;

/// What an editor could not do that the person asked of it, which its root relays, is a notice
/// of the host's own, shown once, whether it is a dialog or not.
#[test]
fn a_failure_an_editor_reports_is_shown_as_a_notice() {
    for dialog in [false, true] {
        let mut forwarded: Forwarded<InstanceHost> = Forwarded::new(&app());
        let editor = EditorInstanceId(1);
        forwarded.open(
            editor,
            InstanceRole::Picker(Uuid::nil()),
            Uuid::nil(),
            &Arc::default(),
        );
        let message = format!("The picture could not be read ({:?}).", Uuid::new_v4());
        relay_shell_tell(
            &mut forwarded,
            editor,
            vec![ShellMessage::ReportFailure(message.clone())],
            dialog,
        );
        let shown: Vec<_> = be_host_base::notices::shown()
            .into_iter()
            .filter(|notice| notice.message == message)
            .collect();
        assert_eq!(shown.len(), 1, "shown once");
        assert!(!shown[0].refusal, "it reads as a failure, not as a refusal");
    }
}
