use super::*;

/// Most of what an edit has the stack's worker do changes nothing its instance is watched for, or
/// only whether all is saved: the block's module takes it, it is kept, sealed and written, each in
/// steps of its own. All the instance is watched for is counted only as the content it makes shows.
#[test]
fn an_edit_has_the_stacks_instance_count_all_it_is_watched_for_once() {
    let directory =
        std::env::temp_dir().join(format!("be-host-stack-counts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the guest's directory is made");
    let block = uuid::Uuid::new_v4();
    let (mut guest, woken) = spawn(directory.clone(), None);
    report(&mut guest, &woken, &format!("apps {COUNTER_APP}"));
    let organization = uuid::Uuid::new_v4();
    report(&mut guest, &woken, &format!("start {organization}"));
    let mut edit = |to: u64| {
        assert_eq!(
            report(&mut guest, &woken, &format!("count {block} 1 {to}")),
            format!("counted {to}")
        );
        let stepped = report(&mut guest, &woken, "stepped");
        let stepped = stepped.strip_prefix("stepped ").expect("it says how often");
        stepped.parse::<u64>().expect("a number")
    };
    edit(1);
    let opened = edit(2);
    let edited = edit(3);
    assert_eq!(
        edited - opened,
        1,
        "an edit, until it is written, has everything counted once"
    );
    let _ = std::fs::remove_dir_all(&directory);
}
