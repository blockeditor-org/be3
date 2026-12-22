use super::*;

/// What an editor could not do that the person asked of it, which its root relays, is a notice
/// of the host's own.
#[test]
fn a_failure_an_editor_reports_is_shown_as_a_notice() {
    let mut forwarded: Forwarded<InstanceHost> = Forwarded::new(&app());
    let editor = EditorInstanceId(1);
    forwarded.open(
        editor,
        InstanceRole::Picker(Uuid::nil()),
        Uuid::nil(),
        &Arc::default(),
    );
    let message = format!("The picture could not be read ({:?}).", Uuid::new_v4());
    forwarded.shell_told(editor, vec![ShellMessage::ReportFailure(message.clone())]);
    let shown: Vec<_> = be_host_base::notices::shown()
        .into_iter()
        .filter(|notice| notice.message == message)
        .collect();
    assert_eq!(shown.len(), 1, "shown once");
    assert!(!shown[0].refusal, "it reads as a failure, not as a refusal");
}
