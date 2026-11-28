# Performance

Performance measurements apply to specific inputs, commands, and environments.
They do not establish a general ranking of search tools.
The [recorded final results](#recorded-final-results) below contain the full numerical record for baseline `final-suite`.
This guide explains how to reproduce the workloads and interpret those results.

## Benchmark scope

| Harness | Dataset and measured operation |
|---|---|
| [repository.rs](../benches/repository.rs) | Child-process CLI search over generated ASCII files; startup, traversal, input, matching, and count output to null streams. |
| [source_tree.rs](../benches/source_tree.rs) | Child-process CLI search over a temporary snapshot of repository Rust files. |
| [literal.rs](../benches/literal.rs) | Public in-memory literal search, result allocation, and destruction. No CLI or filesystem reads. |
| [reader.rs](../benches/reader.rs) | Whole-line and experimental chunked fixed-string counters over buffered in-memory input. |

CLI harnesses check exact per-file counts, exit status, and stderr before timing.
Timed commands discard stdout and stderr, so these cases do not measure terminal rendering throughput.
Repeated warm-up and measurement runs use warm inputs; cold-cache performance is not controlled.

CLI and reader groups use 20 samples, a one-second warm-up, and a ten-second target measurement period.
Literal groups use 50 samples, a two-second warm-up, and a three-second measurement period.
Criterion can exceed the target period to collect sufficient samples.
Its point estimates and confidence intervals describe the sampled run, not guaranteed future latency.

## Datasets and comparison controls

Synthetic layouts contain 17,285,120 bytes and 524,288 ASCII lines each.
One layout uses a single file. The other uses 64 files with 8,192 lines each.
Every 64th line contains `Rust makes ownership explicit.`; other lines contain `Small steps build understanding.`.
Sparse literal and regex cases select 8,192 lines. Dense literal `.` selects every line.
The absent pattern selects no lines.

Mini-grep and ripgrep use one worker for a single file and one, two, or four workers for the directory.
GNU grep participates only in single-worker cases.
Filters are disabled consistently for these generated fixtures. Color is disabled and text mode is enabled.
Ripgrep also receives `--no-mmap` to use buffered input.
GNU grep uses `LC_ALL=C` and an equivalent POSIX extended expression for the ASCII regex workload.
These controls do not establish general regex or Unicode equivalence between the tools.

The recorded final source snapshot contained 41 files and 425,446 bytes.
It searched `Rust` literally and `\bRust\b` as a regex.
GNU grep participates only in literal source-tree comparison; equivalent Unicode word boundaries were not validated.
The harness prints snapshot size. Editing source files changes this dataset.
The historical snapshot has no separate immutable dataset artifact here; an exact rerun requires the same source contents.

## Recorded environment

These specifications were supplied for the earlier benchmark work. They are not a current machine inspection.

| Item | Recorded value |
|---|---|
| Processor | AMD Ryzen 7 5800H with Radeon Graphics; 8 cores, 16 logical processors. |
| Reported physical memory | 13.86 GiB. |
| Operating system | Windows 11 Home Single Language, version 10.0.26200, build 26200. |
| Rust compiler | rustc 1.99.1, commit `58cf8f9c3`, host `x86_64-pc-windows-msvc`, LLVM 23.1.1. |
| Cargo | 1.99.1, commit `5f94df478`. |
| Power plan | Balanced. |
| Comparison tools | ripgrep 15.2.0; GNU grep 3.0 from Git for Windows. |

The final result record does not capture all background activity or thermal conditions.
Use repeated measurements before attributing a small difference to code.

## Run the suite

Install Rust and the comparison tools first. Ensure `rg` is available through `PATH`.
GNU grep uses `GREP_BENCH_EXE` when set, or resolves `grep` through `PATH`.
On Windows, the Git for Windows executable can supply GNU grep.
These variables configure the benchmark harness, not mini-grep itself.

Terminal command (run from repository root; PowerShell):
```powershell
$env:GREP_BENCH_EXE = 'C:\Program Files\Git\usr\bin\grep.exe'
cargo bench --bench repository -- --test
cargo bench --bench source_tree -- --test
cargo bench --bench literal -- --test
cargo bench --bench reader -- --test
```

Record tool versions, source revision, printed dataset sizes, and conditions with each comparison.
Save a new baseline rather than overwriting the historical baseline.

Terminal command (run from repository root):
```powershell
cargo bench --bench repository -- --save-baseline review-baseline
cargo bench --bench source_tree -- --save-baseline review-baseline
cargo bench --bench literal -- --save-baseline review-baseline
cargo bench --bench reader -- --save-baseline review-baseline
```

After a controlled change, compare the same harness and dataset.

Terminal command (run from repository root):
```powershell
cargo bench --bench repository -- --baseline review-baseline
```

Criterion stores reports under `target/criterion`. A missing Gnuplot executable selects the Plotters backend.
Compilation time is not part of the measured search latency.

## Result interpretation

All 65 cases completed in the recorded final suite. This documentation task did not rerun them.
Ripgrep had lower estimates in most synthetic CLI cases.
GNU grep led the dense single-file case.
Mini-grep's four-worker source-tree estimates were slightly lower than ripgrep's on that small snapshot.
These source-tree times include startup and cannot establish engine-only throughput superiority.

Throughput divides dataset bytes by measured time. One MiB is 1,048,576 bytes.
ASCII and Unicode literal fixtures use different contents and patterns, so they do not isolate Unicode overhead.
The reader prototype omits production behavior and is not an alternative CLI mode.

See [memory management](performance.md#memory-management) for separately reported memory measurements.
See [optimization](performance.md#optimization-experiments) for earlier experiments; their baselines differ from `final-suite`.

## Memory management

mini-grep streams input, but it does not promise constant memory for every workload.
Memory depends on line length, context, loaded sources, candidate ordering, and active workers.

### Ownership and reuse

The [reader](../src/input/reader.rs) uses a 64 KiB buffered file reader and a growable vector for a complete line.
UTF-8 conversion transfers the vector into a `String`.
When the [executor](../src/execution/sequential.rs) no longer needs a line, it can recycle its string into the reader.
Clearing that vector retains capacity for subsequent lines.
This avoids repeated allocation on common discarded-line and count paths.
It does not remove every line allocation.

Selected output records own their text. Context retention can also retain owned lines.
The public literal helper instead borrows text slices and allocates result and span vectors.
These are different ownership contracts; see [search engine](search-engine.md).

### Resource bounds

| Resource | Bound or growth factor |
|---|---|
| Current line | Grows to the complete line length; no configured maximum. |
| Recycled capacity | Can retain capacity after a very long line. |
| Before context | Bounded by requested line count; line bytes remain variable. |
| Compiled patterns | Grows with pattern count and expression complexity. |
| Pattern files and path lists | Loaded before searching; size grows with source contents. |
| Sorted candidates | `--sort path` retains all candidate paths. |
| Worker queues | Job and per-file event queues each have capacity 16. |
| Parallel input state | Grows with active workers, their line buffers, and queued records. |

Queue bounds limit item count, not byte count.
A very large line can dominate memory in a single event.
Use [concurrency](architecture.md#concurrency) to understand the active scheduling window and backpressure.

### Peak working-set measurements

The Windows [measurement script](../scripts/measure-memory.ps1) runs five fresh release processes.
It obtains peak working set through Windows process memory counters and checks expected selected-line counts.
Working set measures resident process pages, including shared pages. It is not a count of Rust allocations.

The script requires a release executable and verified files under `target/profiling`.
It does not generate missing inputs.

| Invocation | Required input | Bytes | Expected selected lines |
|---|---|---:|---:|
| Default | `profile-input.txt` | 17,285,120 | 8,192 |
| `-Large` | `profile-input-large.txt` | 138,280,960 | 65,536 |
| `-LongLine` | `profile-input-long-line.txt` | 17,285,120 | 1 |

`-Large` and `-LongLine` are mutually exclusive.
The default input uses the synthetic short-line contents described in [performance](performance.md#datasets-and-comparison-controls).
The large input repeats that content eight times. The long-line input contains one matching line of the specified size.

Terminal command (run from repository root; after preparing the verified inputs):
```powershell
cargo build --locked --release --bin mini-grep
.\scripts\measure-memory.ps1
.\scripts\measure-memory.ps1 -Large
.\scripts\measure-memory.ps1 -LongLine
```

The [recorded memory results](#peak-memory) were developer-reported and separate from the final timing suite.
Median peak working set remained near 5.8 MiB for short-line inputs, including the eightfold input.
The single long line raised the median to about 38.3 MiB.
This supports line-length-dependent memory behavior on those inputs; it does not prove a universal upper bound.

### Heap profiling

The recorded Windows Performance Analyzer trace displayed 1,052 allocation records and about 0.323 MB of summed size.
Those values cover recorded process allocations, including startup and dependencies.
Summed allocation size is neither peak live heap size nor peak working set.
The trace alone does not establish a leak or identify every allocation as Rust-owned.

An experimental chunked counter exists only in [reader benchmarks](../benches/reader.rs).
It avoids retaining a complete line for its narrow counting task.
It lacks the production reader's full validation, context, cancellation, and rendering behavior.
See [optimization](performance.md#optimization-experiments) for its mixed timing results.

## Optimization experiments

Optimization follows correctness tests and profiling evidence.
The observations below describe earlier experiments. Their baselines are separate from the [final comparative suite](performance.md).

### Reuse the line allocation

An early sampled CPU trace showed the line-reading path under `read_until`, vector growth, and heap allocation.
These were inclusive stack samples: parent and child weights overlap.
They must not be added as independent costs or treated as exact wall-clock durations.

The implementation changed to recycle line storage when the executor no longer needs the text.
This reduced repeated allocation in common scanning paths.
The recorded sparse single-file estimate fell from 143.21 ms to 75.838 ms in a later comparison.
The corresponding directory estimates also decreased.
Ripgrep improved between those runs too, which shows environmental variation.
The full difference cannot be attributed to allocation reuse alone.

A later CPU trace showed fewer allocation-related samples and substantial remaining reading work.
This supported further reader experiments. It did not prove that file I/O was the only bottleneck.
Source: [reader recycling](../src/input/reader.rs) and [executor ownership](../src/execution/sequential.rs).

### Increase the buffered read capacity

The production reader uses 64 KiB capacity.
In a comparison against baseline `buffer-reuse`, the sparse single-file estimate changed from 79.984 ms to 64.793 ms.
Criterion reported a time change of about -17.4%.
The one-worker directory case improved by about 11.3%.
Two-worker and four-worker changes stayed within the reported noise threshold.
Ripgrep remained broadly stable in that comparison.

These results support the larger buffer for those sequential workloads.
They do not establish an optimal buffer size for every storage system or input shape.

### Evaluate chunked counting

[reader.rs](../benches/reader.rs) compares a complete-line counter with a chunked fixed-string prototype.
It tests short lines and one long line with a match at the start, at the end, or absent.
The [final reader table](#reader-experiment) records mixed results.
Chunking was slower for short lines and a match at the start, but faster for the absent long-line case.

The prototype has a narrow counting contract.
It omits production regex semantics, UTF-8 validation, binary policy, context, cancellation, and rendering.
It is not integrated into the CLI.
Its smaller line-storage requirement alone does not justify replacing the general reader.

### Deferred alternatives

Memory mapping remains unimplemented.
A file-backed mapping would require a safety review for concurrent file mutation and truncation.
Existing read-path samples do not demonstrate that mapping would improve the complete application.
No `--mmap` or `--no-mmap` option is accepted by mini-grep.

A dedicated literal-search backend is also not the current CLI path.
Literal CLI patterns are escaped and compiled through the regex backend.
Any replacement must preserve case, word, line, multiple-pattern, span, and empty-pattern behavior.

### Evaluate the next experiment

1. State the suspected cost and the workload that exposes it.
2. Save a baseline with checked outputs and a fixed dataset.
3. Change one coherent mechanism.
4. Run correctness and platform checks.
5. Compare repeated timings, memory, and the control tool.
6. Keep the change only when its measured benefit justifies its complexity.

Record confidence intervals and environmental uncertainty.
Do not combine measurements from different baselines into one claimed speedup.
See [testing](development.md#testing), [performance](performance.md), and [memory management](performance.md#memory-management).

## Recorded final results

Recorded baseline: `final-suite`. All **65 benchmark cases** completed in that run. These historical measurements were not rerun for this documentation update.

Times below are point estimates. Lower is better. CLI timings include process startup, discovery, reading, matching, and count output to null streams. Inputs were checked before timing.

Comparisons used ripgrep 15.2.0 and GNU grep 3.0 from Git for Windows. Workloads were timed sequentially in separate phases with warm inputs. Results are specific to these workloads.

### Synthetic files

Each layout contains **17,285,120 bytes and 524,288 ASCII lines**. The directory layout contains 64 files. Sparse literal and regex cases select 8,192 lines; dense literal selects every line.

All times are milliseconds.

| Workload | Layout | Workers | mini-grep | ripgrep | GNU grep |
|---|---|---:|---:|---:|---:|
| Sparse literal | Single file | 1 | 69.655 | 28.016 | 44.495 |
| Sparse literal | 64 files | 1 | 80.765 | 39.018 | 79.218 |
| Sparse literal | 64 files | 2 | 64.988 | 32.674 | N/A |
| Sparse literal | 64 files | 4 | 49.215 | 30.232 | N/A |
| No match | Single file | 1 | 74.140 | 26.343 | 71.965 |
| No match | 64 files | 1 | 76.701 | 34.889 | 100.410 |
| No match | 64 files | 2 | 63.434 | 28.829 | N/A |
| No match | 64 files | 4 | 46.999 | 25.593 | N/A |
| Dense literal | Single file | 1 | 61.330 | 54.486 | 44.590 |
| Dense literal | 64 files | 1 | 71.572 | 65.002 | 79.250 |
| Dense literal | 64 files | 2 | 59.717 | 44.177 | N/A |
| Dense literal | 64 files | 4 | 47.009 | 33.711 | N/A |
| Regex | Single file | 1 | 69.143 | 29.225 | 45.339 |
| Regex | 64 files | 1 | 80.518 | 38.721 | 84.369 |
| Regex | 64 files | 2 | 65.977 | 32.144 | N/A |
| Regex | 64 files | 4 | 47.410 | 28.252 | N/A |

GNU grep runs single-worker cases only. Its synthetic regex uses an equivalent POSIX expression for these ASCII inputs. Every case checks exact per-file counts, exit status, and stderr.

### Source tree

The snapshot contains **41 Rust files and 425,446 bytes**. Literal search uses `Rust`; regex search uses `\bRust\b`.

All times are milliseconds.

| Mode | Workers | mini-grep | ripgrep | GNU grep |
|---|---:|---:|---:|---:|
| Literal | 1 | 31.317 | 30.185 | 73.200 |
| Literal | 2 | 28.232 | 27.680 | N/A |
| Literal | 4 | 25.427 | 25.917 | N/A |
| Regex | 1 | 31.870 | 31.152 | N/A |
| Regex | 2 | 28.011 | 27.206 | N/A |
| Regex | 4 | 25.118 | 25.802 | N/A |

GNU grep is included only in literal source-tree search. Equivalent Unicode word-boundary behavior has not been validated for its regex mode. Changing Rust files changes this benchmark's dataset.

Ripgrep had the lowest estimates in most CLI comparisons. GNU grep led the dense single-file case. Mini-grep had slightly lower four-worker source-tree estimates. These results do not establish a general tool ranking.

### In-memory literal search

These results include search, result allocation, and result destruction. They exclude CLI startup and filesystem input. One mebibyte (MiB) is 1,048,576 bytes.

| Text | Lines | Input bytes | Time | Throughput |
|---|---:|---:|---:|---:|
| ASCII | 1,024 | 33,760 | 83.420 microseconds | 385.95 MiB/s |
| ASCII | 65,536 | 2,160,640 | 5.8174 ms | 354.20 MiB/s |
| Unicode | 1,024 | 86,560 | 239.307 microseconds | 344.95 MiB/s |
| Unicode | 65,536 | 5,539,840 | 12.3277 ms | 428.56 MiB/s |

ASCII and Unicode fixtures use different text and patterns. Their timings do not isolate Unicode overhead.

### Reader experiment

Each input contains 17,285,120 bytes. Both counters use a 64 KiB reader over in-memory input. All times are milliseconds.

| Input | Whole-line buffer | Chunked prototype |
|---|---:|---:|
| Short lines | 35.411 | 37.090 |
| Long line, match at start | 29.736 | 42.097 |
| Long line, no match | 40.252 | 30.162 |
| Long line, match at end | 33.559 | 30.592 |

The chunked counter remains experimental. It omits production regex, UTF-8 validation, binary policy, context, cancellation, and rendering.

### Peak memory

Latest developer-reported measurements use five fresh single-worker processes per input. They were not rerun with `final-suite`.

| Input | Input bytes | Median peak working set |
|---|---:|---:|
| Short lines | 17,285,120 | 5.750 MiB |
| Eightfold short-line input | 138,280,960 | 5.766 MiB |
| One long line | 17,285,120 | 38.270 MiB |

Working set includes private and shared resident pages. Long lines increase memory because the reader buffers a complete line.

The heap trace recorded **1,052 allocation records** and approximately **0.323 MB**, as displayed by WPA. These whole-process figures include startup and dependencies. They are distinct from peak working set and Rust-only allocation counts.
