use super::fleet::{Carries::Next, Step::*, *};

/// A device started from what it kept sends an edit, which the server orders, and crashes before
/// it wrote anything on its own account. The next edit typed as it starts again has a number of
/// its own, though the crash took the first's: the run it numbers them in is written ahead.
#[test]
fn each_edit_counts_once_where_a_device_crashes_before_it_wrote_what_it_sent() {
    let connects = [Start(0), Away(0, false), Settle, Add(0), Settle];
    let mut steps = vec![Add(0), Settle, Stop(0)];
    for _ in 0..3 {
        steps.extend(connects);
        steps.push(Crash(0));
    }
    if let Err(why) = run(&steps) {
        panic!("{why}");
    }

    // One made offline and written, which goes as the device connects: that the server may hold it
    // is written before it does, wherever in the answers the crash is, so a start offline does not
    // number it as its own.
    let away = [Away(0, true), Add(0), Settle, Stop(0), Start(0), Settle];
    let [up, down] = writes(&away, 0);
    for (up, down) in (0..=up)
        .map(|up| (up, down))
        .chain((0..down).map(|down| (up, down)))
    {
        let mut steps = away.to_vec();
        steps.extend([
            Carries(0, Next(up), Next(down)),
            Away(0, false),
            Settle,
            Crash(0),
            Away(0, true),
            Start(0),
            Settle,
            Add(0),
            Settle,
            Tell(0, Told::Seal),
            Settle,
            Add(1),
            Tell(1, Told::Seal),
            Settle,
        ]);
        if let Err(why) = run(&steps) {
            panic!("its network carried {up} and {down}:\n{why}");
        }
    }
}
