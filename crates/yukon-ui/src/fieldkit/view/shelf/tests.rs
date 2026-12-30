use super::*;

#[test]
fn labels_are_single_lines_and_never_repeat_the_whole_payload() {
    let value = ShelfValue::Text(" a\n b\n".to_owned() + &"я".repeat(1000));
    let (icon, label) = display(&value);
    assert_eq!(icon, Icon::DocPlaintext);
    assert!(label.starts_with("a b "));
    assert!(label.chars().count() <= 160);
}

#[test]
fn image_labels_use_only_size_and_format() {
    let image = Image::from_bytes(gpui::ImageFormat::Png, vec![b'x'; 1025]);
    let (icon, label) = display(&ShelfValue::Image(Arc::new(image)));
    assert_eq!(icon, Icon::Photo);
    assert!(label.contains("PNG") && label.contains('2'));
}
