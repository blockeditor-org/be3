use super::*;

#[test]
fn a_picture_is_a_block_of_its_own_and_a_small_one_its_description() {
    let body = "<p>a <img src='a%20(1).png' alt='A [boat]'/> b</p>\
        <div><img src='a%20(1).png'/><img src='a%20(1).png'/>\n<img src='a%20(1).png'/></div>\
        <ul><li>c<img src='a%20(1).png'/></li></ul>\
        <svg viewBox='0 0 1 1'><image xlink:href='a%20(1).png' width='1' height='1'/></svg>\
        <p>d <img src='small.png' alt='and'/> e <img src='gone.png' alt='no more'/>\
        <img src='small.png'/><img src='https://a.b/c.png' alt='elsewhere'/></p>";
    let made = Made::new()
        .file("OPS/a (1).png", png(40, 30))
        .file("OPS/small.png", png(20, 12))
        .chapter("a.xhtml", body);
    let chapter = chapter(&made, 0);
    let picture = "![](<OPS/a (1).png>)";
    let blocks = [
        "a",
        "![A \\[boat\\]](<OPS/a (1).png>)",
        "b",
        picture,
        picture,
        picture,
        &format!("- c\n\n  {picture}"),
        picture,
        "d and e no moreelsewhere",
    ];
    assert_eq!(chapter.markdown, blocks.join("\n\n"));
    let shown = Shown {
        path: "OPS/a (1).png".to_owned(),
        size: (40, 30),
    };
    assert_eq!(chapter.pictures, vec![shown; 6]);
    let texts: Vec<u32> = chapter.blocks.iter().map(|block| block.text).collect();
    assert_eq!(texts, [0, 1, 2, 3, 4, 5, 6, 8, 9]);
}
