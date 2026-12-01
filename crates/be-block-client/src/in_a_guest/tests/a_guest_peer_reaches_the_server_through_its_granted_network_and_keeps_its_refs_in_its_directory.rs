use super::*;

#[test]
fn a_guest_peer_reaches_the_server_through_its_granted_network_and_keeps_its_refs_in_its_directory()
{
    let runtime = tokio::runtime::Runtime::new().expect("a runtime for the server and peers");
    be_lib_build_id::install("test");
    let server = runtime.block_on(be_server::Running::start(be_server::ServerConfig::OPEN));
    let url = format!("ws://{}", server.address);
    let token = runtime.block_on(server.register("guest@example.com", "Guest"));
    let identity = [7; 32];
    let owner = runtime.block_on(peer(&url, identity, &token, None));
    let organization = owner.organization();

    let directory = std::env::temp_dir().join(format!(
        "be-block-client-guest-testing-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the guest's directory is made");
    let (mut guest, woken) = spawn(directory.clone());
    guest
        .send(vec![
            Ask::Make {
                url: url.clone(),
                build: "test".to_owned(),
                identity,
                token: token.clone(),
                organization,
                text: "made in a guest".to_owned(),
            }
            .frame(),
        ])
        .expect("the guest takes the ask");
    let block = match told(&mut guest, &woken) {
        Told::Made { block } => block,
        Told::Failed(why) => panic!("the guest made no note: {why}"),
    };

    let reader = runtime.block_on(peer(&url, identity, &token, Some(organization)));
    let note = runtime
        .block_on(reader.open::<TextContent>(block))
        .expect("the note opens")
        .expect("the note has content");
    assert_eq!(
        TextBlock::text(&note),
        "made in a guest",
        "another device reads what the guest made through its host's network"
    );
    let refs = directory.join("be-refs.sqlite3");
    assert!(
        refs.metadata().is_ok_and(|kept| kept.len() > 0),
        "the guest kept its refs database in the directory granted it"
    );
    let _ = std::fs::remove_dir_all(&directory);
}
