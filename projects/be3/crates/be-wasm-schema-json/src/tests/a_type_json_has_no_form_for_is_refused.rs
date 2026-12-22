use super::*;

#[test]
fn a_type_json_has_no_form_for_is_refused() {
    fn refused<T: Encode + for<'de> Decode<'de> + std::fmt::Debug>(value: T, text: &str) {
        let read = from_text::<T>(text).unwrap_err();
        assert!(read.to_string().contains("no form"), "{read}");
        let unknown = Vec::new();
        let written = Text { value, unknown }.to_text().unwrap_err();
        assert!(written.to_string().contains("no form"), "{written}");
    }
    refused(1.5_f32, "1.5");
    refused("a".to_owned(), "\"a\"");
    refused(vec![1_u8], "[1]");
    refused(Some(Some(true)), "true");
}
