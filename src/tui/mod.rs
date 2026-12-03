mod events;
mod preview;
mod search;
mod state;
mod view;

use std::io::{self, IsTerminal};
use std::path::Path;
use std::time::{Duration, Instant};

use self::preview::PreviewTask;
use self::search::SearchTask;
use self::state::PreviewState;

use crossterm::event;
use ratatui::DefaultTerminal;

use crate::AppError;

pub(crate) fn run(path: &Path) -> Result<(), AppError> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(AppError::Usage(
            "interactive requires terminal stdin and stdout",
        ));
    }

    let metadata = std::fs::metadata(path).map_err(|source| AppError::Open {
        path: path.to_path_buf(),
        source,
    })?;

    if !metadata.is_file() && !metadata.is_dir() {
        return Err(AppError::Usage(
            "interactive target must be a file or directory",
        ));
    }

    let mut terminal = match ratatui::try_init() {
        Ok(terminal) => terminal,
        Err(source) => {
            // Initialization may have changed part of the terminal state.
            let _ = ratatui::try_restore();
            return Err(AppError::Terminal(source));
        }
    };

    let mut search_task = None;
    let mut preview_task = None;
    let result = run_screen(&mut terminal, path, &mut search_task, &mut preview_task);

    if let Some(task) = search_task.as_ref() {
        task.cancel();
    }
    if let Some(task) = preview_task.as_ref() {
        task.cancel();
    }

    let cleanup = ratatui::try_restore().map_err(AppError::Terminal);

    // Restore the terminal before waiting for worker shutdown.
    drop(search_task);
    drop(preview_task);

    result.and(cleanup)
}

fn run_screen(
    terminal: &mut DefaultTerminal,
    path: &Path,
    search_task: &mut Option<SearchTask>,
    preview_task: &mut Option<PreviewTask>,
) -> Result<(), AppError> {
    const SEARCH_DELAY: Duration = Duration::from_millis(200);

    let mut state = state::AppState::default();
    let mut search_deadline: Option<Instant> = None;
    let mut active_revision: Option<u64> = None;

    loop {
        if let Some(result) = search_task.as_mut().and_then(SearchTask::try_finish) {
            *search_task = None;

            if active_revision.take() == Some(state.query_revision()) {
                state.finish_search(result);
            }
        }

        if search_task.is_none()
            && search_deadline.is_some_and(|deadline| Instant::now() >= deadline)
        {
            search_deadline = None;

            if !state.query().is_empty() {
                state.begin_search();

                match SearchTask::start(path, state.query()) {
                    Ok(task) => {
                        active_revision = Some(state.query_revision());
                        *search_task = Some(task);
                    }
                    Err(error) => {
                        state.finish_search(Err(error.to_string()));
                    }
                }
            }
        }

        update_preview(&mut state, preview_task);

        terminal
            .draw(|frame| view::draw(frame, path, &mut state))
            .map_err(AppError::Terminal)?;

        if !event::poll(Duration::from_millis(50)).map_err(AppError::Terminal)? {
            continue;
        }

        let event = event::read().map_err(AppError::Terminal)?;
        let previous_revision = state.query_revision();
        let action = events::handle(&mut state, event);

        if state.query_revision() != previous_revision {
            if let Some(task) = search_task.as_ref() {
                task.cancel();
            }

            active_revision = None;
            search_deadline = if state.query().is_empty() {
                None
            } else {
                Some(Instant::now() + SEARCH_DELAY)
            };
        }

        match action {
            events::Action::Continue => {}
            events::Action::Search => {
                if let Some(task) = search_task.as_ref() {
                    task.cancel();
                }

                active_revision = None;
                state.clear_results();

                search_deadline = if state.query().is_empty() {
                    None
                } else {
                    Some(Instant::now())
                };
            }
            events::Action::Quit => return Ok(()),
            events::Action::Cancel => return Err(AppError::Cancelled),
        }
    }
}

fn update_preview(state: &mut state::AppState, preview_task: &mut Option<PreviewTask>) {
    let desired = state.preview_target();

    if let Some(task) = preview_task.as_ref()
        && desired.as_ref() != Some(task.target())
    {
        task.cancel();
    }

    let finished = preview_task.as_mut().and_then(PreviewTask::try_finish);

    if let Some(result) = finished
        && let Some(task) = preview_task.take()
    {
        state.finish_preview(task.target(), result);
    }

    if preview_task.is_none()
        && matches!(state.preview(), PreviewState::Empty)
        && let Some(target) = state.preview_target()
    {
        state.begin_preview();

        match PreviewTask::start(target.clone()) {
            Ok(task) => *preview_task = Some(task),
            Err(error) => {
                state.finish_preview(&target, Err(error.to_string()));
            }
        }
    }
}
