use super::*;

/// An app told its new size and then asked to draw at it, in one step of its spawner's, takes
/// both in together, whatever else its spawner let go of between them.
#[test]
fn what_one_step_of_the_guest_sends_an_instance_takes_one_step_of_its() {
    let mut pump = Pump::new();
    let instance = pump.run(async {
        let module = guest::compile(ECHO.to_vec())
            .await
            .unwrap()
            .expect("the echo guest compiles");
        let instance = guest::Instance::new(Module::Compiled(module), config());
        assert_eq!(
            instance.next().await.unwrap().unwrap(),
            vec![be_wasm_guest_echo::STARTED.to_vec()]
        );
        instance
    });
    pump.server.each_steps(|_, _| {});
    let (instance, waits) = pump.run(async move {
        let waits = instance.next();
        // Its call goes out with this step, so that dropping it below is a step's cancel.
        instance.send(Vec::new()).await.unwrap();
        (instance, waits)
    });
    pump.run(async move {
        for size in [1, 2] {
            instance.send(vec![vec![size]]).detach();
        }
        drop(waits);
        instance.send(vec![vec![3]]).detach();
        instance.send(vec![b"draw".to_vec()]).detach();
        let mut echoed = Vec::new();
        while echoed.len() < 4 {
            echoed.extend(instance.next().await.unwrap().unwrap());
        }
        assert_eq!(echoed, [vec![1], vec![2], vec![3], b"draw".to_vec()]);
        // Kept until the steps are counted.
        std::mem::forget(instance);
    });
    let mut taken = 0;
    pump.server.each_steps(|_, steps| taken += steps.count);
    assert_eq!(taken, 1);
}
