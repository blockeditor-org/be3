use super::*;

/// A deployed `be` ships with no app, so what it knows of a block's type it reads from its
/// release: a text is written through the type module the mirror serves, and read again by the
/// next `be`, which has every file it needs in its cache.
#[tokio::test]
async fn a_deployed_be_reads_a_block_through_its_releases_type_module() {
    let harness = Harness::start().await;
    let owner = Tracker::new(harness.owner().await, sources());
    let (page, settings) =
        shared_with_an_agent(&harness, &owner, be_type_text::TextContent::CONTENT_TYPE).await;
    let be = deployed::Deployed::start(&harness, &settings).await;
    let run = async |arguments: &[&str]| {
        let mut command = be.command(arguments);
        let output = tokio::task::spawn_blocking(move || command.output());
        let output = output.await.unwrap().expect("be runs");
        let said = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "be {arguments:?}: {said}");
        String::from_utf8(output.stdout).unwrap()
    };

    run(&["whoami"]).await;
    assert_eq!(
        be.take_downloaded(),
        Vec::<String>::new(),
        "nothing it needs no type for"
    );

    let page = page.to_string();
    run(&[&page, "write", "Read from the release."]).await;
    let downloaded = be.take_downloaded();
    for file in [crate::release::HASHES, "apps.json", "text_block_types.wasm"] {
        assert_eq!(
            downloaded.iter().filter(|read| *read == file).count(),
            1,
            "{file} is downloaded once: {downloaded:?}"
        );
    }

    let read = run(&[&page, "cat"]).await;
    assert_eq!(read.trim(), "Read from the release.");
    assert_eq!(
        be.take_downloaded(),
        Vec::<String>::new(),
        "it reads its cache"
    );
    harness.stop().await;
}
