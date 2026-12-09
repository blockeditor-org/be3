use super::*;

/// A desktop session in a host that stages no app for it: the root asks which app edits the
/// session's block, and the session's notice says why it shows nothing, in the host's words,
/// with no Reload, since nothing stopped that could start again.
#[test]
fn a_desktop_session_whose_app_is_not_staged_says_its_block_could_not_be_opened() {
    let mut start = HostTest::program(false, false);
    start.arguments = ["--dev-workspace", "--desktop"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let mut host = HostTest::begin(start, crate::ROOT_SHOWN, false, None);
    host.wait("Label value=\"no app edits the block's type\"");
    host.gone("#session.crashed.reload");
    host.crop("#session.crashed");
    host.snapshot("a_desktop_session_whose_app_is_not_staged_says_its_block_could_not_be_opened");
    host.close();
}
