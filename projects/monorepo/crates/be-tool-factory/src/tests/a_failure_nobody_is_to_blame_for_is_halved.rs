use super::*;

#[test]
fn a_failure_nobody_is_to_blame_for_is_halved() {
    let mut state = State::default();
    let tasks = vec![1, 2, 3, 4, 5];
    let batch = |tasks: Vec<u64>| state::Batch {
        number: 1,
        pull: 1,
        branch: String::new(),
        base: String::new(),
        built: String::new(),
        tasks,
        approved: None,
        since: 0,
        looked: 0,
    };
    state.batch = Some(batch(tasks.clone()));
    assert_eq!(state.batch_failed(&Default::default()), None);
    assert_eq!(state.search.as_ref().unwrap().next, [1, 2, 3]);
    state.batch = Some(batch(vec![1, 2, 3]));
    assert_eq!(state.batch_failed(&[1, 2, 3].into()), None);
    assert_eq!(state.search.as_ref().unwrap().next, [1, 2]);
    state.batch = Some(batch(vec![2]));
    assert_eq!(state.batch_failed(&Default::default()), Some(2));
}
