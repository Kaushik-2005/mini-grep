use std::path::{Path, PathBuf};
use std::thread::{self, JoinHandle};

use crossbeam_channel::{Receiver, TryRecvError, bounded};

use crate::AppError;
use crate::discovery::{DiscoveryOptions, walker};
use crate::execution::cancel::CancellationToken;
use crate::execution::{ExecutionEvent, OutputMode, SearchOptions, sequential};
use crate::input::binary::BinaryPolicy;
use crate::search::{PatternMatcher, SearchEvent};

pub(super) const MAX_RESULTS: usize = 200;

#[derive(Debug)]
pub(super) struct SearchHit {
    pub(super) path: PathBuf,
    pub(super) line_number: usize,
    pub(super) text: String,
}

#[derive(Debug, Default)]
pub(super) struct SearchReport {
    pub(super) hits: Vec<SearchHit>,
    pub(super) limited: bool,
    pub(super) error_count: usize,
    pub(super) first_error: Option<String>,
}

impl SearchReport {
    fn record_error(&mut self, error: impl ToString) {
        self.error_count = self.error_count.saturating_add(1);

        if self.first_error.is_none() {
            self.first_error = Some(error.to_string());
        }
    }
}

pub(super) struct SearchTask {
    receiver: Receiver<Result<SearchReport, String>>,
    cancellation: CancellationToken,
    worker: Option<JoinHandle<()>>,
}

impl SearchTask {
    pub(super) fn start(root: &Path, query: &str) -> Result<Self, AppError> {
        let root = root.to_path_buf();
        let query = query.to_owned();
        let cancellation = CancellationToken::default();
        let worker_cancellation = cancellation.clone();
        let (sender, receiver) = bounded(1);

        let worker = thread::Builder::new()
            .name(String::from("mini-grep-tui-search"))
            .spawn(move || {
                let result = run_search(&root, &query, &worker_cancellation)
                    .map_err(|error| error.to_string());

                // A closed receiver means the UI no longer needs the report.
                let _ = sender.send(result);
            })
            .map_err(AppError::Worker)?;

        Ok(Self {
            receiver,
            cancellation,
            worker: Some(worker),
        })
    }

    pub(super) fn cancel(&self) {
        self.cancellation.cancel();
    }

    pub(super) fn try_finish(&mut self) -> Option<Result<SearchReport, String>> {
        let result = match self.receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => {
                Err(String::from("search worker stopped without a report"))
            }
        };

        if let Some(worker) = self.worker.take()
            && worker.join().is_err()
        {
            return Some(Err(String::from("search worker panicked")));
        }

        Some(result)
    }
}

impl Drop for SearchTask {
    fn drop(&mut self) {
        self.cancellation.cancel();

        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn run_search(
    root: &Path,
    query: &str,
    cancellation: &CancellationToken,
) -> Result<SearchReport, AppError> {
    cancellation.check()?;

    if query.is_empty() {
        return Ok(SearchReport::default());
    }

    let matcher = PatternMatcher::new(&[query.to_owned()], Default::default())
        .map_err(|error| AppError::Pattern(Box::new(error)))?;

    let discovery = DiscoveryOptions::default();
    let mut candidates =
        walker::files(root, &discovery).map_err(|error| AppError::Discovery(Box::new(error)))?;

    let options = SearchOptions {
        before_context: 0,
        after_context: 0,
        max_count: None,
        quiet: false,
        output_mode: OutputMode::Lines,
        cancellation,
        binary_policy: BinaryPolicy::Skip,
    };

    let mut report = SearchReport::default();
    let mut remaining = Some(MAX_RESULTS + 1);

    loop {
        cancellation.check()?;

        if remaining == Some(0) {
            break;
        }

        let Some(candidate) = candidates.next() else {
            break;
        };

        let path = match candidate {
            Ok(path) => path,
            Err(error) => {
                report.record_error(error);
                continue;
            }
        };

        let result =
            sequential::process_file(&path, &matcher, options, &mut remaining, &mut |event| {
                if let ExecutionEvent::Search(SearchEvent::Line(line)) = event
                    && line.selected
                {
                    if report.hits.len() < MAX_RESULTS {
                        report.hits.push(SearchHit {
                            path: path.clone(),
                            line_number: line.line_number,
                            text: line.text,
                        });
                    } else {
                        report.limited = true;
                    }
                }

                Ok(())
            });

        if let Err(error) = result {
            if matches!(error, AppError::Cancelled) {
                return Err(error);
            }

            report.record_error(error);
        }
    }

    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_ID: AtomicU64 = AtomicU64::new(0);

    struct Fixture(PathBuf);

    impl Fixture {
        fn new(contents: &[u8]) -> Self {
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "mini-grep-tui-search-{}-{id}.txt",
                std::process::id(),
            ));

            fs::write(&path, contents).expect("fixture must be written");
            Self(path)
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    #[test]
    fn returns_matching_paths_line_numbers_and_original_text() {
        let fixture = Fixture::new(b"Go\nRust Rust\nPython\nRust\n");
        let report = run_search(&fixture.0, "Rust", &CancellationToken::default())
            .expect("search must succeed");

        assert_eq!(report.hits.len(), 2);
        assert_eq!(report.hits[0].path, fixture.0);
        assert_eq!(report.hits[0].line_number, 2);
        assert_eq!(report.hits[0].text, "Rust Rust");
        assert_eq!(report.hits[1].line_number, 4);
        assert!(!report.limited);
        assert_eq!(report.error_count, 0);
    }

    #[test]
    fn invalid_regex_is_reported_before_discovery() {
        let error = run_search(
            Path::new("missing-tui-test-target"),
            "[",
            &CancellationToken::default(),
        )
        .expect_err("invalid regex must fail");

        assert!(matches!(error, AppError::Pattern(_)));
    }

    #[test]
    fn caps_results_and_reports_that_more_matches_exist() {
        let contents = "Rust\n".repeat(MAX_RESULTS + 1);
        let fixture = Fixture::new(contents.as_bytes());
        let report = run_search(&fixture.0, "Rust", &CancellationToken::default())
            .expect("search must succeed");

        assert_eq!(report.hits.len(), MAX_RESULTS);
        assert!(report.limited);
    }

    #[test]
    fn preserves_complete_matches_before_a_read_error() {
        let fixture = Fixture::new(b"Rust\n\xff\n");
        let report = run_search(&fixture.0, "Rust", &CancellationToken::default())
            .expect("file errors must be recoverable");

        assert_eq!(report.hits.len(), 1);
        assert_eq!(report.error_count, 1);
        assert!(report.first_error.is_some());
    }

    #[test]
    fn cancellation_stops_before_opening_the_target() {
        let cancellation = CancellationToken::default();
        cancellation.cancel();

        let error = run_search(Path::new("missing-tui-test-target"), "Rust", &cancellation)
            .expect_err("cancelled search must stop");

        assert!(matches!(error, AppError::Cancelled));
    }
}
