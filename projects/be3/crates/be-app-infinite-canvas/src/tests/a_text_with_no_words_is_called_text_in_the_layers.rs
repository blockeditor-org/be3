use super::*;

#[test]
fn a_text_with_no_words_is_called_text_in_the_layers() {
    let texts: Vec<CanvasEntity> = [(1, ""), (2, "Write a title")]
        .map(|(id, placeholder)| {
            let mut text = card();
            text.id = Uuid::from_u128(id);
            text.shape = CanvasShape::Text;
            text.text = Default::default();
            text.placeholder = placeholder.to_owned();
            text
        })
        .to_vec();
    let editor = vector_editor(&texts);
    let named =
        |text: &CanvasEntity| editor.label(&format!("infinite-canvas.layer.{}.row", text.id));
    assert!(named(&texts[0]).starts_with("Text"));
    assert!(named(&texts[1]).starts_with("Write a title"));
}
