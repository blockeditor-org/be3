use super::*;

#[test]
fn ending_a_program_never_ends_a_process_windows_shares() {
    assert_eq!(program_process("Notepad", 7, Some(3), None), Ok(7));
    assert_eq!(
        program_process("CabinetWClass", 3, Some(3), None),
        Err(Shared::Shell),
        "Explorer's process shows the taskbar and the desktop too"
    );
    assert_eq!(
        program_process(STORE_FRAME, 5, Some(3), Some(9)),
        Ok(9),
        "a Store app's own process, not the one that holds every Store app's frame"
    );
    assert_eq!(
        program_process(STORE_FRAME, 5, Some(3), Some(5)),
        Err(Shared::Frame)
    );
    assert_eq!(
        program_process(STORE_FRAME, 5, Some(3), None),
        Err(Shared::Frame)
    );
}
