use std::io::{self, BufRead};
use std::path::PathBuf;
use std::thread::{self, JoinHandle};

use crossbeam_channel::{Receiver, TryRecvError, bounded};

use crate::AppError;
use crate::execution::cancel::CancellationToken;
use crate::input::binary::BinaryPolicy;
use crate::input::reader::{self, CancellationReader, InputLine};

const CONTEXT_LINES: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PreviewTarget {
    pub(super) path: PathBuf,
    pub(super) line_number: usize,
    pub(super) request_id: u64,
}

#[derive(Debug)]
pub(super) struct PreviewLine {
    pub(super) line_number: usize,
    pub(super) text: String,
    pub(super) selected: bool,
}

#[derive(Debug, Default)]
pub(super) struct Preview {
    pub(super) lines: Vec<PreviewLine>,
}

pub(super) struct PreviewTask {
    target: PreviewTarget,
    receiver: Receiver<Result<Preview, String>>,
    cancellation: CancellationToken,
    worker: Option<JoinHandle<()>>,
}

impl PreviewTask {
    pub(super) fn start(target: PreviewTarget) -> Result<Self, AppError> {
        let worker_target = target.clone();
        let cancellation = CancellationToken::default();
        let worker_cancellation = cancellation.clone();
        let (sender, receiver) = bounded(1);

        let worker = thread::Builder::new()
            .name(String::from("mini-grep-tui-preview"))
            .spawn(move || {
                let result = load_preview(&worker_target, &worker_cancellation)
                    .map_err(|error| error.to_string());

                let _ = sender.send(result);
            })
            .map_err(AppError::Worker)?;

        Ok(Self {
            target,
            receiver,
            cancellation,
            worker: Some(worker),
        })
    }

    pub(super) fn target(&self) -> &PreviewTarget {
        &self.target
    }

    pub(super) fn cancel(&self) {
        self.cancellation.cancel();
    }

    pub(super) fn try_finish(&mut self) -> Option<Result<Preview, String>> {
        let result = match self.receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => {
                Err(String::from("preview worker stopped without a report"))
            }
        };

        if let Some(worker) = self.worker.take()
            && worker.join().is_err()
        {
            return Some(Err(String::from("preview worker panicked")));
        }

        Some(result)
    }
}

impl Drop for PreviewTask {
    fn drop(&mut self) {
        self.cancel();

        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn load_preview(
    target: &PreviewTarget,
    cancellation: &CancellationToken,
) -> Result<Preview, AppError> {
    cancellation.check()?;

    let input = reader::open(&target.path).map_err(|source| AppError::Open {
        path: target.path.clone(),
        source,
    })?;

    read_preview(input, target.line_number, cancellation).map_err(|source| {
        if cancellation.is_cancelled() {
            AppError::Cancelled
        } else {
            AppError::Read {
                path: target.path.clone(),
                source,
            }
        }
    })
}

fn read_preview(
    input: impl BufRead,
    selected_line: usize,
    cancellation: &CancellationToken,
) -> io::Result<Preview> {
    if selected_line == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "preview line numbers start at one",
        ));
    }

    let first = selected_line.saturating_sub(CONTEXT_LINES).max(1);
    let last = selected_line.saturating_add(CONTEXT_LINES);

    let input = CancellationReader::new(input, cancellation);
    let mut lines = reader::classified_lines(input, BinaryPolicy::Skip);
    let mut preview = Preview::default();
    let mut found = false;

    loop {
        if cancellation.is_cancelled() {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "operation cancelled",
            ));
        }

        let Some(line) = lines.next() else {
            break;
        };

        let InputLine::Text { line_number, text } = line? else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "binary content is not previewed",
            ));
        };

        let selected = line_number == selected_line;
        found |= selected;

        if line_number < first {
            lines.recycle(text);
        } else {
            preview.lines.push(PreviewLine {
                line_number,
                text,
                selected,
            });
        }

        if line_number >= last {
            break;
        }
    }

    if !found {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "selected line no longer exists; run the search again",
        ));
    }

    Ok(preview)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn preview_window_handles_middle_and_file_boundaries() {
        let text: String = (1..=10).map(|number| format!("{number}\n")).collect();

        for (selected, expected) in [
            (1, vec![1, 2, 3, 4]),
            (5, vec![2, 3, 4, 5, 6, 7, 8]),
            (10, vec![7, 8, 9, 10]),
        ] {
            let preview = read_preview(
                Cursor::new(text.as_bytes()),
                selected,
                &CancellationToken::default(),
            )
            .expect("preview must load");

            let numbers: Vec<_> = preview.lines.iter().map(|line| line.line_number).collect();

            assert_eq!(numbers, expected);
            assert_eq!(preview.lines.iter().filter(|line| line.selected).count(), 1);
            assert!(
                preview
                    .lines
                    .iter()
                    .any(|line| line.selected && line.line_number == selected)
            );
        }
    }

    #[test]
    fn preview_preserves_unicode_and_removes_crlf() {
        let preview = read_preview(
            Cursor::new("first\r\né\r\n🦀\r\nlast\r\n"),
            3,
            &CancellationToken::default(),
        )
        .expect("preview must load");

        assert_eq!(preview.lines.len(), 4);
        assert_eq!(preview.lines[1].text, "é");
        assert_eq!(preview.lines[2].text, "🦀");
        assert!(preview.lines[2].selected);
    }

    #[test]
    fn preview_does_not_decode_content_after_its_window() {
        let preview = read_preview(
            Cursor::new(b"1\n2\n3\n4\n5\n6\n7\n\xff\n"),
            4,
            &CancellationToken::default(),
        )
        .expect("content beyond the preview window must not be decoded");

        assert_eq!(preview.lines.len(), 7);
    }

    #[test]
    fn preview_reports_binary_invalid_utf8_and_missing_lines() {
        for (input, selected, expected) in [
            (&b"Rust\0\n"[..], 1, io::ErrorKind::InvalidData),
            (&b"\xff\n"[..], 1, io::ErrorKind::InvalidData),
            (&b"Rust\n"[..], 2, io::ErrorKind::UnexpectedEof),
            (&b"Rust\n"[..], 0, io::ErrorKind::InvalidInput),
        ] {
            let error = read_preview(Cursor::new(input), selected, &CancellationToken::default())
                .expect_err("invalid preview must fail");

            assert_eq!(error.kind(), expected);
        }
    }

    #[test]
    fn preview_open_errors_preserve_the_target_path() {
        let target = PreviewTarget {
            path: PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("Cargo.toml")
                .join("missing-preview.txt"),
            line_number: 1,
            request_id: 1,
        };

        let error = load_preview(&target, &CancellationToken::default())
            .expect_err("a path beneath a regular file cannot be opened");

        assert!(matches!(error, AppError::Open { path, .. } if path == target.path));
    }

    #[test]
    fn cancelled_preview_stops_before_decoding() {
        let cancellation = CancellationToken::default();
        cancellation.cancel();

        let error = read_preview(Cursor::new(b"\xff\n"), 1, &cancellation)
            .expect_err("cancelled preview must stop");

        assert_eq!(error.kind(), io::ErrorKind::Interrupted);
    }
}
