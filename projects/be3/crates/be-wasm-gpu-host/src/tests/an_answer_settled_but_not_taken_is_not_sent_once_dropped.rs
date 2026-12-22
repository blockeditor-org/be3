use super::web::*;
use super::*;

#[test]
fn an_answer_settled_but_not_taken_is_not_sent_once_dropped() {
    let mut gpu = gpu();
    let instance = gpu.get_gpu();
    // An adapter is answered at once, and waits for the next poll to be taken.
    let dropped = gpu.request_adapter(instance, None);
    let kept = gpu.request_adapter(instance, None);
    let settled =
        gpu.poll(false, &[dropped]);
    let tickets: Vec<u32> = settled.iter().map(|settled| settled.ticket).collect();
    assert_eq!(tickets, vec![kept]);
}
