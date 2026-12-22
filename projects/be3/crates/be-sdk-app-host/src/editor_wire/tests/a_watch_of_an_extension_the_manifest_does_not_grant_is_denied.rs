use be_sdk_api::PowerAction;
use be_sdk_api::PowerWatch;
use be_sdk_api::RoleWatch;
use be_sdk_api::Watched;
use be_sdk_api::desktop::power::guest as power;
use be_sdk_api::ops::OpError;

use super::*;

type Answer = Rc<RefCell<Option<Result<(), OpError>>>>;

fn watched<W: Watched>(holding: &Holding) -> Answer {
    let answer = Answer::default();
    let told = Rc::clone(&answer);
    holding.under(|| {
        let watch = W::open();
        spawn(async move {
            *told.borrow_mut() = Some(watch.next().await.map(drop));
        });
    });
    answer
}

#[test]
fn a_watch_of_an_extension_the_manifest_does_not_grant_is_denied() {
    let mut holding = Holding::new();
    let power = watched::<PowerWatch>(&holding);
    let administrator = watched::<RoleWatch>(&holding);
    holding.under(|| power::request(PowerAction::PowerOff).detach());
    holding.exchange();
    assert!(
        matches!(*power.borrow(), Some(Err(_))),
        "an app that names no extension may not watch one"
    );
    assert!(
        matches!(holding.heard.as_slice(), [EditorHeard::Watch(open, _)] if *open == RoleWatch::OPEN),
        "the account's watches are core, and the call is dropped: {:?}",
        holding.heard
    );
    assert_eq!(*administrator.borrow(), None, "it waits for the value");

    let mut holding = Holding::granted(&["be3:desktop"], |_| true);
    let power = watched::<PowerWatch>(&holding);
    holding.under(|| power::request(PowerAction::PowerOff).detach());
    holding.exchange();
    assert_eq!(*power.borrow(), None, "a granted watch waits for the value");
    assert!(matches!(
        holding.heard.as_slice(),
        [EditorHeard::Watch(open, _), EditorHeard::Published(_)] if *open == PowerWatch::OPEN
    ));

    let mut holding = Holding::granted(&["be3:desktop"], |_| false);
    let power = watched::<PowerWatch>(&holding);
    holding.exchange();
    assert!(
        matches!(*power.borrow(), Some(Err(_))),
        "a host that does not offer an extension's interface refuses it even where it is granted"
    );
}
