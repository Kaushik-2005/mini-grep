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

#[derive(Default)]
struct SearchSchedule {
    deadline: Option<Instant>,
}

impl SearchSchedule {
    fn schedule(&mut self, query: &str, now: Instant, delay: Duration) {
        self.deadline = if query.is_empty() {
            None
        } else {
            Some(now + delay)
        };
    }

    fn take_due(&mut self, now: Instant, worker_busy: bool) -> bool {
        if worker_busy || self.deadline.is_none_or(|deadline| now < deadline) {
            return false;
        }

        self.deadline = None;
        true
    }
}

fn run_screen(
    terminal: &mut DefaultTerminal,
    path: &Path,
    search_task: &mut Option<SearchTask>,
    preview_task: &mut Option<PreviewTask>,
) -> Result<(), AppError> {
    const SEARCH_DELAY: Duration = Duration::from_millis(200);

    let mut state = state::AppState::default();
    let mut schedule = SearchSchedule::default();
    let mut active_revision: Option<u64> = None;

    loop {
        if let Some(result) = search_task.as_mut().and_then(SearchTask::try_finish) {
            *search_task = None;

            if let Some(revision) = active_revision.take() {
                state.finish_search_if_current(revision, result);
            }
        }

        if schedule.take_due(Instant::now(), search_task.is_some()) && !state.query().is_empty() {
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
            schedule.schedule(state.query(), Instant::now(), SEARCH_DELAY);
        }

        match action {
            events::Action::Continue => {}
            events::Action::Search => {
                if let Some(task) = search_task.as_ref() {
                    task.cancel();
                }

                active_revision = None;
                state.clear_results();

                schedule.schedule(state.query(), Instant::now(), Duration::ZERO);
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

#[cfg(test)]
mod scheduling_tests {
    use super::*;

    const DELAY: Duration = Duration::from_millis(200);

    #[test]
    fn rapid_edits_restart_the_delay() {
        let start = Instant::now();
        let mut schedule = SearchSchedule::default();

        schedule.schedule("R", start, DELAY);
        assert!(!schedule.take_due(start + Duration::from_millis(199), false));

        schedule.schedule("Ru", start + Duration::from_millis(150), DELAY);

        assert!(!schedule.take_due(start + Duration::from_millis(200), false));
        assert!(!schedule.take_due(start + Duration::from_millis(349), false));
        assert!(schedule.take_due(start + Duration::from_millis(350), false));
        assert!(!schedule.take_due(start + Duration::from_millis(400), false));
    }

    #[test]
    fn enter_bypasses_the_remaining_delay() {
        let start = Instant::now();
        let mut schedule = SearchSchedule::default();

        schedule.schedule("Rust", start, DELAY);

        let enter_time = start + Duration::from_millis(20);
        schedule.schedule("Rust", enter_time, Duration::ZERO);

        assert!(schedule.take_due(enter_time, false));
        assert!(!schedule.take_due(enter_time, false));
    }

    #[test]
    fn an_empty_query_clears_pending_searches() {
        let start = Instant::now();
        let mut schedule = SearchSchedule::default();

        schedule.schedule("Rust", start, DELAY);
        schedule.schedule("", start + Duration::from_millis(50), DELAY);

        assert!(!schedule.take_due(start + Duration::from_secs(1), false));

        schedule.schedule("", start, Duration::ZERO);
        assert!(!schedule.take_due(start, false));
    }

    #[test]
    fn a_busy_worker_preserves_only_the_latest_pending_search() {
        let start = Instant::now();
        let mut schedule = SearchSchedule::default();

        schedule.schedule("R", start, Duration::ZERO);
        assert!(!schedule.take_due(start, true));

        schedule.schedule("Rust", start + Duration::from_millis(10), DELAY);

        assert!(!schedule.take_due(start + Duration::from_millis(200), false));
        assert!(!schedule.take_due(start + Duration::from_millis(210), true));
        assert!(schedule.take_due(start + Duration::from_millis(211), false));
        assert!(!schedule.take_due(start + Duration::from_millis(212), false));
    }
}
