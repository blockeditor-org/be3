use be_wasm_stack_api::CoreCommand;
use be_wasm_stack_api::CoreSecret;
use be_wasm_stack_api::SecretCommand;
use be_wasm_stack_api::stack::embed as stack;

use super::*;

/// The stack's instance makes the secret a root asks for (`make-secret`) and hands it over as
/// the answer, never in `core`, which shows only how many words a recovery phrase has; once the
/// phrase is let go of, it cannot be had again, and a secret that cannot be made is answered
/// with none at once: the link of an invitation it does not list, or a contact link while no
/// stack runs.
#[test]
fn the_stacks_instance_hands_a_secret_over_once_and_lets_go_of_it() {
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-secrets-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the guest's directory is made");
    let mut served = Served::new(directory.clone());

    let core = stack::core(&mut served.connection, 0);
    let first = served.answer(core);
    let asked = stack::make_secret(&mut served.connection, SecretCommand::RecoveryPhrase);
    assert!(
        served.answer(asked).is_none(),
        "no recovery phrase is being written down yet"
    );

    let asked = stack::ask_core(&mut served.connection, CoreCommand::NewRecoveryPhrase);
    served.answer(asked);
    let core = stack::core(&mut served.connection, first.generation);
    let writing = served.answer(core);
    assert!(
        writing.recovery.replacing,
        "a new phrase is being written down"
    );
    let asked = stack::make_secret(&mut served.connection, SecretCommand::RecoveryPhrase);
    let Some(CoreSecret::Phrase(phrase)) = served.answer(asked) else {
        panic!("the phrase is handed over");
    };
    let words = phrase
        .as_str()
        .expect("the phrase is text")
        .split(' ')
        .count();
    assert_eq!(
        u32::try_from(words).expect("a phrase has few words"),
        writing.recovery.words,
        "the view counts the words it does not show"
    );

    let asked = stack::ask_core(&mut served.connection, CoreCommand::CancelRecovery);
    served.answer(asked);
    let core = stack::core(&mut served.connection, writing.generation);
    let cancelled = served.answer(core);
    assert_eq!(cancelled.recovery.words, 0, "the phrase is let go of");
    let asked = stack::make_secret(&mut served.connection, SecretCommand::RecoveryPhrase);
    assert!(
        served.answer(asked).is_none(),
        "a phrase let go of cannot be had again"
    );

    let asked = stack::make_secret(
        &mut served.connection,
        SecretCommand::InvitationLink([9; 16]),
    );
    assert!(
        served.answer(asked).is_none(),
        "an invitation it does not list has no link"
    );
    let asked = stack::make_secret(&mut served.connection, SecretCommand::ContactLink);
    assert!(
        served.answer(asked).is_none(),
        "no stack runs to make a contact link"
    );
    drop(served);
    let _ = std::fs::remove_dir_all(&directory);
}
