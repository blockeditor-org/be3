use super::*;

struct Newer;

impl be_block_content::BlockContent for Newer {
    const CONTENT_TYPE: Uuid = be_block::SettingsContent::CONTENT_TYPE;

    fn encode(&self) -> Vec<u8> {
        b"of another build".to_vec()
    }

    fn decode(_: &[u8]) -> Result<Self, be_block_content::ContentError> {
        Ok(Self)
    }
}

/// The settings of a local account are of a newer build, and nothing says that its other blocks
/// don't read: they are not what the page offers to remove, and an ask to start over removes
/// nothing.
#[test]
fn a_local_account_whose_settings_do_not_open_loses_nothing_to_starting_over() {
    let harness = be_host_testing::Harness::start();
    let (account, data) = local();
    let mut core = started(&data, String::new());
    let settings = settings_of(&mut core);
    stopped_over(core, &harness, &account, settings, &Newer);

    let mut core = started(&data, String::new());
    let view = opens(&mut core, |view| {
        matches!(view.opening, Some(Opening::Failed(_)))
    });
    let Some(Opening::Failed(failure)) = view.opening else {
        unreachable!()
    };
    assert_eq!(failure.why, NotOpened::Settings, "{}", failure.detail);

    let refs =
        be_host_stack::refs_in(be_host_stack::instance::DATA.as_ref()).expect("the database opens");
    for keeps in [
        Keeps::Accounts,
        Keeps::Organizations,
        Keeps::Organization(KeptOrganization {
            account: account.id.into_bytes(),
            organization: account.id.into_bytes(),
        }),
    ] {
        core.ask(CoreCommand::StartOver(keeps));
        assert!(refs.knows("", account.id, account.id).expect("it reads"));
    }
    let _ = std::fs::remove_dir_all(&data);
}
