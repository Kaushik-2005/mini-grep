use ratatui::widgets::ListState;

use super::preview::{Preview, PreviewTarget};
use super::search::{MAX_RESULTS, SearchHit, SearchReport};

#[derive(Debug, Default)]
pub(super) enum PreviewState {
    #[default]
    Empty,
    Loading,
    Ready(Preview),
    Failed(String),
}

#[derive(Debug, Default)]
pub(super) struct AppState {
    query: String,
    query_revision: u64,
    submitted_query: String,
    report: SearchReport,
    status: String,
    list_state: ListState,
    preview: PreviewState,
    preview_request_id: u64,
}

impl AppState {
    pub(super) fn query(&self) -> &str {
        &self.query
    }

    pub(super) fn query_revision(&self) -> u64 {
        self.query_revision
    }

    pub(super) fn submitted_query(&self) -> &str {
        &self.submitted_query
    }

    pub(super) fn results(&self) -> &[SearchHit] {
        &self.report.hits
    }

    pub(super) fn selected_index(&self) -> Option<usize> {
        self.list_state.selected()
    }

    pub(super) fn list_state_mut(&mut self) -> &mut ListState {
        &mut self.list_state
    }

    pub(super) fn selected_hit(&self) -> Option<&SearchHit> {
        self.selected_index()
            .and_then(|index| self.report.hits.get(index))
    }

    pub(super) fn preview(&self) -> &PreviewState {
        &self.preview
    }

    pub(super) fn preview_target(&self) -> Option<PreviewTarget> {
        self.selected_hit().map(|hit| PreviewTarget {
            path: hit.path.clone(),
            line_number: hit.line_number,
            request_id: self.preview_request_id,
        })
    }

    pub(super) fn begin_preview(&mut self) {
        self.preview = PreviewState::Loading;
    }

    pub(super) fn finish_preview(
        &mut self,
        target: &PreviewTarget,
        result: Result<Preview, String>,
    ) {
        if self.preview_target().as_ref() != Some(target) {
            return;
        }

        self.preview = match result {
            Ok(preview) => PreviewState::Ready(preview),
            Err(error) => PreviewState::Failed(error),
        };
    }

    fn reset_preview(&mut self) {
        self.preview_request_id = self.preview_request_id.wrapping_add(1);
        self.preview = PreviewState::Empty;
    }

    fn select_result(&mut self, index: Option<usize>) {
        if self.list_state.selected() != index {
            self.reset_preview();
        }

        self.list_state.select(index);
    }

    pub(super) fn next_result(&mut self) {
        let Some(last) = self.report.hits.len().checked_sub(1) else {
            self.select_result(None);
            return;
        };

        let next = self
            .list_state
            .selected()
            .map_or(0, |index| index.saturating_add(1))
            .min(last);

        self.select_result(Some(next));
    }

    pub(super) fn previous_result(&mut self) {
        let Some(last) = self.report.hits.len().checked_sub(1) else {
            self.select_result(None);
            return;
        };

        let previous = self
            .list_state
            .selected()
            .unwrap_or(0)
            .saturating_sub(1)
            .min(last);

        self.select_result(Some(previous));
    }

    pub(super) fn status(&self) -> &str {
        if self.status.is_empty() {
            "Type a query and press Enter"
        } else {
            &self.status
        }
    }

    pub(super) fn insert(&mut self, character: char) {
        if !character.is_control() {
            self.query.push(character);
            self.query_edited();
        }
    }

    pub(super) fn backspace(&mut self) {
        if self.query.pop().is_some() {
            self.query_edited();
        }
    }

    fn query_edited(&mut self) {
        self.query_revision = self.query_revision.wrapping_add(1);
        self.clear_results();

        if !self.query.is_empty() {
            self.status = String::from("Waiting to search...");
        }
    }

    pub(super) fn clear_results(&mut self) {
        self.submitted_query.clear();
        self.report = SearchReport::default();
        self.list_state.select(None);
        self.status = String::from("Type a query and press Enter");
        self.reset_preview();
    }

    pub(super) fn begin_search(&mut self) {
        self.submitted_query.clone_from(&self.query);
        self.report = SearchReport::default();
        self.list_state.select(None);
        self.status = String::from("Searching...");
        self.reset_preview();
    }

    pub(super) fn finish_search(&mut self, result: Result<SearchReport, String>) {
        match result {
            Ok(report) => {
                self.status = if report.limited {
                    format!("Showing the first {MAX_RESULTS} matching lines; more exist")
                } else {
                    format!("{} matching lines", report.hits.len())
                };

                if let Some(error) = &report.first_error {
                    self.status.push_str(&format!(
                        "; {} error(s): {}",
                        report.error_count,
                        error.replace('\n', " "),
                    ));
                }

                self.report = report;
                self.list_state =
                    ListState::default().with_selected((!self.report.hits.is_empty()).then_some(0));
                self.reset_preview();
            }
            Err(error) => {
                self.report = SearchReport::default();
                self.list_state.select(None);
                self.status = format!("Search error: {}", error.replace('\n', " "));
                self.reset_preview();
            }
        }
    }

    pub(super) fn finish_search_if_current(
        &mut self,
        revision: u64,
        result: Result<SearchReport, String>,
    ) {
        if revision == self.query_revision {
            self.finish_search(result);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn report(count: usize) -> SearchReport {
        SearchReport {
            hits: (0..count)
                .map(|index| SearchHit {
                    path: PathBuf::from("sample.txt"),
                    line_number: index + 1,
                    text: String::from("Rust"),
                })
                .collect(),
            ..SearchReport::default()
        }
    }

    #[test]
    fn selection_stays_within_result_boundaries() {
        let mut state = AppState::default();

        state.next_result();
        state.previous_result();
        assert_eq!(state.selected_index(), None);

        state.finish_search(Ok(report(3)));
        assert_eq!(state.selected_index(), Some(0));

        state.previous_result();
        assert_eq!(state.selected_index(), Some(0));

        for _ in 0..10 {
            state.next_result();
        }
        assert_eq!(state.selected_index(), Some(2));

        state.previous_result();
        assert_eq!(state.selected_index(), Some(1));
    }

    #[test]
    fn searches_and_errors_reset_selection_and_scroll() {
        let mut state = AppState::default();
        state.finish_search(Ok(report(3)));
        state.next_result();
        *state.list_state_mut().offset_mut() = 1;

        state.begin_search();
        assert_eq!(state.selected_index(), None);
        assert_eq!(state.list_state_mut().offset(), 0);

        state.finish_search(Ok(report(1)));
        assert_eq!(state.selected_index(), Some(0));

        state.finish_search(Err(String::from("invalid regex")));
        assert!(state.results().is_empty());
        assert_eq!(state.selected_index(), None);

        state.finish_search(Ok(report(0)));
        assert_eq!(state.selected_index(), None);

        state.finish_search(Ok(report(2)));
        state.clear_results();
        assert_eq!(state.selected_index(), None);
    }

    #[test]
    fn stale_preview_responses_are_discarded_after_revisiting_a_result() {
        let mut state = AppState::default();
        state.finish_search(Ok(report(2)));

        let old = state.preview_target().expect("first result must exist");
        state.begin_preview();

        state.next_result();
        state.previous_result();

        let current = state.preview_target().expect("first result must exist");
        assert_ne!(old.request_id, current.request_id);

        state.finish_preview(&old, Err(String::from("stale error")));
        assert!(matches!(state.preview(), PreviewState::Empty));

        state.begin_preview();
        state.finish_preview(&current, Err(String::from("current error")));

        assert!(matches!(
            state.preview(),
            PreviewState::Failed(error) if error == "current error"
        ));
    }

    #[test]
    fn a_new_search_invalidates_previews_for_the_same_path_and_line() {
        let mut state = AppState::default();
        state.finish_search(Ok(report(1)));
        let old = state.preview_target().expect("first result must exist");

        state.begin_search();
        state.finish_search(Ok(report(1)));
        let current = state.preview_target().expect("first result must exist");

        assert_eq!(old.path, current.path);
        assert_eq!(old.line_number, current.line_number);
        assert_ne!(old.request_id, current.request_id);

        state.finish_preview(&old, Err(String::from("stale error")));
        assert!(matches!(state.preview(), PreviewState::Empty));
    }

    #[test]
    fn only_actual_query_edits_change_the_revision() {
        let mut state = AppState::default();

        state.backspace();
        state.insert('\n');
        assert_eq!(state.query_revision, 0);

        state.insert('é');
        assert_eq!(state.query(), "é");
        assert_eq!(state.query_revision, 1);

        state.backspace();
        assert_eq!(state.query(), "");
        assert_eq!(state.query_revision, 2);

        state.backspace();
        assert_eq!(state.query_revision, 2);
    }

    #[test]
    fn query_edits_clear_results_and_invalidate_pending_previews() {
        let mut state = AppState::default();
        state.insert('R');
        state.begin_search();
        state.finish_search(Ok(report(2)));
        state.next_result();

        let old_target = state.preview_target().expect("selected result must exist");
        state.begin_preview();
        let old_revision = state.query_revision;

        state.insert('u');

        assert_eq!(state.query(), "Ru");
        assert_ne!(state.query_revision, old_revision);
        assert!(state.submitted_query().is_empty());
        assert!(state.results().is_empty());
        assert_eq!(state.selected_index(), None);
        assert!(state.preview_target().is_none());
        assert!(matches!(state.preview(), PreviewState::Empty));

        state.finish_preview(&old_target, Err(String::from("obsolete preview")));
        assert!(matches!(state.preview(), PreviewState::Empty));
    }

    #[test]
    fn obsolete_search_results_and_errors_preserve_current_results() {
        let mut state = AppState::default();
        state.insert('R');
        let old_revision = state.query_revision();

        state.insert('u');
        state.begin_search();
        state.finish_search_if_current(state.query_revision(), Ok(report(1)));

        let current_status = state.status().to_owned();
        let current_preview = state.preview_target();

        state.finish_search_if_current(old_revision, Ok(report(3)));
        state.finish_search_if_current(old_revision, Err(String::from("obsolete error")));

        assert_eq!(state.results().len(), 1);
        assert_eq!(state.submitted_query(), "Ru");
        assert_eq!(state.status(), current_status);
        assert_eq!(state.selected_index(), Some(0));
        assert_eq!(state.preview_target(), current_preview);
    }

    #[test]
    fn returning_to_the_same_query_does_not_accept_an_old_search() {
        let mut state = AppState::default();
        state.insert('R');
        let old_revision = state.query_revision();

        state.insert('u');
        state.backspace();
        assert_eq!(state.query(), "R");
        assert_ne!(state.query_revision(), old_revision);

        state.begin_search();
        state.finish_search_if_current(old_revision, Ok(report(3)));

        assert!(state.results().is_empty());
        assert_eq!(state.status(), "Searching...");

        state.finish_search_if_current(state.query_revision(), Ok(report(1)));

        assert_eq!(state.results().len(), 1);
        assert_eq!(state.status(), "1 matching lines");
    }
}
