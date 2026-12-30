use super::*;

#[test]
fn only_current_response_can_replace_visible_content() {
    for first in Tool::ALL {
        for second in Tool::ALL {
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
    for tool in Tool::ALL {
        assert_eq!(
            tool.submit().is_some(),
            matches!(
                tool,
                Tool::Notes | Tool::Find | Tool::Ghost | Tool::Accounts | Tool::Benches
            )
        );
    }
}
