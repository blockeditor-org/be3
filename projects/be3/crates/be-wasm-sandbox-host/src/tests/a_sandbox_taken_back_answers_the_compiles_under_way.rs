use super::*;

/// A sandbox taken back while a compile is under way answers that compile with why, so its caller
/// is not left waiting.
#[test]
fn a_sandbox_taken_back_answers_the_compiles_under_way() {
    let mut server = idle_server();
    let heard = Rc::new(RefCell::new(None));
    let answered = Rc::clone(&heard);
    let compiling = be_wasm_host::sandbox::compile(ECHO.to_vec(), Arc::new(|| {}));
    server.compiling.push((
        compiling,
        Box::new(move |id: &Result<ModuleId, String>| {
            *answered.borrow_mut() = Some(id.clone().map(|_| ()));
            (1, Outcome::Ok(Carried::default()))
        }),
    ));

    server.taken_back(&mut Connection::new(Side::Host));

    assert_eq!(
        heard.borrow_mut().take(),
        Some(Err("the sandbox was taken back".to_owned())),
        "the compile hears why it was not finished"
    );
}
