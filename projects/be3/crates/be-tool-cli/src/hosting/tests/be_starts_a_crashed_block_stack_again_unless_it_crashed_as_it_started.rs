use super::*;

/// A block stack that stops half a minute or more after it started is said to and started
/// again, and `be BLOCK host` goes on: only one that stops as it started ends it. Here it
/// crashes on a task whose identity is no key, half a minute apart on the root's clock and then
/// at once. As it ends, it says what the stack held when it crashed may be lost, which `be`
/// exits with.
#[test]
fn be_starts_a_crashed_block_stack_again_unless_it_crashed_as_it_started() {
    let device = Device::start();
    let mut task = device.task(Uuid::now_v7(), CounterContent::CONTENT_TYPE);
    task.identity = Password::new(b"no key".to_vec());
    let directory = data_dir();
    let mut hosting = Hosting::start(&task, Vec::new(), &directory).expect("be-root starts");
    let mut now = Instant::now();
    let mut said = Vec::new();
    while !matches!(said.last(), Some(TaskSaid::Failed(_))) {
        if said.is_empty() {
            now += Duration::from_secs(31);
        }
        let next = hosting.frame(now).expect("be-root runs");
        said.extend(hosting.root.take_task_said());
        if next.is_none_or(|next| next > now) && !matches!(said.last(), Some(TaskSaid::Failed(_))) {
            hosting.woken.recv().expect("it holds a sender itself");
        }
    }
    let [TaskSaid::Told(again), TaskSaid::Failed(ended)] = &said[..] else {
        panic!("it said {said:?}");
    };
    assert!(
        again.starts_with("The block stack stopped, so the last changes may be lost, "),
        "{again}"
    );
    assert!(
        ended.starts_with("The block stack stopped as it started: "),
        "{ended}"
    );
    hosting.root.end_task();
    let ended = loop {
        now += Duration::from_millis(16);
        hosting.frame(now).expect("be-root runs");
        let said = hosting.root.take_task_said();
        if let Some(TaskSaid::Ended(ended)) = said.last() {
            break ended.clone();
        }
    };
    let lost = ended.expect_err("changes may be lost");
    assert!(
        lost.starts_with("changes made before the block stack stopped may be lost: "),
        "{lost}"
    );
    drop(hosting);
    let _ = std::fs::remove_dir_all(&directory);
}
