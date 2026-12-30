use super::*;
use crate::connection::greeted;

#[test]
fn an_answer_that_is_no_greeting_is_a_lost_connection_not_another_build() {
    for bytes in [&b""[..], b"<html>Bad gateway</html>"] {
        let answer = greeted("this build", bytes);
        assert!(
            matches!(answer, Err(ClientError::Disconnected(_))),
            "{answer:?}"
        );
    }
}
