# mini-grep documentation

These six files describe the current implementation. Planned and experimental behavior is marked explicitly.
The released CLI is v0.2.0. The optional TUI is available from the current source checkout and remains unreleased.
The writing follows Simplified Technical English principles without claiming formal ASD-STE100 compliance.

| Guide | Topics |
|---|---|
| [Architecture](architecture.md) | Components, dependencies, ownership, execution flow, concurrency, cancellation, design decisions, and unreleased TUI. |
| [CLI and compatibility contract](cli-contract.md) | Commands, options, examples, configuration, output, JSON schema, errors, exit status, and limitations. |
| [Search engine and input](search-engine.md) | Pattern compilation, Unicode, spans, context, buffered reading, binary detection, stdin, native paths, and filesystem discovery. |
| [Performance](performance.md) | Benchmark methodology, recorded environment, comparative results, memory management, profiling, and optimization experiments. |
| [Development](development.md) | Build procedures, coding standards, contribution workflow, tests, CI, releases, installation, and archive verification. |

## Consolidated sections

| Original subject | Current location |
|---|---|
| Architecture | [Architecture](architecture.md#architecture) |
| Concurrency | [Architecture](architecture.md#concurrency) |
| Design decisions | [Architecture](architecture.md#design-decisions) |
| Terminal interface: unreleased | [Architecture](architecture.md#terminal-interface-unreleased) |
| Interactive usage | [CLI and compatibility contract](cli-contract.md#interactive-search-unreleased) |
| CLI reference | [CLI and compatibility contract](cli-contract.md#cli-reference) |
| Configuration | [CLI and compatibility contract](cli-contract.md#configuration) |
| Output formatting | [CLI and compatibility contract](cli-contract.md#output-formatting) |
| Error handling | [CLI and compatibility contract](cli-contract.md#error-handling) |
| Limitations | [CLI and compatibility contract](cli-contract.md#limitations) |
| Search engine | [Search engine and input](search-engine.md#search-engine) |
| Input processing | [Search engine and input](search-engine.md#input-processing) |
| Filesystem discovery | [Search engine and input](search-engine.md#filesystem-discovery) |
| Performance | [Performance](performance.md#performance) |
| Memory management | [Performance](performance.md#memory-management) |
| Optimization experiments | [Performance](performance.md#optimization-experiments) |
| Development | [Development](development.md#development) |
| Testing | [Development](development.md#testing) |
| Release and distribution | [Development](development.md#release-and-distribution) |

This index is the sixth file. The CLI guide retains the existing compatibility contract.
See the [project README](../README.md) for an introduction.
See [performance results](performance.md#recorded-final-results) for the recorded final benchmark tables.

## Maintenance

Update the owning guide when implementation behavior changes. Keep source references and section links current.
Keep full result tables in one location and link to them from related sections.
Document measured results separately from assumptions and planned work.
