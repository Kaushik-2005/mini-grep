# Changelog

## 0.2.0 — Unreleased

### Added

- `--help-all` displays every option, grouped by purpose.

### Changed

- File searches shown in a terminal automatically use filename headings
  and line numbers for line and match-only output.
- Filename headings are cyan. Line numbers, including context-line numbers,
  are green. Match highlighting remains bold red.
- `--help` shows common options and practical examples. Advanced options
  remain supported and appear in `--help-all`.
- Readable filenames omit a leading `./` or `.\` component in headings,
  line prefixes, counts, and file lists.

### Compatibility

- Redirected output remains line-based. Stdin, JSON, count, and file-list
  modes do not receive automatic headings or line numbers.
- `-h` suppresses automatic headings. `-0` disables automatic headings
  and line numbers; explicit `-n` remains supported.
- Filesystem paths, diagnostics, JSON path values, and NUL-delimited
  filenames retain their original paths.
- Source builds still require Rust 1.88 or newer.

## 0.1.0 — 2026-11-30

### Added

- Literal and regex search with case, word, line, and inversion options.
- Multiple patterns from arguments, files, and standard input.
- Recursive discovery with ignore rules, globs, file types, and size limits.
- Standard input search and target-path lists.
- Context lines, result limits, counts, filename output, and highlighting.
- JSON Lines output and search statistics.
- Parallel file search, path sorting, and cancellation.
- Local configuration with explicit CLI overrides.
- Configuration inspection and completion script generation for Bash,
  Zsh, Fish, and PowerShell.
- Property tests and CI for Windows, Linux, and macOS.
- Dual licensing under MIT OR Apache-2.0.

### Requirements

- Source builds require Rust 1.88 or newer.

### Limitations

- Search input must be valid UTF-8.
- Binary input is skipped by default. `--text` permits NUL bytes but
  still requires valid UTF-8.
- Interactive completion behavior has not been verified in every shell.
