use be_wasm_ops::Secrecy;

use super::*;
use crate::Secret;

/// The guests that sent, and those that were given, a frame that said a secret may follow, in the
/// order they first did; none said it holds one.
fn told(host: &HostTest) -> (Vec<String>, Vec<String>) {
    let (mut sent, mut given) = (Vec::new(), Vec::new());
    for secret in host.secrets() {
        assert_eq!(secret.secrecy, Secrecy::Ahead, "{secret:?}");
        let guests = if secret.sent { &mut sent } else { &mut given };
        if !guests.contains(&secret.guest) {
            guests.push(secret.guest);
        }
    }
    (sent, given)
}

/// An app that shows one tells the root, which tells the host, both with nothing typed yet; and
/// the root tells of one of its own, then of the secret typed in it as it hands it to the stack.
#[test]
fn a_masked_field_is_told_as_it_appears_by_the_app_and_the_root() {
    let mut host = HostTest::start(Options {
        secrets: true,
        ..Options::default()
    });
    open_beui_demo(&mut host);
    assert_eq!(told(&host), (vec![], vec![]), "no field is masked yet");
    host.click("#demo.catalog.Inputs");
    host.wait("Tab \"Inputs\"");
    let (sent, given) = told(&host);
    let app = sent.first().expect("the app tells of its field").clone();
    assert_eq!(sent, [app, "root".to_owned()]);
    assert_eq!(given, ["root"]);
    host.click("#demo.catalog.Overlays");
    host.wait("#demo.discard.open");
    host.secrets();
    host.run(&["resize", "1200x700"]);
    assert_eq!(told(&host), (vec![], vec![]), "the field is gone");

    ways_to_an_account(&mut host);
    assert_eq!(told(&host), (vec![], vec![]));
    host.click("#welcome.link");
    host.wait("#account.link");
    assert_eq!(told(&host), (vec!["root".to_owned()], vec![]));
    host.click("#account.link");
    host.type_text("s3cret");
    host.secrets();
    host.key("Enter");
    host.run(&["settle"]);
    let held = |secret: &Secret| secret.sent && secret.secrecy == Secrecy::Held;
    assert_eq!(
        host.secrets().iter().find(|secret| held(secret)),
        Some(&Secret {
            guest: "root".to_owned(),
            sent: true,
            secrecy: Secrecy::Held
        }),
        "the root hands the stack the link"
    );
    host.close();
}
