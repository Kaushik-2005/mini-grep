# Search engine

The search subsystem owns pattern semantics and context selection.
It does not open files or render output.

## Pattern compilation

[PatternMatcher](../src/search/pattern.rs) compiles all patterns before input search starts.
Regex mode is the default. Literal mode escapes regex metacharacters before compilation.
Both CLI modes therefore use the [regex adapter](../src/search/regex.rs).
`regex-syntax` parses expressions before word or whole-line scope is applied.
This prevents expression structure from changing the scope wrapper's meaning.

Case-sensitive substring matching is the default.
Smart case examines all pattern strings. Any uppercase character makes the complete pattern set case-sensitive.
Multiple patterns combine with OR. Inversion applies to that combined decision.
An invalid expression produces a pattern error before search records are written.
Backreferences and look-around expressions are unsupported by the current regex engine.

Matching receives one line at a time, without its LF or CRLF ending.
Expressions cannot match across input lines. Whole-line matching anchors the complete stripped line.
Word matching uses Unicode-aware boundary checks.
No Unicode normalization or locale-specific collation is applied.

## Match records and offsets

[MatchSpan](../src/search/result.rs) stores zero-based UTF-8 byte offsets with an exclusive end.
Valid spans stay within the line and use UTF-8 character boundaries.
Line numbers are one-based. Displayed columns are one-based byte positions, not character or screen-cell positions.

Each compiled pattern produces non-overlapping matches independently.
The combined span list is sorted by start and end. Identical ranges are removed.
Different patterns can still produce overlapping ranges.
An empty pattern produces zero-width matches at character boundaries.
Span counts can include these matches; match-only output skips empty spans.

Selection and span extraction are separate operations.
An inverted selected line has no matching spans. Context lines also carry no match spans.
Ordinary output prints each selected line once, even when it contains several occurrences.
See [output formatting](cli-contract.md#output-formatting) for highlighting and count records.

## Public borrowed helper

The public [literal search helper](../src/search/literal.rs) is a separate, simple in-memory API.
`search(pattern, text)` returns borrowed `LineMatch` records with allocated span vectors.
Each record's text slice borrows the original input. The results cannot outlive that input.
The pattern is needed only during matching and can be dropped after the call.
The helper does not expose the CLI's complete regex or configuration behavior.

## Context and selection limits

[ContextSelector](../src/search/context.rs) stores preceding lines and tracks following context.
Overlapping groups merge. A line is emitted once. Gaps produce a group-break event.
The before-context buffer is bounded by a line count, not by bytes.

The [sequential executor](../src/execution/sequential.rs) applies per-input and global selection limits.
These limits count selected lines. They do not count occurrences or context lines.
Following context can continue after the limit, without adding further selected lines.
Context is enabled only for ordinary line output.

## Validation

[Search integration tests](../tests/search.rs) cover the public helper.
[Property tests](../tests/search_properties.rs) check line selection and UTF-8 span boundaries against reference behavior.
Pattern and context unit tests cover scopes, inversion, multiple patterns, empty matches, and merged groups.
See [testing](development.md#testing) for the complete validation strategy.

## Input processing

Input adapters turn filesystem bytes or stdin into validated text.
They preserve read errors and keep matching independent of I/O.

### Buffered line processing

[reader.rs](../src/input/reader.rs) opens files with a 64 KiB `BufReader`.
The classified line iterator uses `read_until` to collect a complete line in a reusable byte vector.
It checks binary policy before UTF-8 conversion.
It removes LF and a preceding CR. A final CR without LF remains part of the text.
Empty input produces no lines. A trailing LF does not create an extra line.

A successful read becomes an owned `String` without a separate byte-buffer copy.
The executor can return this string to the reader after use.
Recycling clears its contents and retains its capacity.
Output events and context retention can keep ownership instead of recycling immediately.
See [memory management](performance.md#memory-management) for these bounds.

The reader validates UTF-8 for each complete line.
Invalid UTF-8 is a recoverable input error. A partial line from a failed read is not emitted as a successful line.
Already emitted complete lines remain available.

### Binary policy

[binary.rs](../src/input/binary.rs) uses a NUL byte as a binary heuristic.
By default, a NUL in the current line stops that input without an operational error.
The current line is not emitted. Earlier output remains.
This is a heuristic, not a complete file-format detector.

`--text` disables this NUL check. It does not disable UTF-8 validation or enable transcoding.
A NUL-containing line can therefore be searched with `--text` if its bytes are otherwise valid UTF-8.
An early binary stop can prevent a final count record from being emitted.

### Standard input

[stdin.rs](../src/input/stdin.rs) supplies the locked standard input stream.
Terminal output labels it `(standard input)`. JSON identifies it with `source.kind = "stdin"`.
The label is not used as a filesystem path.

An explicit target `-` searches stdin. An omitted target uses stdin when piped, subject to source reservation.
Stdin can supply searchable content, patterns, or a path list, but only one role per invocation.
It is always processed sequentially.

Cancellation checks occur before read operations.
They cannot interrupt an operating-system read that is already blocked.
See [cancellation](architecture.md#cancellation).

### Pattern and path sources

[patterns.rs](../src/input/patterns.rs) reads UTF-8 patterns, one per line.
It removes line endings but does not trim other whitespace.
An empty file supplies no patterns. A blank line supplies an empty pattern.
Pattern-source errors stop setup before search output.

[paths.rs](../src/input/paths.rs) reads line-delimited paths.
It removes LF and an associated CR, ignores empty entries, and preserves whitespace, `#`, and duplicates.
It rejects NUL bytes. Unix paths retain native bytes; other platforms require UTF-8 path-list entries.
Relative entries resolve from the current working directory, not the list file's directory.
An entry `-` names a literal file. Path lists cannot represent paths containing LF.
All listed targets are loaded before searching.

See [filesystem discovery](search-engine.md#filesystem-discovery) for filters applied to these targets.

## Filesystem discovery

Discovery produces candidate file paths and recoverable errors.
It does not read searchable content or format results.
Source: [walker.rs](../src/discovery/walker.rs), [filters.rs](../src/discovery/filters.rs), and [ignore.rs](../src/discovery/ignore.rs).

### Traversal and ignore rules

The walker uses `ignore::WalkBuilder` with explicitly configured filters.
Directories are traversed but are not returned as searchable file records.
Hidden files and directories are excluded unless `--hidden` is set.

Supported local rules are `.ignore`, `.gitignore`, and `.git/info/exclude`.
Git rules do not require a Git repository. Parent-directory and global Git ignore discovery are disabled.
Nested ignore files apply within the walked tree.
The `ignore` crate resolves rule precedence; explicit glob overrides take priority over ignore-file selection.

`--no-ignore` disables all supported ignore files.
`--no-ignore-vcs` disables Git ignore rules but retains `.ignore`.
Neither option implicitly includes hidden paths.
Unreadable ignore files can produce diagnostics while other files remain searchable.

### Path filters

| Filter | Rule |
|---|---|
| Globs | Repeat `-g`. A leading `!` excludes. The last matching override wins. |
| Positive globs | Restrict eligible files to included paths. |
| Exclusion-only globs | Exclude matches without requiring a positive glob. |
| File types | `--type` selects built-in types; `--type-not` excludes types. Exclusions win. |
| Depth | The supplied root has depth zero. |
| Size | Files at or below `--max-filesize` bytes qualify. Metadata failures are errors. |

Glob matching is case-sensitive. Basename patterns such as `*.rs` can match nested files.
A rooted pattern such as `/src/*.rs` uses the traversal root as its base.
Explicit file roots also receive glob, type, and size checks.
This extra check avoids the walker's root-file filter bypass.

### Symbolic links

Discovered symbolic links are skipped by default.
An explicit symbolic-link root requires `-L` or `--follow`.
Following links can expose broken-link and directory-cycle errors.
These errors preserve results from other files and require exit status 2.

Paths that refer to the same file through different aliases remain independent candidates.
Discovery does not deduplicate files by identity or canonicalize every path.
Following links therefore does not guarantee that file contents are searched only once.

### Native paths and ordering

Paths remain `PathBuf` values through discovery and execution.
Normal terminal display can replace invalid text bytes. JSON and Unix NUL output preserve more path information.
See [filename formatting](cli-contract.md#filenames).

Default discovery is incremental. `--sort path` first collects all candidates and then sorts native paths.
Sorting is platform-dependent. It is not a universal Unicode or locale order.
Duplicate paths remain present. Sorting increases memory use and delays the first search result.
Discovery errors encountered during collection are reported before sorted file processing.

`--files` uses the same candidate filtering without reading file contents.
`--files-from` supplies roots through [path-list processing](search-engine.md#pattern-and-path-sources).

### Platform validation

[Discovery integration tests](../tests/discovery.rs) cover nested files, rule combinations, links, native paths, and partial failures.
Windows symlink creation requires an appropriate system capability.
Some macOS filesystems reject non-UTF-8 fixture names before mini-grep runs.
Tests handle that specific fixture-creation limitation while retaining in-memory path-byte checks.
