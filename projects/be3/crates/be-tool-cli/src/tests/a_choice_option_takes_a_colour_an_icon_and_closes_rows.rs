use super::*;

#[tokio::test]
async fn a_choice_option_takes_a_colour_an_icon_and_closes_rows() {
    let harness = Harness::start().await;
    let tracker = Tracker::new(harness.owner().await, sources());
    board(&tracker).await;
    let workspace = tracker.find("Tracker", |_| true).await.unwrap().id;
    let settings = an_agent_given(&harness, &tracker, workspace).await;
    let be = deployed::Deployed::start(&harness, &settings).await;
    // `_` stands for a space.
    let run = async |line: &str| {
        let arguments: Vec<String> = line.split(' ').map(|word| word.replace('_', " ")).collect();
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        let ran = be.run(&arguments, "").await;
        match ran.code {
            Some(0) => Ok(ran.said),
            _ => Err(ran.complained),
        }
    };
    let status = |fields: &str| {
        fields
            .lines()
            .find(|line| line.starts_with("Status\t"))
            .unwrap()
            .to_owned()
    };

    let fields = run("Issues fields").await.unwrap();
    assert_eq!(status(&fields), "Status\tone of To do (gray), Done (gray)");

    let fields = run("Issues option Status done closed=yes icon=done color=Blue")
        .await
        .unwrap();
    assert_eq!(
        status(&fields),
        "Status\tone of To do (gray), Done (blue, icon done, closed)"
    );

    let fields = run("Issues option Status Backlog first=yes default=yes icon=backlog --new")
        .await
        .unwrap();
    assert!(fields.starts_with("added Backlog to Status\n"), "{fields}");
    assert_eq!(
        status(&fields),
        "Status\tone of Backlog (gray, icon backlog, default), To do (gray), Done (blue, icon done, closed)"
    );

    let fields = run("Issues option Status To_do after=Done name=Todo")
        .await
        .unwrap();
    assert_eq!(
        status(&fields),
        "Status\tone of Backlog (gray, icon backlog, default), Done (blue, icon done, closed), Todo (gray)"
    );

    let fields = run("Issues option Status Backlog default=no")
        .await
        .unwrap();
    assert_eq!(
        status(&fields),
        "Status\tone of Backlog (gray, icon backlog), Done (blue, icon done, closed), Todo (gray)"
    );

    let refused = run("Issues option Status Bakclog icon=backlog")
        .await
        .expect_err("a misspelt option is refused, not added");
    assert!(
        refused.contains("Bakclog is not one of Status") && refused.contains("add it with --new"),
        "{refused}"
    );
    let refused = run("Issues option Status done --new")
        .await
        .expect_err("an option that exists, in any case, is not added twice");
    assert!(refused.contains("Status already has done"), "{refused}");
    let refused = run("Issues option Status Todo name=backlog")
        .await
        .expect_err("a rename to a name the column has is refused");
    assert!(refused.contains("Status already has backlog"), "{refused}");

    let refused = run("Issues option Status Done color=mauve")
        .await
        .unwrap_err();
    assert!(
        refused.contains("gray, blue, teal, green, yellow, orange, red, pink, purple"),
        "{refused}"
    );
    let refused = run("Issues option Status Done icon=rocket")
        .await
        .unwrap_err();
    assert!(refused.contains("none, backlog, todo"), "{refused}");
    let refused = run("Issues option Status Done closed=maybe")
        .await
        .unwrap_err();
    assert!(refused.contains("yes or no"), "{refused}");
    let refused = run("Issues option Title Done closed=yes")
        .await
        .unwrap_err();
    assert!(refused.contains("no choice column"), "{refused}");
    let refused = run("Issues option Status Done after=Later")
        .await
        .unwrap_err();
    assert!(refused.contains("Backlog, Done, Todo"), "{refused}");

    harness.stop().await;
}
