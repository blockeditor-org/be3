use super::*;

/// The most steps an edit takes until it is written, on average.
const MOST: u64 = 10;

/// An edit goes to its block's module and is kept, sealed and written, each
/// in steps of the stack's instance. The whole instance runs in each, so they are kept few.
#[test]
fn an_edit_takes_the_stacks_instance_few_steps() {
    let directory =
        std::env::temp_dir().join(format!("be-host-stack-steps-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the guest's directory is made");
    let block = uuid::Uuid::new_v4();
    let (mut guest, woken) = spawn(directory.clone(), None);
    report(&mut guest, &woken, &format!("apps {COUNTER_APP}"));
    let organization = uuid::Uuid::new_v4();
    report(&mut guest, &woken, &format!("start {organization}"));
    let mut edited = |edits: std::ops::RangeInclusive<u64>| {
        for to in edits {
            assert_eq!(
                report(&mut guest, &woken, &format!("count {block} 1 {to}")),
                format!("counted {to}")
            );
        }
        let steps = report(&mut guest, &woken, "steps");
        let steps = steps.strip_prefix("steps ").expect("it says how many");
        steps.parse::<u64>().expect("a number")
    };
    // The first makes the block and starts its module.
    let opened = edited(1..=2);
    let steps = edited(3..=7) - opened;
    assert!(steps <= 5 * MOST, "5 edits took {steps} steps");
    let _ = std::fs::remove_dir_all(&directory);
}
