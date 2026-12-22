use super::*;

/// A block stack that stops half a minute or more after it started is said to and started
/// again, and `be BLOCK host` goes on: only one that stops as it started ends it. Here it
/// crashes on a task whose identity is no key, half a minute apart on the root's clock and then
/// at once.
#[test]
fn be_starts_a_crashed_block_stack_again_unless_it_crashed_as_it_started() {
    let device = Device::start();
    let mut task = device.task(Uuid::now_v7(), CounterContent::CONTENT_TYPE);
    task.identity = Password::new(b"no key".to_vec());
    let directory = data_dir();
    let mut hosting = Hosting::start(&task, &directory).expect("be-root starts");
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
        again.starts_with("The block stack stopped and is started again: "),
        "{again}"
    );
    assert!(
        ended.starts_with("The block stack stopped as it started: "),
        "{ended}"
    );
    drop(hosting);
    let _ = std::fs::remove_dir_all(&directory);
}
