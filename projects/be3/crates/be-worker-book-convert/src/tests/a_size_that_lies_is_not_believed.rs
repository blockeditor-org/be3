use super::*;

#[test]
fn a_size_that_lies_is_not_believed() {
    // The picture says it is 60000 pixels wide and high.
    let mut large = png(40, 30);
    large[16..24].copy_from_slice(&[0, 0, 0xea, 0x60, 0, 0, 0xea, 0x60]);
    let made = Made::new()
        .chapter("a.xhtml", "<p>a <img src='a.png' alt='b'/></p>")
        .file("OPS/a.png", large);
    assert_eq!(chapter(&made, 0).markdown, "a b");
    let picture = |data: Vec<u8>| {
        let path = "OPS/a.png".to_owned();
        run(
            data,
            Task::Picture {
                path,
                largest: (9, 9),
            },
        )
    };
    let unreadable = Unconverted::Failed("This picture can't be read.".to_owned());
    assert_eq!(picture(made.zip()).unwrap_err(), unreadable);

    // The directory says that each file is almost 4 GB.
    let mut zip = made.zip();
    let entries: Vec<usize> = (0..zip.len() - 4)
        .filter(|at| zip[*at..].starts_with(b"PK\x01\x02"))
        .collect();
    for at in entries {
        zip[at + 24..at + 28].copy_from_slice(&0xffff_fff0_u32.to_le_bytes());
    }
    let Ok(Converted::Opened(opened)) = run(zip.clone(), Task::Open) else {
        panic!("it opens");
    };
    assert_eq!(opened.chapters, [16 << 20]);
    assert!(matches!(
        run(zip, Task::Chapter(0)),
        Ok(Converted::Chapter(chapter)) if chapter.markdown == "a b"
    ));

    // A table of a few bytes has no more columns than are read.
    let table = "<table><tr><td colspan='4000000000' rowspan='4000000000'>a</td><td>b</td></tr>\
        <tr><td>c</td><td>d</td></tr></table>";
    assert_eq!(
        markdown(table),
        "| a | b |  |\n| --- | --- | --- |\n|  | c | d |"
    );
}
