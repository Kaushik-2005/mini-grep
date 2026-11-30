# Development

mini-grep uses stable Rust, edition 2024, with a minimum Rust version of 1.88.
The [manifest](../Cargo.toml) and lockfile define the package and dependency graph.
PowerShell 7 is required for the release packaging script.
GNU grep and ripgrep are needed only for comparative CLI benchmarks.

## Build and run

Terminal command (run from repository root):
```powershell
cargo build --locked
cargo run --locked -- --no-config -F -n -h Rust tests/fixtures/text/demo.txt
cargo build --locked --release --bin mini-grep
```

The demo search selects lines 2 and 4.
`--no-config` keeps repository examples independent of local settings.
See [release](development.md#source-installation) for installation on `PATH`.

## Coding and integration rules

Keep filesystem, parsing, matching, execution, and presentation responsibilities separate.
Default to private items. Use `pub(crate)` for internal sharing and expose only useful public APIs.
Use `Result` for recoverable input and I/O errors.
Preserve path context and the underlying error source.
Use safe Rust unless a narrow invariant and safety review justify otherwise.

Do not clone large buffers without measurement.
Keep queues bounded and forward errors during cancellation and shutdown.
Do not write directly to stdout from worker threads.
Treat line numbers, UTF-8 byte spans, native paths, and JSON compatibility as explicit contracts.

Add tests for changed behavior and meaningful boundary cases.
Use [testing](development.md#testing) for required checks.
Use [optimization](performance.md#optimization-experiments) before replacing a measured implementation with a more complex alternative.
When behavior changes, update its owning guide and [CLI contract](cli-contract.md) as appropriate.

This repository's tutoring workflow assigns implementation edits and verification commands to the human developer by default.
The assistant supplies code, reviews changes, and maintains documentation within the authorized scope.
Follow the repository's `AGENTS.md` instructions when using an assistant.

## Review and contribution workflow

1. Define the behavior change and affected module boundaries.
2. Implement one coherent change with relevant tests.
3. Run formatting, linting, and tests.
4. Review platform behavior and compatibility effects.
5. Update documentation and the changelog for user-visible changes.
6. Commit with a concrete prefix such as `feat:`, `fix:`, `docs:`, `add:`, or `nit:`.

Commit messages describe the change without milestone or module numbers.
Do not claim checks passed unless there is a recorded run.
Do not update historical performance tables from an unrelated test run.

## Profiling and packaging

The `profiling` Cargo profile inherits release optimization and retains debug information.
It disables symbol stripping for local profiling.

Terminal command (run from repository root):
```powershell
cargo build --locked --profile profiling --bin mini-grep
```

Windows Performance Recorder traces and Criterion reports belong under ignored generated-output directories.
Use [performance](performance.md), [memory management](performance.md#memory-management), and [release](development.md#release-and-distribution) for procedures and limitations.

The package uses `MIT OR Apache-2.0` licensing.
See [LICENSE-MIT](../LICENSE-MIT) and [LICENSE-APACHE](../LICENSE-APACHE).

## Testing

Tests check search semantics, CLI behavior, filesystem policy, output records, and failure handling.
The commands below are verification instructions. They were not rerun for this documentation-only change.

### Test layers

| Layer | Coverage and source |
|---|---|
| Search unit tests | Compilation, scopes, case rules, inversion, spans, and context in [search modules](../src/search/mod.rs). |
| Input unit tests | Empty input, LF/CRLF, invalid UTF-8, binary policy, recycling, and injected read failures in [input modules](../src/input/mod.rs). |
| Output unit tests | Formatting, invalid spans, JSON encodings, and injected writer failures in [output modules](../src/output/mod.rs). |
| CLI integration | Arguments, conflicts, exit status, result modes, and subprocess output in [cli.rs](../tests/cli.rs). |
| Discovery integration | Filters, nested paths, links, ordering, and partial errors in [discovery.rs](../tests/discovery.rs). |
| Stdin integration | Piped content, source reservation, output, and input failures in [stdin.rs](../tests/stdin.rs). |
| Configuration integration | Local settings, precedence, utilities, and malformed files in [config.rs](../tests/config.rs). |
| Public search API | Borrowed literal results and edge cases in [search.rs](../tests/search.rs). |
| Property tests | Generated text and span invariants in [search_properties.rs](../tests/search_properties.rs), plus pattern and glob unit properties. |

Property tests use generated cases and shrinking to reduce failures.
Search properties compare results with reference line selection and validate UTF-8 span boundaries.
Glob properties check ordering rules such as last matching override wins.
Preserve regression seeds and add a focused test when a failure exposes a missing case.

### Run local checks

Terminal command (run from repository root):
```powershell
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-features
```

Check generated Rust documentation with warnings treated as errors.

Terminal command (run from repository root; PowerShell):
```powershell
$env:RUSTDOCFLAGS = '-D warnings'
cargo doc --locked --no-deps --all-features
Remove-Item Env:RUSTDOCFLAGS
```

Run focused suites while developing, then run the complete checks before integration.

Terminal command (run from repository root):
```powershell
cargo test --locked --test cli
cargo test --locked --test discovery
cargo test --locked --test config
cargo test --locked --test stdin
```

### Edge cases and platform checks

Coverage includes empty files, empty patterns, repeated occurrences, Unicode, invalid UTF-8, binary content, and long lines.
It also covers native paths, embedded newlines in output paths, stdin, permission failures, and symbolic links.
Expected paths use native path construction. Do not hard-code slash direction or localized operating-system error text.

On macOS, `/var` and `/private/var` can identify the same temporary directory.
Configuration-path tests compare canonical parent locations and the expected filename.
Some macOS filesystems reject non-UTF-8 filenames with error 92 during fixture creation.
Selected fixture tests handle that specific condition; unexpected failures still fail the test.
In-memory native-path tests remain applicable.

Windows symlink fixture creation needs the required privilege or Developer Mode capability.
A privilege failure during fixture setup does not test mini-grep's link policy.
Do not weaken search assertions to conceal an unavailable fixture.

### Continuous integration

[ci.yml](../.github/workflows/ci.yml) runs formatting, Clippy, and rustdoc on stable Rust.
Its test matrix uses Windows, Linux, and macOS with stable Rust and Rust 1.88.0.
Each matrix job checks all targets and runs tests with the lockfile.
The developer reported these CI checks passing before this documentation task.

Benchmark executables compile under all-target checks, but comparative timing is separate from CI correctness tests.
Use the [benchmark smoke commands](performance.md#run-the-suite) to validate comparison-tool setup.
Use [release verification](development.md#release-and-distribution) to test packaged and extracted binaries.

## Release and distribution

The current source version is 0.2.0, in release preparation. It has not yet been published.
Its [changelog entry](../CHANGELOG.md) lists the terminal display and help changes.
Build 0.2.0 workflow artifacts from the final release commit and verify them before publishing its tag.
Keep the published download links below on v0.1.0 until v0.2.0 is available.

[mini-grep v0.1.0](https://github.com/Kaushik-2005/mini-grep/releases/tag/v0.1.0) was published on 2026-11-30.
It targets commit `7aa379bb7090a157885d3472378e3e3d2e6b81ba`.
The release provides four platform archives and four matching SHA-256 checksum files.
See the [changelog](../CHANGELOG.md) for its features and limitations.
The workflow builds artifacts; publishing those files to GitHub Releases is a separate manual step.
No crates.io package, WinGet package, or automatic installer is configured.

### Version and compatibility policy

[Cargo.toml](../Cargo.toml) owns the package version and minimum Rust version.
Update the changelog when preparing user-visible changes.
The [CLI compatibility contract](cli-contract.md) defines argument, exit-status, and JSON compatibility behavior.
The JSON schema has its own version, currently 1; it is distinct from the package version.
There is no automated release cadence or tag-triggered publishing policy in the current workflow.

### Source installation

Run this command from a source checkout. Rust and Cargo must be available.

Terminal command (run from repository root):
```powershell
cargo install --path . --locked --bin mini-grep
mini-grep --version
mini-grep --no-config -F -n -h Rust tests/fixtures/text/demo.txt
```

Cargo normally installs the executable into its installation root's `bin` directory.
With default Windows settings, this is `%USERPROFILE%\.cargo\bin`.
That directory must be on `PATH` to invoke `mini-grep` from another directory.
Custom Cargo installation settings can change the location.

### Binary downloads

Open the [published release](https://github.com/Kaushik-2005/mini-grep/releases/tag/v0.1.0) or use a platform link below.
Prebuilt binaries do not require Rust or Cargo.

| Platform | Archive | Checksum |
|---|---|---|
| Windows x64 | [ZIP](https://github.com/Kaushik-2005/mini-grep/releases/download/v0.1.0/mini-grep-0.1.0-x86_64-pc-windows-msvc.zip) | [SHA-256](https://github.com/Kaushik-2005/mini-grep/releases/download/v0.1.0/mini-grep-0.1.0-x86_64-pc-windows-msvc.zip.sha256) |
| Linux x64 | [tar.gz](https://github.com/Kaushik-2005/mini-grep/releases/download/v0.1.0/mini-grep-0.1.0-x86_64-unknown-linux-gnu.tar.gz) | [SHA-256](https://github.com/Kaushik-2005/mini-grep/releases/download/v0.1.0/mini-grep-0.1.0-x86_64-unknown-linux-gnu.tar.gz.sha256) |
| macOS Intel | [tar.gz](https://github.com/Kaushik-2005/mini-grep/releases/download/v0.1.0/mini-grep-0.1.0-x86_64-apple-darwin.tar.gz) | [SHA-256](https://github.com/Kaushik-2005/mini-grep/releases/download/v0.1.0/mini-grep-0.1.0-x86_64-apple-darwin.tar.gz.sha256) |
| macOS Apple Silicon | [tar.gz](https://github.com/Kaushik-2005/mini-grep/releases/download/v0.1.0/mini-grep-0.1.0-aarch64-apple-darwin.tar.gz) | [SHA-256](https://github.com/Kaushik-2005/mini-grep/releases/download/v0.1.0/mini-grep-0.1.0-aarch64-apple-darwin.tar.gz.sha256) |

1. Download the archive for your platform and its matching checksum file into the same directory.
2. Verify the archive's SHA-256 hash against that file before extraction.
3. Extract the ZIP on Windows or the tar.gz archive on Linux and macOS.
4. Retain the bundled documentation, licenses, notices, and build information.
5. Add the extracted directory containing `mini-grep.exe` or `mini-grep` to your user's `PATH`.
6. Open a new terminal and run `mini-grep --version`.

Release downloads contain the platform archive directly. They do not have the outer ZIP used by workflow artifact downloads.
GitHub's automatically generated source archives are source code, not prebuilt executables.
See [archive verification](#verify-a-downloaded-archive) for checksum and Windows extraction commands.

### CI and artifact targets

[Regular CI](../.github/workflows/ci.yml) checks stable and Rust 1.88.0 across Windows, Linux, and macOS.
See [testing](development.md#testing) for the matrix.

[release.yml](../.github/workflows/release.yml) runs manually through `workflow_dispatch`.
It builds and tests each binary on its native runner:

| Target | Runner | Archive |
|---|---|---|
| `x86_64-pc-windows-msvc` | `windows-2022` | ZIP |
| `x86_64-unknown-linux-gnu` | `ubuntu-22.04` | tar.gz |
| `x86_64-apple-darwin` | `macos-15-intel` | tar.gz |
| `aarch64-apple-darwin` | `macos-15` | tar.gz |

These are tested build targets, not a guarantee for every operating-system version or Linux runtime.
Workflow artifacts are retained for 14 days.
Files uploaded separately to the published release are not subject to that workflow retention period.
The developer reported all four artifact jobs passing and manually checked the downloaded Windows binary.

### Package contents and checks

[package-release.ps1](../scripts/package-release.ps1) requires PowerShell 7 and a matching native Rust host.
It packages an already-built target executable and previously generated dependency notices.
It refuses to overwrite an existing archive or checksum.

Each bundle contains the executable, project README, changelog, both project licenses,
third-party notices, all six Markdown guides under `docs/`, and `BUILD-INFO.txt`.
The Cargo source package also includes the complete `docs/` directory.
Build information records the target, source revision, lockfile hash, and tool versions.

The script extracts its own archive, checks file hashes, and tests the extracted executable.
Its probes cover version output, a matching search, and a no-match search.
The workflow also checks the demo fixture before packaging.

### Build a Windows archive locally

Install the notice generator once. Its `cli` feature is required for the executable.

Terminal command (run from repository root):
```powershell
cargo +stable install cargo-about --version 0.9.3 --locked --features cli
cargo +stable build --locked --release --all-features --bin mini-grep --target x86_64-pc-windows-msvc
cargo +stable about generate --locked --all-features --fail --output-file target/THIRD-PARTY-NOTICES.txt scripts/licenses.hbs
.\scripts\package-release.ps1 -Target x86_64-pc-windows-msvc
```

The local source revision defaults to `local`; CI supplies the checked-out revision explicitly.
Archives and checksums are written under `target/release-artifacts`.
Use a fresh output location or retain and relocate previous artifacts manually before another package run.

[about.toml](../about.toml) accepts MIT, Apache-2.0, and Unicode-3.0 licenses for the configured target graph.
Development dependencies are excluded from binary notices; build and transitive dependencies remain included.
[licenses.hbs](../scripts/licenses.hbs) renders dependency notices as plain text.
Generated notices are not a complete legal audit of operating-system runtime components.

### Verify a downloaded archive

Download the platform archive and its matching `.sha256` file from the [release](https://github.com/Kaushik-2005/mini-grep/releases/tag/v0.1.0).
For a workflow artifact instead, extract its outer GitHub artifact ZIP first to obtain those two files.
The following Windows example assumes both release files are directly in Downloads.

Terminal command (run from repository root; PowerShell):
```powershell
$grepArchive = Join-Path $env:USERPROFILE 'Downloads/mini-grep-0.1.0-x86_64-pc-windows-msvc.zip'
$grepExpected = ((Get-Content -LiteralPath "$grepArchive.sha256" -Raw) -split '\s+')[0]
$grepActual = (Get-FileHash -LiteralPath $grepArchive -Algorithm SHA256).Hash
if ($grepActual -ine $grepExpected) { throw 'Archive checksum mismatch.' }
$grepExtract = Join-Path $env:USERPROFILE ('Downloads/mini-grep-check-' + [guid]::NewGuid().ToString('N'))
Expand-Archive -LiteralPath $grepArchive -DestinationPath $grepExtract
$grepBinary = Join-Path $grepExtract 'mini-grep-0.1.0-x86_64-pc-windows-msvc/mini-grep.exe'
& $grepBinary --version
& $grepBinary --no-config --color=never -F -n -h Rust tests/fixtures/text/demo.txt
```

Use a destination that does not already contain an extraction.
The matching checksum detects corruption relative to that checksum file; it is not an independent signature.
Downloading or extracting an archive does not install the executable on `PATH`.

The workflow records build inputs but does not promise byte-identical archives across reruns.
Toolchain updates, runner images, and archive metadata can change outputs.
