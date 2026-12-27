use be_wasm_capabilities_host::NEXT_BYTES;

use super::*;

/// All an instance sent is one frame to the guest that asks for it, and a frame that crosses to a
/// guest may only be so long.
#[test]
fn a_next_leaves_what_is_too_long_for_one_answer_for_the_one_after() {
    let mut pump = Pump::new();
    let instance = pump.run(async {
        let module = guest::compile(ECHO.to_vec())
            .await
            .unwrap()
            .expect("the echo guest compiles");
        let instance = guest::Instance::new(Module::Compiled(module), config());
        let started = instance.next().await.unwrap();
        assert_eq!(
            started,
            Ok(Frames(vec![be_wasm_guest_echo::STARTED.to_vec()]))
        );
        instance
    });
    let lengths = [NEXT_BYTES + 1, NEXT_BYTES / 2, NEXT_BYTES / 2, 1];
    let served = pump.server.instances.values_mut().next();
    served.expect("the echo runs").received = lengths.map(|length| vec![0; length]).to_vec();
    let answers = pump.run(async move {
        let mut answers = Vec::new();
        for _ in 0..3 {
            let frames = instance.next().await.unwrap().unwrap().0;
            answers.push(frames.iter().map(Vec::len).collect::<Vec<_>>());
        }
        answers
    });
    let [longest, half, other, last] = lengths;
    assert_eq!(answers, [vec![longest], vec![half, other], vec![last]]);
}
