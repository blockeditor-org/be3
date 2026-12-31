use be_block_client::transfer::{SavedBlock, encode};
use be_block_content::{BlockContent, BlockMetadata};
use be_type_text::{TextBlock, TextContent};
use be_type_workspace::FolderContent;
use uuid::Uuid;

use super::*;

/// A block file of the folder Years, which holds a folder for each of a hundred years with a text
/// named Budget in each.
fn budgets() -> Vec<u8> {
    let saved = |block_type, parent, name: &str| SavedBlock {
        id: Uuid::new_v4(),
        block_type,
        parent,
        metadata: BlockMetadata::named(name),
        references: Vec::new(),
        content: None,
        log: Vec::new(),
    };
    let mut blocks = vec![saved(FolderContent::CONTENT_TYPE, None, "Years")];
    for year in 1926..2026 {
        let folder = blocks.len();
        blocks.push(saved(
            FolderContent::CONTENT_TYPE,
            Some(0),
            &year.to_string(),
        ));
        blocks.push(SavedBlock {
            content: Some(TextContent::new(&TextBlock::of("Rent").root()).encode()),
            ..saved(TextContent::CONTENT_TYPE, Some(folder), "Budget")
        });
    }
    for folder in 0..blocks.len() {
        if blocks[folder].block_type != FolderContent::CONTENT_TYPE {
            continue;
        }
        let mut listed = FolderContent::default();
        for child in blocks.iter().filter(|block| block.parent == Some(folder)) {
            listed.apply(&listed.root().add(child.id));
        }
        blocks[folder].references = listed.references();
        blocks[folder].content = Some(listed.encode());
    }
    encode(blocks)
}

/// The picker finds one Budget of a hundred by its folder's name, and goes into the folder, where
/// it makes a text: from Ctrl+K on the desktop, and from Add in a phone's switcher.
#[test]
fn one_of_a_hundred_files_of_a_name_is_found_by_its_folder_and_another_made_beside_it() {
    let file = std::env::temp_dir().join(format!("be3-budgets-{}.block", std::process::id()));
    std::fs::write(&file, budgets()).expect("the test writes the file it imports");
    for phone in [false, true] {
        let size = if phone {
            "on_a_phone"
        } else {
            "on_the_desktop"
        };
        let mut host = HostTest::start(Options::default());
        if phone {
            host.become_a_phone("390x844");
        }
        open_add_to_my_files(&mut host);
        host.wait("#picker.new.import");
        slide(&mut host, phone);
        host.run(&["upload", &file.to_string_lossy(), "#picker.new.import"]);
        host.wait("TreeItem \"Years\"");
        slide(&mut host, phone);
        host.gone("#picker.search");
        open_add_to_my_files(&mut host);
        choose_type(&mut host, "Text");
        host.wait("Pane \"Text\"");

        go_to(&mut host, phone);
        host.type_text("budget 1987");
        host.wait("ListBoxOption \"Budget, My files / Years / 1987\"");
        host.run(&["settle"]);
        assert_eq!(
            host.count("ListBoxOption \"Budget, "),
            1,
            "the others lie elsewhere"
        );
        host.snapshot(&format!(
            "one_of_a_hundred_files_is_found_by_its_folder_{size}"
        ));
        host.click("ListBoxOption \"Budget, My files / Years / 1987\"");
        host.gone("#picker.search");
        host.wait("MultilineTextInput value=\"Rent\"");
        slide(&mut host, phone);
        host.wait("MultilineTextInput value=\"Rent\" focused");

        go_to(&mut host, phone);
        host.wait("Heading \"New in 1987\"");
        host.click("#picker.out");
        host.wait("Heading \"Years\"");
        host.pause(600);
        host.click("ListBoxOption \"70 more…\"");
        host.click("ListBoxOption \"1961\"");
        host.wait("Heading \"New in 1961\"");
        host.pause(600);
        host.wait("ListBoxOption \"Budget\"");
        host.run(&["settle"]);
        host.snapshot(&format!("a_folder_gone_into_in_the_picker_{size}"));
        choose_type(&mut host, "Text");

        go_to(&mut host, phone);
        host.type_text("text 1961");
        host.wait("ListBoxOption \"Text, My files / Years / 1961\"");
        if phone {
            // Every one says it, and the one chosen is one more document of the tab shown.
            host.key("ctrl+a");
            host.type_text("rent");
            host.wait("ListBoxOption \"Budget, Rent\" selected");
            host.run(&["settle"]);
            host.snapshot("files_found_by_their_words_on_a_phone");
            host.key("enter");
            host.gone("#picker.search");
            host.wait("MultilineTextInput value=\"Rent\"");
            slide(&mut host, phone);
            host.run(&["tap", "#dock.switch"]);
            host.wait("This tab");
            assert_eq!(host.count("Other tabs"), 0, "it has no tab of its own");
        }
        host.close();
    }
    let _ = std::fs::remove_file(&file);
}

/// Lets a phone's sheet slide in or out, which takes time.
fn slide(host: &mut HostTest, phone: bool) {
    if phone {
        host.pause(600);
    }
}

/// Asks where to go: by Ctrl+K, or on a phone by Add to this tab in the switcher.
fn go_to(host: &mut HostTest, phone: bool) {
    host.run(&["settle"]);
    if phone {
        host.run(&["tap", "#dock.switch"]);
        host.pause(600);
        host.run(&["tap", "#dock.switcher.add"]);
        host.pause(600);
    } else {
        host.key("ctrl+k");
    }
    host.wait("#picker.search");
}
