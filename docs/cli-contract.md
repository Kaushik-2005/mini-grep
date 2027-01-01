# CLI and compatibility contract

The released CLI contract in this guide describes mini-grep 0.2.0.
The separately marked [interactive section](#interactive-search-unreleased) describes unreleased source-checkout behavior.
Automatic terminal formatting, expanded color styling, display-path cleanup, and `--help-all` are changes for 0.2.0.
The published v0.1.0 archives retain their original formatting and help behavior.

## Search invocation

Search accepts:

- `mini-grep [OPTIONS] <PATTERN> [PATH]`
- `mini-grep [OPTIONS] (-e <PATTERN> | -f <FILE>)... [PATH]`
- `mini-grep --files [OPTIONS] [PATH]`

Utility commands must appear as the first argument:

- `mini-grep config show [--no-config]`
- `mini-grep config path`
- `mini-grep completions <SHELL>`

Supported completion shells are bash, zsh, fish, and powershell.

Use a leading separator to search for a utility name:
mini-grep -- config show searches for config in the file show.

-h hides filenames. --help displays common options and examples.
--help-all displays all options, grouped by purpose. Both help forms exit successfully without searching.

## Interactive search (unreleased)

The current source checkout provides `mini-grep interactive [PATH]` when built with `--features tui`.
This command is absent from published v0.2.0 archives, the WinGet package, and the v0.2.0 Git tag.

Terminal command (run from repository root):
```powershell
cargo run --locked --features tui -- interactive src
```

`interactive` must be the first argument after the executable.
`PATH` is one file or directory and defaults to the current directory.
An empty path, `-`, additional paths, and search flags are rejected.
The session requires terminal stdin and stdout. It does not accept piped search content.
The parser provides `interactive --help` even when the `tui` feature is disabled.
Starting the session without that feature returns status 2 with a rebuild instruction.

### Query, results, and preview

The query is a case-sensitive regular expression with the shared matcher's default options.
Word and whole-line matching are not enabled. An empty query clears results instead of matching every line.
Discovery uses the default ignore, hidden-file, and symbolic-link policies.
The session does not load `.mini-grep.json` or accept ordinary CLI search and formatting flags.
See [matching](search-engine.md#search-engine) and [discovery](search-engine.md#filesystem-discovery) for shared rules.

Typing or deleting a character clears the previous report and schedules a search after approximately 200 ms without another edit.
Enter requests a search without that delay. A previous worker must finish cancellation before a new worker starts.
Old search and preview responses do not replace the current query or selection.
Search results arrive as a completed report, with up to 200 matching lines in discovery order.
The status indicates when additional matches exist. This limit is not a configurable CLI option.

The first result is selected automatically. Up and Down stop at the result boundaries.
Selection loads a preview with up to three lines before and after the selected line.
Preview reads the current file; it is not a snapshot of content at search time.
A read failure or a selected line that no longer exists produces a preview error.
Result selection and the preview's selected line have visual emphasis; individual regex matches are not highlighted.

| Key | Behavior |
|---|---|
| Character input | Append text to the query. |
| Backspace | Remove the last Unicode scalar value, if present. |
| Enter | Request an immediate search. |
| Up / Down | Select the previous or next result. |
| Esc | Exit the session with status 0. |
| Ctrl+C | Request cancellation and exit with status 2. |

The query editor does not support cursor movement or selection within the query.
Binary detection and UTF-8 validation apply to input and previews.
Look-around and backreferences remain unsupported.
Full-line buffering means the result and preview line limits are not fixed memory bounds.

### Interactive failures and exit status

Pattern errors appear in the status area. Editing the query can start a new search after an error.
Recoverable file errors retain successful results and report an error count plus the first diagnostic.
These in-session failures do not close the interface or determine the eventual exit status.
Esc returns status 0 even when the last query has no matches or reported a search error.
Ctrl+C and fatal initialization or terminal failures return status 2.
There is no interactive no-match exit status 1.
Terminal cleanup is attempted before waiting for worker shutdown; blocked operating-system I/O can delay completion.

See [TUI architecture](architecture.md#terminal-interface-unreleased) and [manual validation](development.md#interactive-terminal-validation).

## Exit status

The following search status rules apply to the released CLI. Interactive status rules are listed above.

| Status | Meaning |
|---|---|
| 0 | Search selected a result, or a utility completed successfully |
| 1 | Search selected no results |
| 2 | Usage or operational error |

Recoverable file errors preserve successful output and return status 2.

Quiet mode stops early. Errors already encountered take precedence over
a selected result. It does not report errors in inputs that were never
processed.

A closed stdout pipe is handled without a panic. It returns status 0
unless an earlier operational error requires status 2. Diagnostic
write failures return status 2.

## JSON Lines

--json writes compact UTF-8 JSON objects to stdout. Each completed
record ends with LF. Diagnostics remain plain text on stderr.

Every search record has:

- schema_version: integer, currently 1.
- type: string identifying the record.

Per-input records also have source. A run-wide summary has no source.

JSON object field order is not significant.

### Source identity

A file source has kind: "file" and an encoded path.
Stdin has kind: "stdin" and no path.

Encoded paths contain encoding and value:

| Encoding | Value |
|---|---|
| utf8 | String |
| unix_bytes | Array of byte values |
| windows_utf16 | Array of UTF-16 code units |
| platform_bytes | Array of platform-specific byte values |

Native encodings preserve paths that cannot be represented as UTF-8.
They do not promise portability between operating systems.

A file named (standard input) remains a file source.

### Record types

| Type | Additional fields |
|---|---|
| begin | None |
| line | line_number, selected, text, spans |
| match | line_number, text, start, end |
| count | count, unit |
| path | None |
| group_break | None |
| summary | Statistics fields described below |

begin marks the start of input processing. It does not establish that
the input was fully read, contained a match, or completed successfully.
There is no per-input end record.

Line numbers are one-based integers. Line text excludes its line ending.

A line record contains the full line. Each span contains start and
end. Offsets are zero-based UTF-8 byte offsets with an exclusive end.

Context lines have selected: false and empty spans.

A match record contains only the matched substring. Its offsets refer
to the original full line. Match-only output omits zero-width matches.

Count values are decimal strings. Units are selected_lines or
matches.

--files --json emits path records without searching file contents.

### Presentation and failures

JSON ignores terminal presentation settings: line numbers, columns,
filename visibility, headings, color, and NUL filename separators.
Existing conflicts between CLI options still apply.

Quiet mode suppresses every JSON record.

Completed records remain valid when a later input fails. An output
failure can leave an incomplete final record. Consumers must check the
exit status and must not treat begin as evidence of completion.

## Statistics

--stats conflicts with quiet mode and file enumeration.

Human-readable statistics go to stderr. With --json, statistics are
one final summary record on stdout.

Counters describe work performed, including work before a recoverable
error or early exit:

| Field | Meaning |
|---|---|
| inputs_started | Input attempts, including failed file opens |
| inputs_with_selected_lines | Inputs with at least one selected line |
| selected_lines | Selected lines processed before stopping |
| matches | Match spans on selected lines |
| errors | Recoverable discovery, open, and read errors |

Stdin counts as one input. Context-only lines do not increase selection
counters. Inverted selections have no match spans.

Discovery failures do not count as started inputs. Zero limits skip
input processing. An input that fails after producing selections
retains those measurements.

Counters saturate at u128::MAX.

JSON counters and elapsed_nanoseconds are decimal strings.
The terminal summary reports elapsed_seconds with six decimal places.

Elapsed time starts after CLI parsing and configuration validation.
It is captured before writing the summary and performing final flushes.

Fatal setup errors, cancellation, and output failures can terminate
without a summary.

## Local configuration

The optional file is .mini-grep.json in the current working directory.
Parent directories and user-wide locations are not searched.

Supported settings are:

| Setting | Values | Built-in default |
|---|---|---|
| threads | Positive integer fitting usize | 1 |
| color | auto, always, never | auto |
| sort | none, path | none |

Precedence is:

1. Explicit CLI option.
2. Local configuration value.
3. Built-in default.

Explicit CLI values override the file even when they equal built-in
defaults. Omitted or null file settings leave built-in defaults in place.

A missing file is allowed. Invalid UTF-8, malformed JSON, unknown or
duplicate fields, invalid setting values, and other read failures
return status 2.

--no-config skips loading the file.

config show prints resolved defaults as one JSON document.
config show --no-config prints built-in defaults.

config path prints the expected absolute path as an encoded-path JSON
document. It does not load the file.

Inspection commands do not create configuration files. Help, version,
and completion generation do not load configuration.

## Compatibility rules

JSON schema version 1 freezes existing field names, types, units,
offset meanings, and record semantics.

New fields and record types may be added without changing the schema
version. Consumers must ignore unknown fields and skip unknown record
types.

Removing or renaming fields, changing field types, or changing existing
meanings requires a new schema version.

Configuration names, value meanings, and precedence must not change
silently. New settings must preserve existing configuration behavior.
Older binaries can reject settings introduced by newer versions.

Existing CLI flag meanings, utility names, and exit-status policies
must not change silently. Intentional breaking changes require release
notes and a documented migration path.

Completion tests verify script generation and expected content.
Interactive behavior in each target shell requires separate validation.

## CLI reference

Use `mini-grep --help` for common options and examples.
Use `mini-grep --help-all` for the full grouped reference, including advanced options.
Options omitted from common help remain supported and available in shell completions.
Both help forms bypass local configuration loading.
Use `--version` or `-V` for the package version.
`-h` hides filenames; it does not display help.

### Commands and arguments

| Form | Behavior |
|---|---|
| `mini-grep [OPTIONS] <PATTERN> [PATH]` | Search one optional positional target. |
| `mini-grep [OPTIONS] (-e <PATTERN> \| -f <FILE>)... [PATH]` | Search with explicit pattern sources. |
| `mini-grep --files [OPTIONS] [PATH]` | List candidate files without searching their contents. |
| `mini-grep config show [--no-config]` | Print resolved configuration defaults as JSON. |
| `mini-grep config path` | Print the absolute local configuration path as encoded JSON. |
| `mini-grep completions <SHELL>` | Generate bash, zsh, fish, or powershell completion text. |

Utility names must be the first argument. `mini-grep -- config show` searches for `config` in the file `show`.
There is at most one positional target. Use repeated `--files-from` sources for multiple roots.
Patterns must be UTF-8. File paths use native operating-system strings.

Without a target, search uses piped stdin or the current directory when stdin is a terminal.
If stdin supplies patterns, the omitted search target becomes the current directory.
An explicit target `-` means stdin. An entry `-` inside a path list means a literal filename.

### Matching

| Option | Effect |
|---|---|
| `-F`, `--fixed-strings` | Treat patterns as literal text. Regex is the default. |
| `-i`, `--ignore-case` | Use Unicode-aware case-insensitive matching. |
| `-S`, `--smart-case` | Ignore case unless any pattern contains an uppercase character. |
| `-w`, `--word-regexp` | Require word boundaries around a match. |
| `-x`, `--line-regexp` | Require a match across the complete line. |
| `-v`, `--invert-match` | Select lines that match none of the patterns. |
| `-e`, `--regexp PATTERN` | Add a pattern; repeat as needed. |
| `-f`, `--file FILE` | Read UTF-8 patterns, one per line; `-` reads stdin. |

Patterns combine with OR before inversion. An empty pattern is valid.
An empty pattern file adds no patterns. A blank line adds an empty pattern.
See [search semantics](search-engine.md) for spans and zero-width matches.

### Discovery and input

| Option | Effect |
|---|---|
| `--hidden` | Include hidden files and directories. |
| `--no-ignore` | Disable supported ignore-file rules. |
| `--no-ignore-vcs` | Disable Git rules while retaining `.ignore` rules. |
| `-g`, `--glob GLOB` | Add a path override; prefix with `!` to exclude. Later matching overrides win. |
| `--type TYPE` | Include a built-in file type; repeat to include more. |
| `--type-not TYPE` | Exclude a built-in type; exclusions take precedence. |
| `-L`, `--follow` | Follow symbolic links. Broken links and loops can produce errors. |
| `--max-depth DEPTH` | Limit traversal depth; the root has depth zero. |
| `--max-filesize BYTES` | Include files up to this size, inclusive. Supply an integer without unit suffixes. |
| `--files` | List filtered candidate paths. |
| `--files-from FILE` | Read target paths, one per line; repeat or use `-` for stdin. |
| `--text` | Disable NUL-based binary detection. UTF-8 validation still applies. |

Path lists preserve whitespace and duplicates. Empty entries are ignored.
Relative entries resolve from the current directory. Newline-containing paths cannot be represented in a path list.
See [discovery](search-engine.md#filesystem-discovery) and [input processing](search-engine.md#input-processing).

### Context, limits, and execution

| Option | Effect |
|---|---|
| `-A`, `--after-context NUM` | Include following context lines. |
| `-B`, `--before-context NUM` | Include preceding context lines. |
| `-C`, `--context NUM` | Set both context counts. Explicit `-A` or `-B` overrides its respective side. |
| `-m`, `--max-count NUM` | Limit selected lines in each input. |
| `--max-results NUM` | Limit selected lines across the search. |
| `-j`, `--threads NUM` | Set worker count; default is 1. Zero is invalid. |
| `--sort none\|path` | Keep discovery order or collect and sort candidate paths. Default is `none`. |
| `-q`, `--quiet` | Suppress records and stop after a selected line. |

Limits count selected lines, not occurrences or context lines. Zero limits skip search work.
Following context can continue after the selected-line limit.
Quiet searches and global result limits use sequential execution. Stdin also uses sequential execution.
Context is used for ordinary line output; count, path, and match-only modes do not render context.

### Output and configuration

| Option | Effect |
|---|---|
| `-n`, `--line-number` | Print one-based line numbers. |
| `--column` | Print one-based byte columns and line numbers. |
| `-H`, `--with-filename` | Include filenames; this is the default. |
| `-h`, `--no-filename` | Omit filenames from line and count records. |
| `--heading` | Group line or match-only records beneath filenames. |
| `-0`, `--null` | Use NUL filename separators in supported terminal records. |
| `-l`, `--files-with-matches` | Print paths with selected lines. |
| `--files-without-match` | Print paths with no selected lines. |
| `-c`, `--count` | Print selected-line counts per input. |
| `--count-matches` | Print match-span counts per input. |
| `-o`, `--only-matching` | Print each nonempty matching span. |
| `--color auto\|always\|never` | Select terminal color policy; default is `auto`. |
| `--json` | Write JSON Lines records instead of terminal records. |
| `--stats` | Write search counters and elapsed time. |
| `--no-config` | Ignore `.mini-grep.json` for this invocation. |

See [output formatting](cli-contract.md#output-formatting) for records and [configuration](cli-contract.md#configuration) for precedence.

### Conflicts and exit status

`-i` conflicts with `-S`. `-w` conflicts with `-x`.
`-H` conflicts with `-h`. `--heading` conflicts with `-h` and `-0`.
Path-only, count, and match-only result modes are mutually exclusive.
`--count-matches` and `-o` conflict with inversion.
`--stats` conflicts with `-q` and `--files`.
`--files` rejects content-search options, patterns, context, and selection limits.
Stdin cannot supply patterns, path lists, and searchable content simultaneously.

JSON ignores human formatting settings. Existing argument conflicts still apply before output selection.
Invalid argument combinations return status 2.

| Status | Meaning |
|---|---|
| 0 | The requested result mode selected a result, or a utility succeeded. |
| 1 | The search selected no results. |
| 2 | A usage or operational error occurred. |

For `--files-without-match`, a path without matching lines is a selected result.
Recoverable errors take precedence over successful results, including errors encountered before a quiet-mode match.
Broken-pipe behavior is specified in [error handling](cli-contract.md#error-handling).

### Examples

Terminal command (run from repository root):
```powershell
mini-grep --no-config -F -n -h Rust tests/fixtures/text/demo.txt
mini-grep --no-config -e Rust -e ownership src
mini-grep --no-config -g '*.rs' --sort path -j 4 Rust src
mini-grep --no-config -C 1 --json Rust tests/fixtures/text/demo.txt
mini-grep --no-config --files --type rust src
mini-grep --no-config -- '-needle' notes.txt
```

The last example requires a user-created `notes.txt` file.
The [compatibility contract](cli-contract.md) defines stable command and JSON behavior.
Source: [argument syntax](../src/cli/args.rs), [validation](../src/cli/config.rs), and [utility dispatch](../src/cli/mod.rs).

## Configuration

mini-grep reads an optional `.mini-grep.json` file from the current working directory.
It does not search parent directories or the home directory.
There is no application environment-variable configuration layer or custom `--config` path option.
Source: [file loader](../src/config/file.rs), [CLI merge](../src/cli/mod.rs), and [utility commands](../src/cli/commands.rs).

### Format and defaults

The file must be a UTF-8 JSON object.
Only these fields are supported:

| Field | Accepted value | Built-in default | CLI override |
|---|---|---|---|
| `threads` | Positive integer | `1` | `-j`, `--threads` |
| `color` | `"auto"`, `"always"`, `"never"` | `"auto"` | `--color` |
| `sort` | `"none"`, `"path"` | `"none"` | `--sort` |

File: `.mini-grep.json` in the working directory
```json
{
  "threads": 4,
  "color": "auto",
  "sort": "path"
}
```

Every field is optional. Missing or `null` fields retain built-in defaults.
Unknown fields, duplicate fields, invalid types, zero threads, and unsupported enum values are errors.
Comments and trailing commas are not supported JSON syntax.
A missing file is allowed. Other read failures and malformed configuration stop the invocation.

### Precedence

1. An explicit CLI value wins.
2. A supplied configuration field overrides its built-in default.
3. Otherwise, the built-in default applies.

An explicit CLI value equal to the built-in default still overrides the file.
For example, `-j 1` overrides a configured value of 4.
`--no-config` bypasses loading the file entirely, including malformed contents.
Search help and version output do not require valid configuration.

Configuration supplies only defaults for the three supported settings.
It does not supply patterns, targets, ignore rules, or output result modes.
The [CLI reference](cli-contract.md#cli-reference) owns the remaining option defaults and behavior.

### Utilities

Terminal command (run from repository root):
```powershell
mini-grep config show
mini-grep config show --no-config
mini-grep config path
```

`config show` prints the resolved `threads`, `color`, and `sort` settings as one JSON document.
With `--no-config`, it prints built-in defaults.
It is not a dump of every search option.

`config path` prints an absolute path using the tagged path-encoding representation.
It does not read or validate that file, so it also works when the file is malformed or absent.
These utilities do not create or modify configuration files.
Their JSON output is a standalone document, not a versioned search event stream.

Utility commands must come first in the argument list.
Use `config show --no-config`, rather than placing `--no-config` before `config`.
See the [compatibility contract](cli-contract.md) for utility grammar and path encodings.

## Output formatting

Output adapters receive structured execution events. They do not decide which text matches.
Source: [terminal.rs](../src/output/terminal.rs), [json.rs](../src/output/json.rs), [color.rs](../src/output/color.rs), and [stats.rs](../src/output/stats.rs).

### Terminal records

Filenames are included by default.
For ordinary line and match-only file searches, terminal stdout automatically enables headings and line numbers.
`-h` suppresses filename headings while retaining automatic line numbers.
`-0` disables these automatic defaults; explicit `-n` still enables line numbers.
Stdin, redirected output, JSON, counts, file lists, and enumeration do not receive automatic headings or line numbers.
Explicit `--heading` and `-n` retain their existing behavior where applicable.
`--column` adds line numbers and one-based byte columns.
Selected-line fields use `:`. Context-line fields use `-`.
Separated context groups use a `--` record.

| Mode | Record content |
|---|---|
| Default | Selected full lines and requested context. |
| `-o` | Each nonempty match span; offsets refer to the original line. |
| `-c` | Selected-line count per input. |
| `--count-matches` | Match-span count per input. |
| `-l` | Each path with a selected line. |
| `--files-without-match` | Each path with no selected lines. |
| `--files` | Each candidate file path, without searching. |
| `-q` | No result records. |

`--heading` prints a filename before that input's visible line or match-only records.
Headers appear lazily; an input without visible records does not receive an empty heading.
Blank lines separate visible input groups.
Heading formatting does not replace count or path records.

### Filenames

Ordinary terminal output uses path display formatting, which can replace non-UTF-8 bytes.
Readable filenames and headings omit a leading current-directory component, such as `./` or `.\`.
This applies to line prefixes, counts, and path lists as well as headings.
Filesystem access, diagnostics, JSON path values, and NUL-delimited filenames retain their original paths.
Absolute paths, parent-directory components, dot-prefixed names, and a standalone `.` remain intact.
`-h` omits filenames from line and count records. `-H` explicitly includes them.
These flags do not turn path-listing records into content records.

`-0` replaces the filename separator with NUL in supported records.
Path-only records terminate with NUL. Content records still terminate with LF.
On Unix, NUL filename output writes native path bytes.
On other platforms, this terminal encoding requires a lossless UTF-8 path; unrepresentable paths produce an output error.
Use JSON for explicit native-path encoding.

NUL output does not change path-list input syntax.
See [input processing](search-engine.md#input-processing) for that limitation.

### Highlighting and terminal compatibility

`--color auto` enables highlighting for a suitable terminal stream.
`always` forces it. `never` disables it.
Filename headings use cyan ANSI sequences. Line numbers, including context-line numbers, use green.
Columns, separators, count values, and ordinary filename prefixes remain plain.
Matching nonempty spans use bold red ANSI sequences.
Context text and empty spans have no match highlight.
The color writer validates byte spans before slicing UTF-8 text.

The stream adapter uses `anstream`. Redirected output under automatic policy does not receive forced match colors.
Raw line text is not a terminal-sanitization format; control characters can affect terminal display.
Prefer machine-readable output when consuming untrusted content programmatically.

### JSON Lines and statistics

`--json` writes compact UTF-8 objects, one completed record per LF.
It uses a plain writer and ignores terminal color, heading, filename, line-number, column, and NUL presentation settings.
Argument conflicts remain enforced before rendering.
Quiet mode suppresses JSON result records too.

The current schema version is 1. Events include `begin`, `line`, `match`, `count`, `path`, `group_break`, and `summary`.
Paths use tagged encodings. Stdin has its own source kind.
Counts use decimal strings where the schema represents `u128` values.
A `begin` record does not prove that an input completed successfully.
No per-input end record is emitted.

The [CLI compatibility contract](cli-contract.md#json-lines) owns field definitions and compatibility rules.
Consumers must not depend on object field order.
An I/O failure can leave an incomplete final record.

With `--stats`, terminal summaries go to stderr. JSON summaries go to stdout.
Counters track inputs started, inputs with selected lines, selected lines, match spans, and recoverable errors.
Elapsed time excludes writing the summary and the final flush.
Context lines do not increase selected-line or match counters.
Statistics are optional and can be incomplete when a fatal failure stops the run.
See [error handling](cli-contract.md#error-handling) for broken pipes and partial results.

## Error handling

[AppError](../src/error.rs) preserves operation context and underlying error sources.
[app.rs](../src/app.rs) determines recovery policy. [main.rs](../src/main.rs) handles fatal diagnostics and exit status.

### Error boundaries

| Boundary | Examples | Policy |
|---|---|---|
| Syntax and validation | Unknown option, invalid count, conflicting flags. | Stop with status 2; clap can print usage. |
| Setup | Invalid configuration, unreadable pattern source, invalid regex, invalid path list. | Stop before searching inputs. |
| Discovery | Missing root, traversal failure, unreadable ignore file, link loop. | Report and continue eligible inputs; final status 2. |
| File input | Open failure, read failure, invalid UTF-8. | Keep prior records and continue other inputs; final status 2. |
| Cancellation | Ctrl+C cancellation request. | Stop cooperatively with status 2. |
| Output | Failed write or flush. | Stop; apply broken-pipe policy when appropriate. |
| Diagnostics | Failed stderr write. | Stop with status 2. |
| Worker setup | Thread creation or worker coordination failure. | Stop scheduling and terminate with an operational error. |

Production paths use `Result` for ordinary failures.
Contextual variants retain the path and `io::Error` for file operations.
Pattern, configuration, signal, and worker errors retain their underlying causes.
Do not replace these errors with a generic string that loses their source.

### Partial results and diagnostics

Recoverable failures do not retract stdout records already written.
A failed input does not prevent other eligible inputs from producing results.
Plain-text diagnostics go to stderr, including during JSON output.
Fatal application diagnostics use the `mini-grep:` prefix.
Underlying operating-system wording can vary by platform and language.

An error encountered before a quiet-mode match still requires status 2.
Quiet mode stops early, so it cannot report errors in unprocessed inputs.
Default binary skipping is a policy decision, not an operational error.

Optional statistics count discovery errors in the application and file open/read errors at the execution boundary.
This avoids counting one propagated failure twice.
Partial input counters remain available after recoverable failures.
Fatal setup, cancellation, or output failures do not guarantee a final summary.

### Broken pipes and termination

A closed stdout pipe is handled without a panic.
It returns status 0 unless an earlier operational error already requires status 2.
This permits consumers to stop reading results early.
A diagnostic stream failure requires status 2 even when stdout closes normally.

The first Ctrl+C requests cancellation. A second Ctrl+C exits immediately with status 2.
Cooperative shutdown can wait for blocked operating-system I/O.
See [concurrency](architecture.md#cancellation) for worker cleanup and polling.

The [CLI reference](cli-contract.md#conflicts-and-exit-status) defines normal success and no-result statuses.
[Testing](development.md#testing) describes failure-injection and platform coverage.

## Limitations

These constraints describe the current implementation.
They are not all defects, and no completion date is promised for planned features.

### Search and input

- Content must be UTF-8. There is no transcoding or arbitrary-byte search mode.
- `--text` disables NUL detection but retains UTF-8 validation.
- Matching is line-based. Regex expressions do not span multiple input lines.
- Backreferences and look-around are unsupported.
- Unicode normalization and locale-specific collation are not applied.
- Columns use byte positions, not Unicode characters, grapheme clusters, or terminal cells.
- A complete line is buffered. Very long lines can require substantial memory.
- Pattern files and path lists are loaded before searching.
- Path lists cannot represent filenames containing LF and do not accept NUL-delimited input.

See [search engine](search-engine.md), [input processing](search-engine.md#input-processing), and [memory management](performance.md#memory-management).

### Filesystem and execution

- Search accepts one positional target. Multiple roots require path-list sources.
- Parent-directory and global Git ignore discovery are disabled.
- File aliases are not deduplicated by identity.
- Path sorting uses native platform order and collects all candidate paths.
- Queue bounds limit event counts, not total bytes.
- Quiet mode, stdin, and global result limits use sequential execution.
- Cancellation cannot reliably interrupt an operating-system I/O call already in progress.

See [filesystem discovery](search-engine.md#filesystem-discovery) and [concurrency](architecture.md#concurrency).

### Output and compatibility

- Ordinary terminal path display can replace non-UTF-8 bytes.
- Non-Unix NUL terminal path output requires lossless UTF-8; JSON provides tagged native-path encodings instead.
- Raw text can contain terminal control characters.
- JSON has no per-input completion record. A `begin` record does not prove successful completion.
- An output failure can leave an incomplete final JSON record.
- Fatal failures do not guarantee a statistics summary.
- Binary skipping can preserve earlier results without producing a final count record.

See [output formatting](cli-contract.md#output-formatting), [error handling](cli-contract.md#error-handling), and the [CLI contract](cli-contract.md).

### Unimplemented and experimental features

The optional TUI is implemented in the source checkout and remains unreleased.
No index, memory-mapped input, timeout option, input encoding option, or `--type-list` command is implemented.
Proposed names in planning material are not accepted CLI options.
The chunked reader is a benchmark-only counting prototype, not a selectable production reader.
See [interactive search](#interactive-search-unreleased) and [optimization experiments](performance.md#optimization-experiments).

Configuration supports only local `threads`, `color`, and `sort` defaults.
There is no configuration inheritance, environment override layer, or custom config-path option.
See [configuration](cli-contract.md#configuration).

[v0.2.0 release assets](https://github.com/Kaushik-2005/mini-grep/releases/tag/v0.2.0) provide platform archives and checksums.
Temporary workflow artifacts expire after 14 days; published release assets do not use that retention period.
WinGet distributes the released Windows x64 CLI. Cargo can install it from the v0.2.0 Git tag.
Automatic GitHub Release publication, crates.io publication of this project, and archive signatures are not configured.
Source packages and binary archives include all six documentation files under `docs/`.
See [release](development.md#release-and-distribution).

### Evidence limits

Performance results cover recorded workloads and conditions, not every platform or dataset.
Source-tree contents change as the repository grows.
Memory figures are developer-reported Windows measurements, separate from the final timing suite.
Selected non-UTF-8 filesystem fixtures cannot run where the filesystem rejects those names.
Windows symlink tests depend on system capability.

Use [performance](performance.md) and [testing](development.md#testing) to assess these limits.
