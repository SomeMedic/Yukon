use super::*;

#[test]
fn only_current_response_can_replace_visible_content() {
    for first in Tool::all() {
        for second in Tool::all() {
            let mut session = Session::default();
            let stale = session.begin(first);
            let current = session.begin(second);
            assert!(!session.finish(stale, Panel::new("stale")));
            assert!(session.finish(current, Panel::new("current")));
            assert_eq!(session.panel.message, "current");
            session.reset();
            assert!(!session.finish(current, Panel::new("closed")));
            assert!(session.panel.message.is_empty());
            assert!(session.selected.is_none());
        }
    }
}

#[test]
fn commands_do_not_carry_text_across_tools() {
    for tool in Tool::all() {
        assert_eq!(
            tool.submit().is_some(),
            matches!(
                tool,
                Tool::Notes
                    | Tool::Find
                    | Tool::Ghost
                    | Tool::Accounts
                    | Tool::Benches
                    | Tool::Localhost
            )
        );
    }
}

#[test]
fn the_picker_routes_each_tool_once_in_display_order() {
    let sections = Tool::GROUPS;
    assert_eq!(sections.map(<[Tool]>::len), [7, 7, 8, 7, 6, 7, 3]);
    for (index, tool) in Tool::all().enumerate() {
        assert_eq!(tool as usize, index);
    }
    assert_eq!(sections[2].last(), Some(&Tool::Cite));
    assert_eq!(
        sections[3],
        &[
            Tool::Localhost,
            Tool::Environments,
            Tool::Responsive,
            Tool::Diff,
            Tool::Json,
            Tool::Requests,
            Tool::Assets
        ]
    );
    assert_eq!(Tool::all().count(), Tool::COUNT);
}
