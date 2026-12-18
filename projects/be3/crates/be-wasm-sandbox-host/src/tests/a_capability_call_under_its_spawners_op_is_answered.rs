use be_wasm_ops::Frame;

use super::*;

#[test]
fn a_capability_call_under_its_spawners_op_is_answered() {
    let mut pump = Pump::granting(Capabilities::default());
    let answered = pump.run(async {
        let instance = guest::sandbox::Instance::new(
            capabilities_app(),
            Config {
                grants: vec![api::Grant::Timers],
                ..app_config()
            },
        );
        // An op the spawner starts, as a root starts an editor's: the guest's sleep is started
        // under it, an op its host's connection never saw.
        let op = 7;
        instance
            .send(vec![be_wasm_ops::encode_frame(&Frame::Start {
                op,
                parent: None,
                method: be_wasm_capabilities_testing::SLEEP_UNDER,
                standing: false,
                args: Vec::new(),
            })])
            .await
            .unwrap();
        loop {
            let frames = instance.next().await.unwrap().expect("the guest runs");
            for frame in frames {
                if let Ok(Frame::Complete { op: done, outcome }) =
                    be_wasm_ops::decode_frame::<Frame>(&frame)
                    && done == op
                {
                    return outcome;
                }
            }
        }
    });
    let be_wasm_ops::Outcome::Ok(bytes) = answered else {
        panic!("the spawner's call failed: {answered:?}");
    };
    assert_eq!(
        postcard::from_bytes::<String>(&bytes).unwrap(),
        "Ok(())",
        "the sleep was answered, not ended at once for a parent its host never saw"
    );
}
