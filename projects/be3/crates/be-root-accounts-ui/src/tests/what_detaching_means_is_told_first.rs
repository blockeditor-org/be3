use super::*;

/// Before anything is done the page says what detaching means, how much there is and whether there is
/// room for it, and names what stays with the account.
#[test]
fn what_detaching_means_is_told_first() {
    let leaves = Leaves {
        files: 254,
        bytes: 108_000_000,
        others: vec![
            OthersRow {
                name: Some("Holiday".to_owned()),
                by: SharedBy::Contact("Robin".to_owned()),
            },
            OthersRow {
                name: Some("Club minutes".to_owned()),
                by: SharedBy::Someone,
            },
        ],
        kept_private: 2,
        companies: vec!["Lovelace Ltd".to_owned()],
    };
    let page = detach_page(Detaching::Asks(leaves), 64_000_000);
    paintings_of("what_detaching_means_is_told_first", page);
}
