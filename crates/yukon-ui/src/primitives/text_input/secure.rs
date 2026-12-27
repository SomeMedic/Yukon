use unicode_segmentation::UnicodeSegmentation;

pub const SECURE_BULLET: char = '\u{2022}';

pub fn secure_display(text: &str) -> String {
    text.graphemes(true).map(|_| SECURE_BULLET).collect()
}

pub fn secure_display_offset(text: &str, offset: usize) -> usize {
    text.grapheme_indices(true)
        .take_while(|(index, _)| *index < offset)
        .count()
        * SECURE_BULLET.len_utf8()
}

pub fn secure_text_offset(text: &str, shown: usize) -> usize {
    let graphemes = shown / SECURE_BULLET.len_utf8();
    text.grapheme_indices(true)
        .nth(graphemes)
        .map_or(text.len(), |(index, _)| index)
}
