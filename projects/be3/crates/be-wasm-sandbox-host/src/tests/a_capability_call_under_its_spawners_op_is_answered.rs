use be_wasm_ops::FrameHead;

use super::*;

#[test]
fn a_capability_call_under_its_spawners_op_is_answered() {
    let mut pump = Pump::new();
    let answered = pump.run(async {
        let instance = guest::Instance::new(
            capabilities(),
            Config {
                grants: vec![api::Grant::Timers],
                ..app_config()
            },
        );
        // An op the spawner starts, as a root starts an editor's: the guest's sleep is started
        // under it, an op its host's connection never saw.
        let op = 7;
        instance
            .send(vec![
                FrameHead::Start {
                    op,
                    parent: None,
                    method: be_wasm_capabilities_testing::SLEEP_UNDER,
                    standing: false,
                }
                .frame(&[]),
            ])
            .await
            .unwrap();
        loop {
            let frames = instance.next().await.unwrap().expect("the guest runs");
            for frame in frames {
                if let Ok((FrameHead::Complete { op: done, error }, answer)) =
                    FrameHead::split(&frame)
                    && done == op
                {
                    return match error {
                        None => Ok(be_wasm_ops::decode::<String>(answer)),
                        Some(error) => Err(error),
                    };
                }
            }
        }
    });
    assert_eq!(
        answered,
        Ok(Some("Ok(())".to_owned())),
        "the sleep was answered, not ended at once for a parent its host never saw"
    );
}
