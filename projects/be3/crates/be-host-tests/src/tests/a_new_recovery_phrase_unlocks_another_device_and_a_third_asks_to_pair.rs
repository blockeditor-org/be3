use super::*;

const CHECK: &str = "Heading \"Enter three recovery words\"";
const PAIRING: &str = "AlertDialog \"Add a device\"";

/// A new recovery phrase, asked for from the host menu, shows its twelve words and asks for
/// three of them back: wrong, it says so and stays; right, it goes. A new device unlocks with
/// that phrase, pasted as it was shown. A third shows a code and the first device asks whether to pair it;
/// Ignore puts the request aside, and it is asked about no more.
#[test]
fn a_new_recovery_phrase_unlocks_another_device_and_a_third_asks_to_pair() {
    let server = server();
    let dev = server.account("Dev");
    let mut laptop = HostTest::device(&dev);
    laptop.run(&["settle"]);
    files_does(&mut laptop, "host-menu");
    laptop.click("#host.menu.recovery-phrase");
    laptop.wait("#recovery.written");
    let tree = laptop.tree();
    let words = recovery_words(&tree);
    assert_eq!(words.len(), 12, "twelve words show: {words:?}");

    // Copied, it is the words alone.
    laptop.click("#recovery.copy");
    let copied = laptop.run(&["clipboard"]);
    assert!(copied.contains(&words.join(" ")), "it copied {copied:?}");

    laptop.click("#recovery.written");
    laptop.wait(CHECK);
    let positions: Vec<usize> = laptop
        .tree()
        .lines()
        .filter_map(|line| {
            let (_, value) = line.split_once("TextInput \"Word ")?;
            value.split('"').next()?.parse().ok()
        })
        .collect();
    assert_eq!(positions.len(), 3, "it asks for three words: {positions:?}");

    // Wrong words leave it asking, and it says which they are.
    let type_words = |laptop: &mut HostTest, words: &[&str]| {
        for (position, word) in positions.iter().zip(words) {
            laptop.click(&format!("TextInput \"Word {position}\""));
            laptop.key("ctrl+a");
            laptop.type_text(word);
        }
    };
    type_words(&mut laptop, &["wrong", "words", "typed"]);
    laptop.click("#recovery.done");
    laptop.wait("aren’t right.");
    laptop.wait(CHECK);

    // The right ones save it.
    let right: Vec<&str> = positions
        .iter()
        .map(|position| words[position - 1].as_str())
        .collect();
    type_words(&mut laptop, &right);
    laptop.click("#recovery.done");
    laptop.gone(CHECK);
    laptop.wait(crate::FILE_TREE);

    // A new device unlocks with the phrase.
    let mut phone = HostTest::device_until(&dev, crate::SHOW_A_CODE);
    phone.wait("Heading \"Unlock your files\"");
    phone.snapshot("a_new_device_asks_to_be_unlocked");
    phone.click("#unlock.words");
    // As a person who wrote it down with its numbers has it.
    let numbered: Vec<String> = (1..)
        .zip(&words)
        .map(|(place, word)| format!("{place}. {word}"))
        .collect();
    phone.run(&["clipboard", &numbered.join(" ")]);
    phone.key("ctrl+v");
    phone.click("#unlock.unlock");
    phone.wait(crate::FILE_TREE);
    phone.close();

    // A third shows a code, and the laptop asks whether to pair it.
    let mut tablet = HostTest::device_until(&dev, crate::SHOW_A_CODE);
    tablet.click(crate::SHOW_A_CODE);
    tablet.wait("#unlock.code");
    laptop.wait(PAIRING);
    laptop.crop(PAIRING);
    laptop.snapshot("a_device_asks_to_pair_another");
    laptop.key("Escape");
    laptop.gone(PAIRING);
    laptop.pause(2000);
    laptop.gone(PAIRING);
    tablet.close();
    laptop.close();
}
