use super::{TextMenuContext, menu_ids};
use crate::host::NativeMenuItem;

fn quoted(word: &str) -> String {
    let short: String = word.chars().take(24).collect();
    let ellipsis = if short.len() < word.len() {
        "\u{2026}"
    } else {
        ""
    };
    format!("\u{201C}{short}{ellipsis}\u{201D}")
}

pub fn text_menu_items(context: &TextMenuContext) -> Vec<NativeMenuItem> {
    use menu_ids::*;
    if context.secure {
        return vec![
            NativeMenuItem::command(CUT, "Cut", "").enabled(false),
            NativeMenuItem::command(COPY, "Copy", "").enabled(false),
            NativeMenuItem::command(PASTE, "Paste", "")
                .enabled(context.editable && context.can_paste),
            NativeMenuItem::command(DELETE, "Delete", "")
                .enabled(context.editable && context.has_selection),
            NativeMenuItem::command(SELECT_ALL, "Select All", "").enabled(context.has_text),
        ];
    }
    let mut items = Vec::new();
    if context.misspelled {
        if context.guesses.is_empty() {
            items.push(
                NativeMenuItem::command("spelling.noGuesses", "No Guesses Found", "")
                    .enabled(false),
            );
        }
        for (index, guess) in context.guesses.iter().enumerate() {
            items.push(
                NativeMenuItem::new(&format!("{GUESS_PREFIX}{index}"), guess.clone(), "")
                    .enabled(context.editable),
            );
        }
        items.push(NativeMenuItem::separator());
        items.push(NativeMenuItem::command(
            IGNORE_SPELLING,
            "Ignore Spelling",
            "",
        ));
        items.push(NativeMenuItem::command(
            LEARN_SPELLING,
            "Learn Spelling",
            "",
        ));
        items.push(NativeMenuItem::separator());
    }
    if let Some(word) = context.word.as_deref().filter(|w| !w.trim().is_empty()) {
        items.push(NativeMenuItem::new(
            LOOK_UP,
            crate::i18n::tf("Look Up {word}", &[("word", &quoted(word))]),
            "",
        ));
        items.push(NativeMenuItem::separator());
        items.push(NativeMenuItem::command(
            SEARCH_WEB,
            "Search With Google",
            "",
        ));
        items.push(NativeMenuItem::separator());
    }
    items.extend([
        NativeMenuItem::command(CUT, "Cut", "").enabled(context.editable && context.has_selection),
        NativeMenuItem::command(COPY, "Copy", "").enabled(context.has_selection),
        NativeMenuItem::command(PASTE, "Paste", "").enabled(context.editable && context.can_paste),
        NativeMenuItem::command(PASTE_AND_MATCH_STYLE, "Paste and Match Style", "")
            .enabled(context.editable && context.can_paste),
        NativeMenuItem::separator(),
        NativeMenuItem::command(SHARE, "Share\u{2026}", "")
            .enabled(context.has_selection && !context.secure),
        NativeMenuItem::separator(),
        NativeMenuItem::command("spellingAndGrammar", "Spelling and Grammar", "").children(vec![
            NativeMenuItem::command(SHOW_SPELLING_PANEL, "Show Spelling and Grammar", ""),
            NativeMenuItem::command(CHECK_DOCUMENT, "Check Document Now", "")
                .enabled(context.has_text),
            NativeMenuItem::separator(),
            NativeMenuItem::command(CHECK_WHILE_TYPING, "Check Spelling While Typing", "")
                .checked(context.checks_while_typing),
        ]),
        NativeMenuItem::command("substitutions", "Substitutions", "").children({
            let subs = context.substitutions;
            let edits = context.editable && context.has_selection;
            vec![
                NativeMenuItem::command(REPLACE_QUOTES, "Replace Quotes", "").enabled(edits),
                NativeMenuItem::command(REPLACE_DASHES, "Replace Dashes", "").enabled(edits),
                NativeMenuItem::command(REPLACE_TEXT, "Replace Text", "").enabled(edits),
                NativeMenuItem::separator(),
                NativeMenuItem::command(SHOW_SUBSTITUTIONS, "Show Substitutions", ""),
                NativeMenuItem::separator(),
                NativeMenuItem::command(SMART_INSERT, "Smart Copy/Paste", "")
                    .checked(subs.smart_insert),
                NativeMenuItem::command(SMART_QUOTES, "Smart Quotes", "").checked(subs.quotes),
                NativeMenuItem::command(SMART_DASHES, "Smart Dashes", "").checked(subs.dashes),
                NativeMenuItem::command(SMART_LINKS, "Smart Links", "").checked(subs.links),
                NativeMenuItem::command(DATA_DETECTORS, "Data Detectors", "").checked(subs.data),
                NativeMenuItem::command(TEXT_REPLACEMENT, "Text Replacement", "")
                    .checked(subs.replacement),
            ]
        }),
        NativeMenuItem::command("transformations", "Transformations", "").children(vec![
            NativeMenuItem::command(UPPERCASE, "Make Upper Case", "")
                .enabled(context.editable && context.has_text),
            NativeMenuItem::command(LOWERCASE, "Make Lower Case", "")
                .enabled(context.editable && context.has_text),
            NativeMenuItem::command(CAPITALIZE, "Capitalize", "")
                .enabled(context.editable && context.has_text),
        ]),
        NativeMenuItem::command("speech", "Speech", "").children(vec![
            NativeMenuItem::command(START_SPEAKING, "Start Speaking", "").enabled(context.has_text),
            NativeMenuItem::command(STOP_SPEAKING, "Stop Speaking", "").enabled(context.speaking),
        ]),
    ]);
    items
}
