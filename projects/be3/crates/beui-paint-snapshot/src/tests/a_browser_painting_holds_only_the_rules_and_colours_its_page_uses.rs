use crate::BrowserSnapshot;

const USED: &str = "\
.root { color: var(--v-ink); --v-ink: #000; }
.root :is(input, button) { font: inherit; }
.root > [data-open]::before, .gone { content: \"x\"; }
.root :is([data-shut], :empty) { margin: 0; }
.root [title^=\"a\"] { margin: 0; }
@media (prefers-color-scheme: dark) { .root:not([data-scheme=light]) { --v-ink: #fff; } }
.root[data-scheme=dark] { --v-ink: #fff; }
@supports (display: grid) { .root { display: grid; } }
@property --size { syntax: \"<length>\"; inherits: false; }
.blink { animation: blink 1s; }
@keyframes blink { 50% { opacity: 0; } }
@font-face { font-family: Inter; src: url(\"/Inter.ttf\"); }
";

#[test]
fn a_browser_painting_holds_only_the_rules_and_colours_its_page_uses() {
    let unused = [
        ".gone { color: var(--v-gone); }",
        ".root .gone { margin: 0; }",
        ".root dialog { margin: 0; }",
        ".root[data-scheme=light] { --v-ink: #000; }",
        "#gone, .root [data-gone] { margin: 0; }",
        "@media (pointer: coarse) { .gone { margin: 0; } }",
        "@supports (display: grid) { .gone { margin: 0; } .root { --v-gone: #111; } }",
        ".root { --v-gone: #111; }",
        "@keyframes vanish { 50% { opacity: 0; } }",
        "@font-face { font-family: Gone; src: url(\"/Gone.ttf\"); }",
    ];
    assert_eq!(page(&format!("{}\n{USED}", unused.join("\n"))), page(USED));
    let held = page(USED).document;
    for rule in USED.lines() {
        assert!(
            held.concat().contains(rule),
            "the painting lost {rule}: {held:#?}"
        );
    }
    let recoloured = page(&USED.replace("#000", "#123"));
    assert_ne!(recoloured, page(USED));
}

fn page(css: &str) -> BrowserSnapshot {
    BrowserSnapshot::new(
        [10, 10],
        &format!(
            "<!doctype html><html><head><style>{css}</style></head><body><div class=\"big root\" data-scheme=\"dark\" style=\"font: 14px Inter;\"><button data-open title=\"a > b\">gone</button><i class=\"blink\"></i></div></body></html>"
        ),
    )
}
