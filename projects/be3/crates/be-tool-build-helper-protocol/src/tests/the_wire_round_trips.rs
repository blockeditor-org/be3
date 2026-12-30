use super::*;

#[test]
fn the_wire_round_trips() {
    let queued = Status {
        state: State::Queued,
        position: Some(2),
        manifest: None,
        error: None,
        log: String::new(),
        length: 0,
    };
    round_trips(
        queued.clone(),
        json!({"state": "queued", "position": 2, "length": 0}),
    );
    let sha256 = "a".repeat(64);
    round_trips(
        Status {
            state: State::Succeeded,
            position: None,
            manifest: Some(Manifest {
                sha256: sha256.clone(),
                size: 3,
            }),
            log: "done\n".to_owned(),
            length: 5,
            ..queued
        },
        json!({
            "state": "succeeded",
            "manifest": {"sha256": sha256, "size": 3},
            "log": "done\n",
            "length": 5,
        }),
    );
    round_trips(Refusal::default(), json!({}));
    round_trips(
        Refusal {
            error: Some("not on a branch".to_owned()),
        },
        json!({"error": "not on a branch"}),
    );
}
