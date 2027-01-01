//! Cells as text whose columns are parted by tabs, which every spreadsheet reads and writes.

/// The text of rows of cells. A cell with a tab, a line break or a quote at its start goes in
/// quotes, its own doubled, as every spreadsheet has it.
pub fn cells_to_text(rows: impl IntoIterator<Item = Vec<String>>) -> String {
    let rows = rows.into_iter().map(|row| {
        let cells = row.into_iter().map(quoted);
        cells.collect::<Vec<String>>().join("\t")
    });
    rows.collect::<Vec<String>>().join("\n")
}

fn quoted(text: String) -> String {
    match text.contains(['\t', '\n', '\r']) || text.starts_with('"') {
        true => format!("\"{}\"", text.replace('"', "\"\"")),
        false => text,
    }
}

/// The cells of text from a spreadsheet, or of any text, a line a row. The line break at its end
/// begins no row.
pub fn text_to_cells(text: &str) -> Vec<Vec<String>> {
    let mut rows = vec![vec![String::new()]];
    let mut characters = text.chars().peekable();
    let mut quotes = false;
    let mut begins = true;
    while let Some(character) = characters.next() {
        let row = rows.last_mut().expect("there is always a row");
        let cell = row.last_mut().expect("a row always has a cell");
        match character {
            '"' if quotes => match characters.next_if_eq(&'"') {
                Some(quote) => cell.push(quote),
                None => quotes = false,
            },
            _ if quotes => cell.push(character),
            '"' if begins => quotes = true,
            '\t' => row.push(String::new()),
            '\r' | '\n' => {
                if character == '\r' {
                    characters.next_if_eq(&'\n');
                }
                if characters.peek().is_some() {
                    rows.push(vec![String::new()]);
                }
            }
            _ => cell.push(character),
        }
        begins = !quotes && matches!(character, '\t' | '\r' | '\n');
    }
    rows
}
