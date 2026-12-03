use std::path::Path;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style};
use ratatui::widgets::{Block, List, ListState, Paragraph, Wrap};

use super::state::{AppState, PreviewState};

pub(super) fn draw(frame: &mut Frame<'_>, path: &Path, state: &mut AppState) {
    let areas = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(3),
        Constraint::Min(3),
        Constraint::Length(3),
        Constraint::Length(1),
    ])
    .split(frame.area());

    let panes = if areas[2].width >= 100 || areas[2].height < 6 {
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).split(areas[2])
    } else {
        Layout::vertical([Constraint::Percentage(50), Constraint::Percentage(50)]).split(areas[2])
    };

    let target = Paragraph::new(path.display().to_string())
        .block(Block::bordered().title("Target"))
        .wrap(Wrap { trim: false });

    let query = Paragraph::new(state.query())
        .block(Block::bordered().title("Query"))
        .wrap(Wrap { trim: false });

    frame.render_widget(target, areas[0]);
    frame.render_widget(query, areas[1]);

    let items: Vec<String> = state
        .results()
        .iter()
        .map(|hit| {
            let displayed = hit.path.strip_prefix(".").unwrap_or(hit.path.as_path());

            format!("{}:{}: {}", displayed.display(), hit.line_number, hit.text)
        })
        .collect();

    let position = state.selected_index().map_or(0, |index| index + 1);
    let title = format!(
        "Results ({}/{}) for: {}",
        position,
        state.results().len(),
        state.submitted_query(),
    );

    let results = List::new(items)
        .block(Block::bordered().title(title))
        .highlight_symbol("> ")
        .highlight_style(Style::default().fg(Color::Black).bg(Color::Cyan));

    frame.render_stateful_widget(results, panes[0], state.list_state_mut());
    draw_preview(frame, panes[1], state);

    let status = Paragraph::new(state.status()).wrap(Wrap { trim: false });
    let hints =
        Paragraph::new("Type to search | Enter now | Up/Down select | Esc quit | Ctrl+C cancel");

    frame.render_widget(status, areas[3]);
    frame.render_widget(hints, areas[4]);
}

fn draw_preview(frame: &mut Frame<'_>, area: Rect, state: &AppState) {
    let title = match state.selected_hit() {
        Some(hit) => {
            let displayed = hit.path.strip_prefix(".").unwrap_or(hit.path.as_path());
            format!("Preview {}:{}", displayed.display(), hit.line_number)
        }
        None => String::from("Preview"),
    };

    let message = match state.preview() {
        PreviewState::Ready(preview) => {
            let items: Vec<String> = preview
                .lines
                .iter()
                .map(|line| format!("{:>6} {}", line.line_number, line.text))
                .collect();

            let selected = preview.lines.iter().position(|line| line.selected);
            let mut selection = ListState::default().with_selected(selected);

            let content = List::new(items)
                .block(Block::bordered().title(title))
                .highlight_symbol("> ")
                .highlight_style(Style::default().fg(Color::Yellow));

            frame.render_stateful_widget(content, area, &mut selection);
            return;
        }
        PreviewState::Empty if state.selected_hit().is_none() => {
            String::from("Select a result to preview its file")
        }
        PreviewState::Empty => String::from("Waiting for preview..."),
        PreviewState::Loading => String::from("Loading preview..."),
        PreviewState::Failed(error) => format!("Preview unavailable: {error}"),
    };

    let content = Paragraph::new(message)
        .block(Block::bordered().title(title))
        .wrap(Wrap { trim: false });

    frame.render_widget(content, area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    #[test]
    fn renders_small_terminal_sizes_without_failure() {
        let mut state = AppState::default();
        for character in "Rust 🦀".chars() {
            state.insert(character);
        }

        for (width, height) in [(1, 1), (20, 4), (80, 24)] {
            let mut terminal = Terminal::new(TestBackend::new(width, height))
                .expect("test backend initialization cannot fail");

            terminal
                .draw(|frame| draw(frame, Path::new("src"), &mut state))
                .expect("test backend drawing cannot fail");
        }
    }

    #[test]
    fn selected_results_scroll_into_view_after_navigation_and_resize() {
        use super::super::search::{SearchHit, SearchReport};

        let mut state = AppState::default();
        state.finish_search(Ok(SearchReport {
            hits: (0..30)
                .map(|index| SearchHit {
                    path: Path::new("sample.txt").to_path_buf(),
                    line_number: index + 1,
                    text: format!("line {index}"),
                })
                .collect(),
            ..SearchReport::default()
        }));

        for _ in 0..29 {
            state.next_result();
        }

        for height in [16, 14] {
            let mut terminal = Terminal::new(TestBackend::new(80, height))
                .expect("test backend initialization cannot fail");
            terminal
                .draw(|frame| draw(frame, Path::new("src"), &mut state))
                .expect("test backend drawing cannot fail");

            let displayed: String = terminal
                .backend()
                .buffer()
                .content
                .iter()
                .map(|cell| cell.symbol())
                .collect();

            assert_eq!(state.selected_index(), Some(29));
            assert!(state.list_state_mut().offset() > 0);
            assert!(displayed.contains("line 29"));
        }
    }

    #[test]
    fn selected_preview_line_remains_visible_in_small_and_wide_panes() {
        use super::super::preview::{Preview, PreviewLine};
        use super::super::search::{SearchHit, SearchReport};

        let mut state = AppState::default();
        state.finish_search(Ok(SearchReport {
            hits: vec![SearchHit {
                path: Path::new("sample.txt").to_path_buf(),
                line_number: 4,
                text: String::from("match"),
            }],
            ..SearchReport::default()
        }));
        let target = state.preview_target().expect("selected result must exist");
        state.begin_preview();
        state.finish_preview(
            &target,
            Ok(Preview {
                lines: (1..=7)
                    .map(|line_number| PreviewLine {
                        line_number,
                        text: format!("preview {line_number}"),
                        selected: line_number == 4,
                    })
                    .collect(),
            }),
        );

        for (width, height) in [(80, 16), (120, 24)] {
            let mut terminal = Terminal::new(TestBackend::new(width, height))
                .expect("test backend initialization cannot fail");
            terminal
                .draw(|frame| draw(frame, Path::new("src"), &mut state))
                .expect("test backend drawing cannot fail");

            let displayed: String = terminal
                .backend()
                .buffer()
                .content
                .iter()
                .map(|cell| cell.symbol())
                .collect();

            assert!(displayed.contains("preview 4"));
        }
    }
}
