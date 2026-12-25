use super::*;

#[test]
fn a_full_report_of_the_busiest_minute_fits_a_chat() {
    let (mut report, started) = report();
    let long = Steps {
        count: 3,
        longest: ms(12.0),
        cpu: ms(12.0),
        wall: ms(123.4),
        core: Some(7),
        thread: None,
        painted: 4_147_200,
    };
    for at in 0..FRAMES as u32 {
        report.begins();
        report.passed(ms(56.7), ms(12.3));
        for app in [
            "text",
            "workspace",
            "stack",
            "infinite-canvas",
            "chat",
            "map",
        ] {
            report.stepped(app, &long);
        }
        report.framed(&FrameTiming {
            missed: 9,
            moves: at % 2 == 0,
            updated: ms(123.4),
            prepared: ms(12.3),
            presented: ms(12.3),
            ..timing(started + REFRESH * at)
        });
    }
    let text = report.written(started + REFRESH * FRAMES as u32, "");
    assert!(text.len() <= LONGEST, "{} bytes", text.len());
    let table = text.split("ago frames").nth(1).unwrap_or_default();
    let seconds = table.split("\n\n").next().unwrap_or_default().lines();
    assert!(seconds.count() > 45, "most of the minute is in it:\n{text}");
    assert_eq!(
        text.lines()
            .rev()
            .take_while(|line| line.contains(" 9 "))
            .count(),
        WORST
    );
}
