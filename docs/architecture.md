# Architecture

mini-grep is a local text-search CLI. It has no server, account system, or cloud dependency.
The binary composes filesystem input, pure matching logic, execution, and output adapters.

## Components

| Component | Responsibility | Source |
|---|---|---|
| Entry point | Start the application, print fatal diagnostics, and choose exit status. | [main.rs](../src/main.rs) |
| Library surface | Declare modules and expose the application and small search API. | [lib.rs](../src/lib.rs) |
| Application | Resolve inputs, compile patterns, select execution, and coordinate output. | [app.rs](../src/app.rs) |
| CLI | Parse syntax, validate combinations, and dispatch utilities. | [cli](../src/cli/mod.rs) |
| Configuration | Read and validate the local JSON settings file. | [config](../src/config/file.rs) |
| Discovery | Produce filtered candidate paths and traversal errors. | [discovery](../src/discovery/walker.rs) |
| Input | Read lines, patterns, path lists, and stdin. | [input](../src/input/mod.rs) |
| Search | Compile patterns, select lines, produce spans, and manage context. | [search](../src/search/mod.rs) |
| Execution | Search inputs sequentially or with workers; collect optional counters. | [execution](../src/execution/mod.rs) |
| Output | Convert structured events into terminal records or JSON Lines. | [output](../src/output/mod.rs) |
| Errors | Preserve operation context and underlying causes. | [error.rs](../src/error.rs) |

## Execution flow

Diagram: `docs/architecture.md`
```mermaid
flowchart TD
    Main[main] --> Parse[CLI and local configuration]
    Parse --> Utility[Config or completion utility]
    Parse --> Setup[Load pattern sources and path lists]
    Setup --> Compile[Compile PatternMatcher]
    Compile --> Discover[Discover candidate paths]
    Compile --> Stdin[Standard input]
    Discover --> Execute[Sequential executor or worker pool]
    Stdin --> Execute
    Execute --> Read[Buffered input and validation]
    Read --> Select[Pattern matching and context selection]
    Select --> Events[Structured execution events]
    Events --> Render[Terminal or JSON adapter]
    Execute --> Counters[Optional statistics]
    Counters --> Render
    Render --> Exit[Flush and choose exit status]
```

This diagram describes logical flow. Reading and matching repeat for each line.
Configuration and pattern failures stop setup before search output starts.
Recoverable discovery or file errors preserve successful results from other inputs.

## Interfaces and ownership

`cli::config::Config` contains validated settings. It does not contain formatted records.
Discovery yields `Result<PathBuf, AppError>` values. Input turns bytes into validated line text.
`PatternMatcher` receives text and returns selection decisions or byte spans.
`ExecutionEvent` carries owned records across execution and output boundaries.
The output coordinator writes records. Workers never write directly to stdout.

The public `search(pattern, text)` helper returns `LineMatch` values that borrow the input text.
The CLI uses compiled matchers and owned execution records instead.
See [search ownership](search-engine.md) and [allocation reuse](performance.md#memory-management).

## Dependency boundaries

Search logic does not depend on clap, directory traversal, or terminal rendering.
The application depends on each subsystem and controls their lifecycle.
The input reader shares the execution cancellation token; this is an actual cross-module dependency.
Do not interpret the logical flow as a strictly acyclic Rust import graph.

| Dependency | Role |
|---|---|
| `clap`, `clap_complete` | Argument parsing and completion generation. |
| `ignore` | Traversal, ignore rules, globs, and built-in file types. |
| `regex`, `regex-syntax` | Matching and syntax-aware expression wrapping. |
| `crossbeam-channel`, `ctrlc` | Bounded worker communication and cancellation signals. |
| `anstream` | Terminal stream handling for color output. |
| `serde`, `serde_json` | Configuration and structured output. |
| `criterion`, `proptest` | Development-only benchmarks and property tests. |

The [manifest](../Cargo.toml) defines the exact dependency requirements.
The [design decisions](architecture.md#design-decisions) explain trade-offs.
TUI, indexing, and memory mapping are not implemented.

## Concurrency

The application chooses execution policy. Both execution paths use the same per-input search implementation.
Source: [app.rs](../src/app.rs), [sequential.rs](../src/execution/sequential.rs), and [parallel.rs](../src/execution/parallel.rs).

### Scheduling

`-j 1` is the default. More workers enable file-level parallelism.
The application uses sequential execution for stdin, quiet searches, and searches with a global result limit.
These paths avoid distributed early-stop and result-budget ambiguity.

The parallel executor creates a fixed number of scoped worker threads.
It does not create a thread for every file.
The compiled matcher is shared through borrowed access within the thread scope.
Jobs carry shared path ownership and a sender for that file's events.

Diagram: `docs/architecture.md`
```mermaid
flowchart LR
    Candidates[Candidate iterator] --> Coordinator[Coordinator]
    Coordinator --> Jobs[Bounded job channel: 16]
    Jobs --> W1[Worker]
    Jobs --> W2[Worker]
    W1 --> E1[Per-file event channel: 16]
    W2 --> E2[Per-file event channel: 16]
    E1 --> Drain[Drain in candidate order]
    E2 --> Drain
    Drain --> Output[Single output adapter]
```

The active scheduling window follows the worker count.
Each worker calls the sequential file processor and sends owned execution events.
Optional statistics and a completion result travel through the same per-file channel.

### Ordering and backpressure

The coordinator drains pending inputs in candidate order.
A later file can finish first, but its records wait for earlier inputs.
This keeps each input's records together and prevents worker output from interleaving.
Default candidate order still depends on traversal. `--sort path` sorts candidates before scheduling.

Each job channel and per-file event channel has capacity 16.
Workers block when their event channel is full.
Slow stdout therefore propagates backpressure through the coordinator to workers.
Waiting for an early file can also block later workers with full queues.
This is the cost of ordered delivery.

Queue capacities bound event counts, not bytes.
One event can contain a very long line. Memory also grows with worker count and context retention.
See [memory bounds](performance.md#memory-management).

### Cancellation

[cancel.rs](../src/execution/cancel.rs) provides a shared atomic cancellation token.
The first Ctrl+C requests cancellation. Processing checks the token between operations.
The coordinator polls event reception at 25 ms intervals to notice cancellation.
This interval does not guarantee total shutdown latency.

A second Ctrl+C exits immediately with status 2.
Cooperative cancellation produces `mini-grep: operation cancelled` when diagnostics remain writable.
An existing blocking read or output operation can delay cooperative shutdown.
Worker shutdown drops channels and joins scoped threads.

Fatal coordinator failures stop scheduling and request cancellation.
Recoverable file errors are forwarded and do not discard successful results from other inputs.
See [error handling](cli-contract.md#error-handling) for status precedence and diagnostic failures.

## Design decisions

These decisions describe the current implementation and its observed trade-offs.
They do not authorize changes to the CLI compatibility contract.

| Decision | Rationale | Cost or alternative |
|---|---|---|
| Separate parsing from validated configuration. | Keep clap syntax outside execution and pure search. | Requires an explicit conversion and conflict validation step. |
| Compile patterns once before searching. | Detect invalid expressions before results and reuse compiled state. | Pattern setup can allocate before input work starts. |
| Use the regex backend for CLI literals. | Share Unicode case and scope behavior across matching modes. | A dedicated literal backend could reduce some costs but must preserve semantics. |
| Keep a small borrowed public literal helper. | Provide deterministic in-memory search with clear lifetimes. | It is not the complete CLI search API. |
| Read complete UTF-8 lines. | Make regex matching, context, and full-line rendering consistent. | One very long line can require substantial memory. |
| Recycle line allocations where possible. | Reduce allocation costs observed in profiling. | Owned events and context can prevent immediate reuse. |
| Detect NUL before decoding. | Skip likely binary content without treating it as a UTF-8 failure. | This heuristic can skip valid UTF-8 text containing NUL. |
| Preserve native path types. | Avoid requiring UTF-8 filenames for ordinary filesystem access. | Output formats need explicit path-encoding policies. |
| Use the `ignore` crate. | Share maintained traversal, ignore, glob, and type behavior. | Explicit roots and ignore-file failures need additional handling. |
| Use fixed scoped workers and bounded channels. | Bound active work and propagate backpressure. | Item bounds do not bound total queued bytes. |
| Drain files in candidate order. | Keep records grouped and avoid worker stdout interleaving. | A slow earlier file can delay completed later files. |
| Keep quiet and global-limit execution sequential. | Preserve a clear early-stop and shared-budget policy. | These modes do not gain file-level parallelism. |
| Collect candidates for path sorting. | Provide predictable native-path order. | Memory grows with candidate count; first output is delayed. |
| Keep partial results after file errors. | A failed input should not erase useful successful output. | Consumers must check status 2 and stderr. |
| Use versioned JSON Lines. | Support incremental consumers and explicit path encodings. | Consumers must handle partial final records and unknown additive fields. |
| Use one local JSON configuration file. | Keep discovery and precedence simple. | No parent, home-directory, or environment-based configuration merging. |
| Generate release notices from the locked dependency graph. | Include dependency license texts in binary archives. | This is not a legal audit of all platform runtime components. |

### Deferred approaches

The chunked reader remains a benchmark prototype because it lacks the general reader's contract.
Memory mapping requires safety analysis and demonstrated benefit before implementation.
TUI and indexing are planned, optional subsystems; neither exists in the current binary.
No server or web interface is part of the product design.

See [architecture](architecture.md) for component boundaries, [optimization](performance.md#optimization-experiments) for measurements,
and [limitations](cli-contract.md#limitations) for unsupported behavior.
For new decisions, record the problem, chosen behavior, alternatives, evidence, and compatibility effect here.

## Terminal interface: planned

The current application has no terminal user interface (TUI).
It does not accept an `interactive` command, and it has no `src/tui` module or TUI dependency.
The current interface is the [CLI](cli-contract.md#cli-reference).

### Intended boundaries

The following design is a proposal, not implemented behavior.
A future TUI should be optional and feature-gated.
The basic CLI should build without TUI dependencies.

| Proposed component | Responsibility |
|---|---|
| `src/tui/mod.rs` | Start the terminal session and connect the search engine. |
| `src/tui/state.rs` | Store the query, result selection, scrolling, and status. |
| `src/tui/events.rs` | Translate terminal input and search events into state changes. |
| `src/tui/view.rs` | Render state without implementing matching or filesystem traversal. |

The TUI should reuse validated search options and structured events.
It should not duplicate regex, ignore, input, or context logic.
The current application-to-output integration would need an explicit adapter before this is possible.
Existing event types are implementation details, not a promised stable TUI API.

### Event flow and state

A future session could accept keyboard events, query changes, search results, and cancellation notices.
Query changes should cancel obsolete work and distinguish old results from current-query results.
Result delivery should remain bounded so slow rendering cannot grow memory without limit.

Navigation keys, preview behavior, query syntax, and result limits are undecided.
No key bindings or terminal requirements are promised here.
Terminal raw mode and alternate-screen state must be restored on normal exit and errors.

### Required validation before implementation is advertised

- A CLI-only build excludes optional TUI dependencies.
- Query changes do not display stale results as current results.
- Navigation and selection remain valid for empty and changing result sets.
- Cancellation and output backpressure do not leak workers.
- Terminal state is restored after failures and Ctrl+C.
- Windows, Linux, and macOS terminal behavior is tested.

See [architecture](architecture.md), [concurrency](architecture.md#concurrency), and [limitations](cli-contract.md#limitations).
