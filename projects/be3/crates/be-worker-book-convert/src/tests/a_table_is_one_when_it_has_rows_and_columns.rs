use super::*;

#[test]
fn a_table_is_one_when_it_has_rows_and_columns() {
    let pictured = Made::new()
        .file("OPS/a.png", png(40, 30))
        .chapter(
            "a.xhtml",
            "<table><caption>Of all</caption><thead><tr><th>A</th><th>B|C</th><th/></tr></thead>\
             <tr><td rowspan='2'><p>1</p><p><i>2</i></p></td><td><img src='a.png' alt='A boat'/></td></tr>\
             <tr><td><ul><li>x</li><li><code>y|z</code></li></ul></td></tr>\
             <tr><td colspan='2'>all</td></tr></table>",
        )
        .chapter(
            "b.xhtml",
            "<table><tr><td>a</td></tr><tr><td>b</td></tr></table>\
             <table><tr><td>c</td><td> </td><td><img src='a.png'/></td><td>d</td></tr></table>\
             <table><tr><td><img src='a.png'/></td><td><img src='a.png'/></td></tr>\
             <tr><td><img src='a.png'/></td><td><img src='a.png'/></td></tr></table>",
        );
    let table = chapter(&pictured, 0);
    assert_eq!(
        table.markdown,
        "Of all\n\n| A | B\\|C |\n| --- | --- |\n| 1<br>*2* | A boat |\n|  | x<br>y\\|z |\n| all |  |"
    );
    assert!(table.pictures.is_empty());
    let picture = "![](<OPS/a.png>)";
    assert_eq!(
        chapter(&pictured, 1).markdown,
        [
            "a", "b", "c", picture, "d", picture, picture, picture, picture
        ]
        .join("\n\n")
    );
}
