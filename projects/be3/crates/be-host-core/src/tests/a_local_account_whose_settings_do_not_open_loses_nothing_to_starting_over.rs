use super::*;

const IDENTITY: [u8; 32] = [7; 32];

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
    // Its one organization goes by its own id.
    let organization = Uuid::new_v4();
    let account = SavedAccount {
        server: ServerLocation::Local,
        id: organization,
        email: String::new(),
        name: "Local".to_owned(),
        token: String::new(),
        last_organization_id: Some(organization),
        authorization: None,
    };
    let data = kept(&account, IDENTITY);
    let mut core = started(&data, String::new());
    let settings = opens(&mut core, |view| view.settings.is_some()).settings;
    core.stop();
    be_host_stack::stop_and_wait();
    drop(core);
    let stack = std::path::Path::new(be_host_stack::instance::DATA);
    let config = be_host_stack::Config {
        local: true,
        server_url: String::new(),
        account: account.id,
        organization,
        identity: IDENTITY,
        ..harness.config(stack.to_owned())
    };
    let settings = Uuid::from_bytes(settings.expect("they are shown").block);
    be_host_stack::testing::save_locally(&config, settings, &Newer);

    let mut core = started(&data, String::new());
    let view = opens(&mut core, |view| {
        matches!(view.opening, Some(Opening::Failed(_)))
    });
    let Some(Opening::Failed(failure)) = view.opening else {
        unreachable!()
    };
    assert_eq!(failure.why, NotOpened::Settings, "{}", failure.detail);

    let refs = be_host_stack::refs_in(stack).expect("the database opens");
    for keeps in [
        Keeps::Accounts,
        Keeps::Organizations,
        Keeps::Organization(KeptOrganization {
            account: account.id.into_bytes(),
            organization: organization.into_bytes(),
        }),
    ] {
        core.ask(CoreCommand::StartOver(keeps));
        assert!(refs.knows("", account.id, organization).expect("it reads"));
    }
    let _ = std::fs::remove_dir_all(&data);
}
