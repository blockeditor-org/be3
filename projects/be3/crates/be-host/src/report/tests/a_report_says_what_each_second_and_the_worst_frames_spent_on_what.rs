use super::*;

#[test]
fn a_report_says_what_each_second_and_the_worst_frames_spent_on_what() {
    let (mut report, started) = report();
    let touch = |phase| Input::Touch {
        id: TouchId {
            device: 0,
            finger: 1,
        },
        phase,
        pos: beui::pos2(10.0, 10.0),
        force: None,
    };
    let steps = |wall, cpu, core| Steps {
        count: 1,
        longest: ms(cpu),
        cpu: ms(cpu),
        wall: ms(wall),
        core: Some(core),
        thread: None,
        painted: 0,
    };
    // A finger lands, and the frame that hears it is on time.
    report.heard(&touch(TouchPhase::Start), Some(started + ms(97.0)));
    report.begins();
    report.passed(ms(2.5), ms(1.0));
    report.root_ran(ms(1.2), Some(6));
    report.stepped("text", &steps(0.9, 0.8, 4));
    report.framed(&timing(started + ms(100.0)));
    // While it is down one waits long on an app whose thread the system gave little of a slow
    // core, and the block stack syncs.
    report.begins();
    report.passed(ms(21.5), ms(20.0));
    report.root_ran(ms(1.4), Some(6));
    let strip = Steps {
        painted: 239_500,
        ..steps(19.5, 4.0, 0)
    };
    report.stepped("text", &strip);
    report.stepped("stack", &steps(6.0, 1.0, 1));
    report.disk(be_wasm_host::Disk {
        writes: 3,
        longest_write: ms(0.2),
        syncs: 1,
        longest_sync: ms(4.4),
    });
    report.framed(&FrameTiming {
        updated: ms(24.0),
        missed: 2,
        moves: true,
        ..timing(started + ms(125.0))
    });
    // Let go of, it flings on in the next second.
    report.heard(&touch(TouchPhase::End), Some(started + ms(1_199.0)));
    // It waits for an app's picture that comes too late for it.
    report.begins();
    report.went_without(true);
    report.framed(&timing(started + ms(1_200.0)));
    report.begins();
    report.framed(&FrameTiming {
        moves: true,
        ..timing(started + ms(1_208.0))
    });
    let text = report.written(started + ms(2_100.0), "a phone\n");
    let (head, tables) = text.split_once("\nEach second").expect("the seconds");
    assert!(head.starts_with("be-host performance report\na phone\napps: A=text, B=stack\n"));
    assert_eq!(
        tables,
        " with frames, median/longest
ago frames:causes miss told heard begun input root rootcpu wait host draw present all
2 1:h1 0 0.5/0.5 0.4/0.4 0.2/0.2 3.0/3.0 1.5/1.5 1.2/1.2 1.0/1.0 1.5/1.5 1.0/1.0 2.0/2.0 8.1/8.1 A1 0.9/0.9
1 1:h1 2 0.5/0.5 0.4/0.4 0.2/0.2 0 1.5/1.5 1.4/1.4 20/20 2.5/2.5 1.0/1.0 2.0/2.0 28/28 A1 20/20 B1 6.0/6.0 w3 0.2 s1 4.4
0 2:h1m1 0+1 0.5/0.5 0.4/0.4 0.2/0.2 1.0/1.0 0 0 0 4.0/4.0 1.0/1.0 2.0/2.0 8.1/8.1

Worst frames, seconds ago, cause, refreshes missed before
ago c miss told heard begun input root rootcpu wait host draw present all
1.98 h 2 0.5 0.4 0.2 0 1.5 1.4@6 20 2.5 1.0 2.0 28 A1 20/4.0@0 240k B1 6.0/1.0@1 w3 0.2 s1 4.4
0.90 h 0+ 0.5 0.4 0.2 1.0 0 0 0 4.0 1.0 2.0 8.1
2.00 h 0 0.5 0.4 0.2 3.0 1.5 1.2@6 1.0 1.5 1.0 2.0 8.1 A1 0.9/0.8@4
0.89 m 0 0.5 0.4 0.2 0 0 0 0 4.0 1.0 2.0 8.1
"
    );
}
