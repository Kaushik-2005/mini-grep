use crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers};

use super::state::AppState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Continue,
    Quit,
    Cancel,
    Search,
}

pub(super) fn handle(state: &mut AppState, event: Event) -> Action {
    let Event::Key(key) = event else {
        return Action::Continue;
    };

    if key.kind == KeyEventKind::Release {
        return Action::Continue;
    }

    match key.code {
        KeyCode::Down if key.modifiers.is_empty() => {
            state.next_result();
        }
        KeyCode::Up if key.modifiers.is_empty() => {
            state.previous_result();
        }
        KeyCode::Esc => return Action::Quit,
        KeyCode::Char('c' | 'C') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            return Action::Cancel;
        }
        KeyCode::Char(character)
            if !key
                .modifiers
                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
        {
            state.insert(character);
        }
        KeyCode::Backspace if key.modifiers.is_empty() => {
            state.backspace();
        }
        KeyCode::Enter if key.kind == KeyEventKind::Press && key.modifiers.is_empty() => {
            return Action::Search;
        }
        _ => {}
    }

    Action::Continue
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::KeyEvent;

    fn press(code: KeyCode) -> Event {
        Event::Key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    #[test]
    fn unicode_typing_and_backspace_keep_valid_text() {
        let mut state = AppState::default();

        for character in ['R', 'é', '🦀'] {
            assert_eq!(
                handle(&mut state, press(KeyCode::Char(character))),
                Action::Continue,
            );
        }

        assert_eq!(state.query(), "Ré🦀");

        handle(&mut state, press(KeyCode::Backspace));
        assert_eq!(state.query(), "Ré");

        handle(&mut state, press(KeyCode::Backspace));
        assert_eq!(state.query(), "R");

        handle(&mut state, press(KeyCode::Backspace));
        handle(&mut state, press(KeyCode::Backspace));
        assert_eq!(state.query(), "");
    }

    #[test]
    fn release_events_do_not_duplicate_input_and_repeat_events_work() {
        let mut state = AppState::default();

        for kind in [
            KeyEventKind::Press,
            KeyEventKind::Release,
            KeyEventKind::Repeat,
        ] {
            handle(
                &mut state,
                Event::Key(KeyEvent::new_with_kind(
                    KeyCode::Char('a'),
                    KeyModifiers::NONE,
                    kind,
                )),
            );
        }

        assert_eq!(state.query(), "aa");
    }

    #[test]
    fn exit_shortcuts_do_not_modify_the_query() {
        let mut state = AppState::default();
        state.insert('R');

        assert_eq!(handle(&mut state, press(KeyCode::Esc)), Action::Quit);

        for character in ['c', 'C'] {
            assert_eq!(
                handle(
                    &mut state,
                    Event::Key(KeyEvent::new(
                        KeyCode::Char(character),
                        KeyModifiers::CONTROL,
                    )),
                ),
                Action::Cancel,
            );
        }

        assert_eq!(state.query(), "R");
    }

    #[test]
    fn shortcuts_control_characters_and_resize_do_not_become_query_text() {
        let mut state = AppState::default();

        for event in [
            Event::Key(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::CONTROL)),
            Event::Key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::ALT)),
            press(KeyCode::Char('\n')),
            Event::Resize(40, 10),
        ] {
            assert_eq!(handle(&mut state, event), Action::Continue);
        }

        assert!(state.query().is_empty());
    }

    #[test]
    fn enter_submits_once_without_becoming_query_text() {
        let mut state = AppState::default();
        state.insert('R');

        for (kind, expected) in [
            (KeyEventKind::Press, Action::Search),
            (KeyEventKind::Repeat, Action::Continue),
            (KeyEventKind::Release, Action::Continue),
        ] {
            let action = handle(
                &mut state,
                Event::Key(KeyEvent::new_with_kind(
                    KeyCode::Enter,
                    KeyModifiers::NONE,
                    kind,
                )),
            );

            assert_eq!(action, expected);
        }

        assert_eq!(state.query(), "R");
    }
}
