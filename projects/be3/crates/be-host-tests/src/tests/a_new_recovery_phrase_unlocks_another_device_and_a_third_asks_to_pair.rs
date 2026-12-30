use super::*;

const CHECK: &str = "Heading \"Check that you saved them\"";
const WRONG: &str =
    "Label value=\"Those words do not match the phrase. Check them and try again.\"";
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
    laptop.wait(CHECK);
    let tree = laptop.tree();
    let shown = tree
        .lines()
        .find_map(|line| {
            let (_, value) = line.split_once("value=\"1. ")?;
            Some(format!("1. {}", value.split('"').next()?))
        })
        .expect("the phrase shows")
        .replace("\\n", " ");
    let words: Vec<String> = shown
        .split_whitespace()
        .filter(|word| !word.ends_with('.'))
        .map(str::to_owned)
        .collect();
    assert_eq!(words.len(), 12, "twelve words show: {words:?}");
    let positions: Vec<usize> = tree
        .lines()
        .filter_map(|line| {
            let (_, value) = line.split_once("Label value=\"Word ")?;
            value.split('"').next()?.parse().ok()
        })
        .collect();
    assert_eq!(positions.len(), 3, "it asks for three words: {positions:?}");

    // Copied, it is the words alone.
    laptop.click("#recovery.copy");
    let copied = laptop.run(&["clipboard"]);
    assert!(copied.contains(&words.join(" ")), "it copied {copied:?}");

    // Wrong words leave it asking.
    let type_words = |laptop: &mut HostTest, words: &[&str]| {
        for (position, word) in positions.iter().zip(words) {
            laptop.click(&format!("TextInput \"Word {position}\""));
            laptop.type_text(word);
        }
    };
    type_words(&mut laptop, &["wrong", "words", "typed"]);
    laptop.click("Button \"I saved them\"");
    laptop.wait(WRONG);
    laptop.wait(CHECK);
    // The phrase and the words it asks for are new each time: only what it says is painted.
    laptop.crop(WRONG);
    laptop.snapshot("a_new_recovery_phrase_says_the_words_typed_do_not_match");

    // The right ones save it.
    let right: Vec<&str> = positions
        .iter()
        .map(|position| words[position - 1].as_str())
        .collect();
    type_words(&mut laptop, &right);
    laptop.click("Button \"I saved them\"");
    laptop.gone(CHECK);
    laptop.wait(crate::FILE_TREE);

    // A new device unlocks with the phrase.
    let mut phone = HostTest::device_until(&dev, crate::SHOW_A_CODE);
    phone.wait("Heading \"Unlock Dev\"");
    phone.snapshot("a_new_device_asks_to_be_unlocked");
    phone.click("TextInput \"Recovery phrase\"");
    // As it was shown, with its numbers.
    phone.run(&["clipboard", &shown]);
    phone.key("ctrl+v");
    phone.click("Button \"Unlock\"");
    phone.wait(crate::FILE_TREE);
    phone.close();

    // A third shows a code, and the laptop asks whether to pair it.
    let mut tablet = HostTest::device_until(&dev, crate::SHOW_A_CODE);
    tablet.click(crate::SHOW_A_CODE);
    tablet.wait("Type this code on the other device:");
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
