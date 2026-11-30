# mini-grep

mini-grep is a standalone Rust command-line tool for local text search.
It searches UTF-8 files, directory trees, and standard input.
It supports regular expressions, literal patterns, structured output, and parallel file search.
The project teaches Rust through modular design, correctness tests, and measured performance work.

## Status and supported platforms

**[mini-grep v0.1.0](https://github.com/Kaushik-2005/mini-grep/releases/tag/v0.1.0)** was released on 2026-11-30.
See the [changelog](CHANGELOG.md) for release notes.
The CLI includes JSON Lines output, statistics, local configuration, and shell completion generation.
CI checks Windows, Linux, and macOS with stable Rust and Rust 1.88.0.

A manual workflow builds binary archives for Windows x64, Linux x64, macOS Intel, and macOS Apple Silicon.
The published release contains all four archives and their SHA-256 checksum files.
Release assets remain available independently of the workflow artifacts' 14-day retention period.
Package-manager distribution is not configured.
See [release and distribution](docs/development.md#release-and-distribution).

The current source is **0.2.0**, in release preparation. It includes automatic terminal headings and line numbers,
cyan headings, green line numbers, cleaner displayed paths, and shorter help.
Version 0.2.0 is not yet published. These changes are not included in the v0.1.0 downloads linked below.
See the [current CLI guide](docs/cli-contract.md#cli-reference) for details.

## Features

- Regex and literal matching with Unicode-aware case options, word matching, whole-line matching, and inversion.
- Multiple patterns from arguments, UTF-8 files, or stdin.
- Recursive discovery with local ignore rules, globs, file types, depth limits, and size limits.
- Context lines, per-input and global result limits, and quiet searches.
- Full-line, match-only, count, path-list, and file-enumeration output.
- Line numbers, byte columns, headings, highlighting, and NUL filename separators.
- JSON Lines records and optional search statistics.
- Stdin search and line-based target-path lists.
- Bounded parallel execution, path sorting, and Ctrl+C cancellation.
- Recoverable file diagnostics and graceful handling of closed stdout pipes.
- Local JSON configuration and completion generation for Bash, Zsh, Fish, and PowerShell.

See the [CLI guide](docs/cli-contract.md#cli-reference) for options, conflicts, and exact behavior.

## Installation

### Download a binary

Open the **[v0.1.0 release](https://github.com/Kaushik-2005/mini-grep/releases/tag/v0.1.0)**.
Download the archive for your platform and its matching `.sha256` file.
Verify the checksum, extract the archive, and add the executable's directory to `PATH`.
Prebuilt binaries do not require Rust or Cargo.

See [binary downloads and verification](docs/development.md#binary-downloads) for platform links and instructions.

### Build from source

Source builds require **Rust 1.88 or newer** with Cargo. Stable Rust is recommended.
The package uses Rust edition 2024.

Install from a source checkout.

Terminal command (run from repository root):
```powershell
cargo install --path . --locked --bin mini-grep
mini-grep --version
```

Ensure Cargo's binary directory is on `PATH` to use `mini-grep` from any directory.
With default settings, this is `%USERPROFILE%\.cargo\bin` on Windows or `$HOME/.cargo/bin` on Unix-like systems.
Downloaded archives require manual extraction and `PATH` setup.
See [installation and archive verification](docs/development.md#release-and-distribution) for details.

## Quick start

Search the included fixture for literal text and print line numbers without filenames.

Terminal command (run from repository root, after installation):
```powershell
mini-grep --no-config -F -n -h Rust tests/fixtures/text/demo.txt
```

Expected output (illustrative):
```text
2:Rust makes ownership explicit.
4:Rust rewards careful design.
```

During development, replace `mini-grep` with `cargo run --locked --`.
The examples use `--no-config` to avoid changes from local settings.

Search Rust files recursively with context.

Terminal command (run from repository root):
```powershell
mini-grep --no-config -n -C 1 --type rust 'Result<' src
```

Write JSON Lines records with a statistics summary.

Terminal command (run from repository root):
```powershell
mini-grep --no-config --json --stats Rust tests/fixtures/text/demo.txt
```

Search piped text.

Terminal command (run from repository root; PowerShell):
```powershell
'Rust', 'Go' | mini-grep --no-config -n Rust -
```

List candidate Rust files without searching their contents.

Terminal command (run from repository root):
```powershell
mini-grep --no-config --files --type rust src
```

## Commands and configuration

| Command | Purpose |
|---|---|
| `mini-grep [OPTIONS] <PATTERN> [PATH]` | Search with one positional pattern. |
| `mini-grep [OPTIONS] (-e <PATTERN> \| -f <FILE>)... [PATH]` | Search with explicit pattern sources. |
| `mini-grep --files [OPTIONS] [PATH]` | Enumerate candidate files. |
| `mini-grep config show [--no-config]` | Print resolved configuration defaults. |
| `mini-grep config path` | Print the local configuration path as encoded JSON. |
| `mini-grep completions <SHELL>` | Generate a shell completion script. |
| `mini-grep --help` | Display common options and examples. |
| `mini-grep --help-all` | Display every option, grouped by purpose; available in the current source. |

Search accepts at most one positional target. Use `--files-from` for multiple roots.
With no target, search uses piped stdin or the current directory when stdin is a terminal.
Stdin reserved for patterns cannot also supply search content.
`-h` hides filenames; `--help` displays common help.
In the current source, file-search results shown in a terminal use filename headings and line numbers automatically.
Redirected results retain line-based formatting. JSON, count, and file-list modes keep their existing formats.

An optional `.mini-grep.json` in the working directory supplies `threads`, `color`, and `sort` defaults.
Explicit CLI values override the file. `--no-config` bypasses it.
See [configuration](docs/cli-contract.md#configuration) for the file format and precedence.

| Exit status | Meaning |
|---|---|
| `0` | A requested result exists, or a utility succeeds. |
| `1` | No requested result exists. |
| `2` | A usage or operational error occurs. |

Recoverable file errors preserve successful results and return status 2.
See [error handling](docs/cli-contract.md#error-handling) for quiet mode, cancellation, and broken-pipe exceptions.

## Design and limitations

The application connects parsing, discovery, input, matching, execution, and output through structured records.
Pure search logic performs no filesystem or terminal I/O.
Workers reuse the sequential processor, and one coordinator writes output.
See [architecture](docs/architecture.md) for module responsibilities and execution diagrams.

Content must be UTF-8. `--text` disables NUL-based binary detection but does not enable other encodings.
Matching operates on individual lines. Columns and match spans use UTF-8 byte offsets.
The reader buffers complete lines, so a very long line can increase memory use substantially.

See [search and input processing](docs/search-engine.md) and [known limitations](docs/cli-contract.md#limitations).

## Performance

The recorded comparison suite covers synthetic files, a source-tree snapshot, in-memory matching, and reader experiments.
It compares mini-grep with ripgrep and GNU grep where the tested behavior is comparable.
Results depend on the workload and include CLI startup costs in subprocess cases.

See [performance results and methodology](docs/performance.md) for the full tables, reproduction commands, memory measurements, and optimization evidence.

## Development and tests

Run these checks before integrating a change.

Terminal command (run from repository root):
```powershell
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-features
```

Tests cover matching, input, discovery, configuration, output, errors, and parallel execution.
Windows symbolic-link tests require the appropriate system capability.
See [development](docs/development.md) for contribution rules, test strategy, CI, profiling, and packaging.

## Planned work

- Optional terminal user interface that reuses the search engine.
- Optional local indexing.
- Broader workload coverage and further measured performance improvements.

These features are not implemented. See the [planned TUI design](docs/architecture.md#terminal-interface-planned) and [limitations](docs/cli-contract.md#limitations).

## Documentation

Start with the [documentation index](docs/README.md).

| Guide | Topics |
|---|---|
| [Architecture](docs/architecture.md) | Components, concurrency, cancellation, and design decisions. |
| [CLI and compatibility](docs/cli-contract.md) | Commands, configuration, output, errors, and limitations. |
| [Search engine and input](docs/search-engine.md) | Matching, Unicode, input processing, and filesystem discovery. |
| [Performance](docs/performance.md) | Benchmarks, memory, profiling, and optimization experiments. |
| [Development](docs/development.md) | Builds, tests, contribution workflow, CI, and releases. |

## License

Licensed under **MIT OR Apache-2.0**.
See [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE).
Binary bundles include generated third-party dependency notices.
