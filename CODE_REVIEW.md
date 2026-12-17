# Code Review — `deps_filter` (Rust)

**Scope:** all 19 Rust files / 1,597 LOC (`src/main.rs` + `libDepParser4rs` submodule)
**Method:** code-review-graph for structure (74 nodes, 1,138 edges) + full source read + `cargo check` + empirical runtime reproduction
**Verdict:** the tool **panics on every run** (exit 101) before doing any work. Several correctness bugs sit underneath it.

---

## Status: fixes applied

All P0/P1/P2 findings are fixed and verified at runtime. P3 items were left
alone by choice (see "Deferred" below).

| # | Finding | Status |
|---|---|---|
| 1 | `#[tokio::main]` + `reqwest::blocking` ⇒ panic on every run | **Fixed** — `main` is synchronous; the `Future` policy builds its own runtime |
| 2 | `<exclusion>` entries reported as dependencies | **Fixed** — depth-aware parser; covered by `exclusions_are_not_reported_as_dependencies` |
| 3 | Four dropped `Result`s (export + IPC) | **Fixed** — all four propagate; IPC failures log a warning |
| 4 | `-f csv` wrote nothing | **Fixed** — three CSV files mirroring the xlsx sheets |
| 5 | Any `.xml` treated as a POM | **Fixed** — only files named `pom.xml` |
| 6 | `-p coro` silently ran single-threaded | **Fixed** — real smol-based coro backend |
| 7 | `pool.rs` panicked on a malformed POM | **Fixed** — no unwrap; uses the shared helper |
| 8 | `futures.rs` panicked on an empty directory | **Fixed** — channel capacity `max(1)` |
| 9 | Backends disagreed on parse errors | **Fixed** — all route through `concurrency::common::parse_one`; verified identical output |
| 10 | One OS thread per POM file | **Fixed** — batched to ~one thread per core |
| 11–13 | `.unwrap()` panics (`canonicalize`, `file_name`, `to_str`) | **Fixed** — errors propagated |
| 14 | Failed export still exited 0 | **Fixed** — `main` propagates; non-zero exit |
| 15 | `wincall.rs` stdout `unwrap()` panic | **Fixed** — `Command::status()` only |
| 16 | PowerShell path injection | **Fixed** — path passed as a separate argument |
| 17 | HTTP client with no timeout | **Fixed** — one pooled client, 10s timeout |
| 18 | Hardcoded IPC URL | **Fixed** — `DEPS_FILTER_IPC_URL` env var, same default |
| 19 | `#![allow(unused)]` hid 203 warnings | **Fixed** — all three removed; 0 warnings now |
| 20 | O(n·m) filter with 2 allocations per comparison | **Fixed** — filter sets tokenized once |
| 21 | Substring section matching in `filter.ini` | **Fixed** — exact section names |
| 22 | Dead functions | **Fixed** — removed 2 duplicate dead functions |

Also added: 6 regression tests (`libDepParser4rs/tests/parser_regression.rs`),
`#![deny(clippy::all)]` on both crate roots, `.gitlab-ci.yml`
(fmt + clippy + test), and clippy/fmt enforcement in the pre-commit hook.

### Logging and test coverage (follow-up pass)

Every error and warning path now logs a message that names **what** happened,
**which** file or dependency it concerns, and **what** the consequence is, so a
failure can be located without re-running under a debugger:

| Situation | Message |
|---|---|
| Unreadable directory entry | `failed to read a directory entry under '<dir>': <err>. This entry was skipped, so the report may be incomplete.` |
| Unresolvable POM path | `failed to resolve the absolute path of '<file>': <err>. This POM file was skipped, so the report may be incomplete.` |
| Unparseable POM | `could not parse the POM file '<file>': <err>. Its dependencies are missing from the report.` |
| Incomplete dependency | `ignored an incomplete dependency: group_id='<g>', artifact_id='<a>'. Both coordinates are required; the entry was skipped.` |
| Skipped files summary | `<n> POM file(s) could not be parsed and were skipped. The dependency list is incomplete.` |
| IPC unavailable | `could not report the <what> over IPC: <err>. The report itself is unaffected.` |
| Filter file unreadable | `cannot read filter file <path>: <err>` |
| Report written | `wrote '<path>' with <n> unconfirmed, <n> confirmed and <n> rejected dependencies` |

The run reads as a narrative: inputs → filter sections → files found → files
skipped → dependency counts → filter partition → files written → outcome.

**Test coverage: 29 tests, all passing.**

| Suite | Tests | Covers |
|---|---|---|
| `tests/parser_regression.rs` | 6 | exclusions, incomplete dependencies, trimming, backend agreement, skip-not-fatal, empty input |
| `tests/filter_regression.rs` | 12 | `import_filter` (sections, CSV entries, exact names, missing file), `find_pom_files` (only `pom.xml`, empty dir), `export_file` (CSV partition, xlsx partition, whitelist precedence, missing output dir), `get_dest_filename`, IPC mechanism validation |
| unit tests in `depfiles.rs` | 7 | `tokenize`, `overlaps`, `is_deps_file`, `dest_base_name` |
| unit tests in `common.rs` | 2 | skip counter |
| pre-existing in `log.rs` | 3 | logger |

The xlsx tests read the workbook back with `calamine` and the CSV tests read
the files back with `csv`, so the assertions cover the *written output*, not
just the in-memory state.

**Two regressions were caught by these tests while writing them:**

1. The report path lost its directory component, so reports were written to the
   current working directory instead of the output directory. Fixed in
   `dest_base_name`.
2. `tokenize` splits only on `.` and space — `spring-core` is a *single*
   segment, so the filter entry `spring` does **not** match the artifact
   `spring-core`. The tests now document this rule explicitly.

### Path, file and text handling (follow-up pass)

Path and string handling were lifted out of the call sites into two semantic
modules, so that the rules live in one place and the platform differences are
covered by libraries rather than by hand.

**`utils/path.rs`** — every filesystem access goes through it:

| Function | Purpose | Library |
|---|---|---|
| `resolve_directory` / `resolve_file` | absolute, displayable path | `dunce` (drops the Windows `\\?\` verbatim prefix), `path-clean` |
| `project_name_of` | the project a report is about | — |
| `safe_file_component` | file name valid on every platform | `sanitize-filename` |
| `display` | readable path for log messages | `pathdiff` |
| `ensure_directory` | create a directory if needed | — |
| `report_stem` | the report path, without an extension | — |
| `remove_directory` | delete a directory tree | `fs_extra` (copes with read-only files, which Windows refuses to delete) |

**`utils/text.rs`** — string construction and comparison, named by intent:

| Function | Purpose |
|---|---|
| `normalize_filter_entry` | trim + lower-case one filter entry |
| `comparable_segments` | split a coordinate into its comparable segments |
| `shares_segment` / `shares_any_segment` | the whitelist/blacklist matching rule |
| `report_file_name` / `report_sheet_file_name` / `report_file_name_with_extension` | report file names |

**Two behaviour changes worth knowing:**

1. Absolute paths no longer carry the Windows verbatim prefix, so log messages
   read `C:\Users\...\pom.xml` instead of `\\?\C:\Users\...\pom.xml`. The
   `ShellExecute` call in `wincall.rs` also receives an ordinary path now.
2. The project name is sanitised before it becomes part of a file name, so a
   directory whose name contains `<`, `>`, `:` or `*` still produces a report
   that can be written.

**Test coverage: 38 tests** (20 unit, 12 filter, 6 parser) — 11 of the unit
tests cover the new semantic functions.

### Rust toolchain and crate updates

The project was already on edition 2024; what was missing was a declared
toolchain, a declared minimum version, and current dependencies.

**Toolchain**

- `rust-toolchain.toml` pins the toolchain and its `rustfmt`/`clippy`
  components, so everyone builds with the same tooling.
- `rust-version = "1.85"` declares the minimum supported Rust version in both
  manifests. Edition 2024 requires it, and it is the floor for the features
  used (`LazyLock` 1.80, `#[expect]` 1.81).
- The workspace resolver is stated explicitly as `"3"`.
- CI gained an `msrv` job that builds with exactly 1.85, so a dependency that
  raises the requirement is caught there rather than by a user.

**Language features**

- `once_cell::sync::Lazy` → `std::sync::LazyLock` (standard since 1.80); the
  `once_cell` dependency is dropped.
- The version reported by `--version` is read from the manifest with
  `env!("CARGO_PKG_VERSION")`. It was hard-coded as `"0.88"` while the
  manifest said `0.9.0`.
- The two `unwrap()`s on the filter sections became errors that name the file
  and the missing section.

**Dependencies**

Six unused dependencies were removed (`chrono`, `clap`, `color-eyre`, `time`,
`serde`, `async-std` in the library; fifteen in the binary), and `calamine`
became a dev-dependency. The binary's manifest now lists only what it uses.

Major version updates, all resolved against the registry mirror:

| Crate | From | To |
|---|---|---|
| thiserror | 1.0 | 2.0 |
| csv | 1.3 | 1.4 |
| rayon | 1.8 | 1.12 |
| reqwest | 0.12 | 0.13 |
| rust_xlsxwriter | 0.68 | 0.71 |
| calamine | 0.25 | 0.35 |
| smol | 1.3 | 2.0 |
| tokio | 1.26 | 1.54 |
| windows | 0.57 | 0.62 |

The `windows` update was the only one that needed source changes: `VARIANT`
moved to `Win32::System::Variant`, `FindWindowSW` takes a raw pointer to the
location instead of a reference, and `CSIDL_DESKTOP` is a plain `u32` now.

Every constraint states the version that is actually resolved, so a fresh
checkout reproduces the same build.

**Result:** the whole workspace builds with **zero warnings**, clippy is clean
under `-D warnings`, all 38 tests pass, and all eight concurrency policies
still produce identical output.

### Deferred (deliberately, per the chosen scope)

- clap `.version("0.88")` still disagrees with `Cargo.toml` `0.9.0`
- Unused dependencies remain in `Cargo.toml` (`chrono`, `color-eyre`, `csv`,
  `futures` in the submodule; `rust_xlsxwriter` in the parent)
- `DepsUtilsError::EmptyUsername(u32)` keeps its misleading name
- `utils/ipc/sqlite.rs` is still orphaned (not compiled; `sqlx` is not a dependency)

---

## P0 — Blocking: the tool does not run

### 1. `#[tokio::main]` + `reqwest::blocking` ⇒ panic on every invocation

`src/main.rs:10` declares an async main on a Tokio runtime; `libDepParser4rs/src/utils/ipc/restclient.rs:30` then constructs a **blocking** `reqwest::Client` inside that runtime. reqwest's blocking client creates and drops its own Tokio `Runtime`, which Tokio forbids in an async context.

**Reproduced** (exit code **101**, no output file written):

```
reqwest::blocking::client::Client::new
 → reqwest::blocking::client::ClientHandle::new
   → reqwest::blocking::wait::enter
     → drop_glue<tokio::runtime::runtime::Runtime>
       → BlockingPool::shutdown
         → panic: "Cannot drop a runtime in a context where blocking is not allowed"
```

The panic fires at the **first** IPC call (`depfiles.rs:101`), i.e. before any POM is parsed and before any export happens.

**Fix (choose one):**
- Drop the runtime: `main.rs` does no `await` — remove `#[tokio::main]`/`async` and call `futures::extract_all_dependencies` via `smol::block_on` or `tokio::runtime::Runtime::new().block_on(...)` **locally** in the `Future` policy branch only. *(Smallest change; the main path needs no runtime at all.)*
- Or switch `restclient.rs` to async `reqwest::Client` and `.await` the send.

Also note the `Future` policy calls `async_std::task::block_on` *inside* the Tokio runtime (`extract.rs:51`) — blocking a Tokio worker thread. Once the runtime is removed this is moot, but if you keep `#[tokio::main]`, use `tokio::runtime::Handle::current().block_on` or restructure.

---

## P1 — Correctness bugs (silent wrong results)

### 2. `<exclusion>` entries are reported as real dependencies
`libDepParser4rs/src/utils/depfiles.rs:334-377`

The parser tracks only a flat `in_dependency` / `in_group` / `in_artifact` flag triple. A nested `<groupId>`/`<artifactId>` inside `<exclusions><exclusion>` is indistinguishable from the dependency's own coordinates, so the excluded artifact is emitted as a dependency.

**Verified** with an integration test on a POM containing one exclusion:

```
--- parsed 3 dependencies ---
  group="org.springframework" artifact="spring-core"
  group="commons-logging"    artifact="commons-logging"   <-- this is the EXCLUSION
  group="com.fasterxml.jackson.core" artifact="jackson-databind"
EXCLUSION_LEAKED_INTO_DEPS=true
```

The tool's purpose is to report what a project actually depends on; excluded artifacts are by definition *not* present. Same mechanism captures `<dependencyManagement>` entries, which are declared-but-possibly-unused.

**Fix:** track element depth and skip any `<dependency>`/`<plugin>` nested inside `<exclusions>`, `<dependencyManagement>`, or `<profiles>`; or parse with a real POM model instead of hand-rolled XML.

### 3. Export failures are silently swallowed — exit code is always 0
Two dropped `Result`s, **both confirmed by the compiler** once the blanket `allow` is removed:

| Location | Dropped call | Consequence |
|---|---|---|
| `depfiles.rs:293` | `workbook.save(dest_filename);` | Disk-full / locked file / bad path ⇒ no error, no file |
| `filter.rs:41` | `depfiles::export_file(...)` | Export failure never reaches `main` |
| `depfiles.rs:101` | `ipc::send_data(&deps_data, "filenum", ipc)` | IPC counter never reported |
| `depfiles.rs:185` | `ipc::send_data(&deps_data, "deps", ipc)` | IPC counters never reported |

`main.rs:21-29` logs the error but still returns `Ok(())` ⇒ **exit code 0 on a failed export**. CI cannot detect failure.

**Fix:** `workbook.save(dest_filename)?;`, `depfiles::export_file(...)?;`, and in `main.rs` return `Err(...)` instead of only logging.

### 4. `-f csv` writes nothing
`depfiles.rs:246-250`

```rust
match format {
    "csv" => Ok(()),                                  // <-- no file is written
    "xlsx" => export_xlsx_file(...),
    _ => export_xlsx_file(...),
}
```

`csv` is a declared dependency of the submodule but is never used (compiler: `unused dependency 'csv'`). The CLI accepts `-f csv`, reports success, and produces no output.

### 5. Every `.xml` file is treated as a POM
`depfiles.rs:125-127` — `is_deps_file` matches the extension only, not the filename. Walking a directory with unrelated XML (this repo alone contains `pom.xml`, `pom (1).xml`, `pom (2).xml`) parses non-POM XML as dependencies. The function is named `is_deps_file` but implements `is_xml_file`.

### 6. `-p coro` silently runs single-threaded
`extract.rs:41-54`

`main.rs:83` advertises `coro` as a valid `--policy` value and `ConcurrencyMode::Coro` exists, but the `match` has no `Coro` arm — it falls into `_ => single::extract_all_dependencies(...)`. The user gets a valid-looking run with none of the requested concurrency. Only 7 of 8 advertised policies are implemented.

---

## P2 — Robustness

| # | Location | Issue |
|---|---|---|
| 7 | `concurrency/pool.rs:34` | `.unwrap()` inside a rayon `flat_map` — one malformed POM **panics the whole run**. Every other backend logs and skips. |
| 8 | `concurrency/futures.rs:30` | `mpsc::channel(pom_files.len())` — Tokio **panics if the capacity is 0**, i.e. an input directory with no XML files. |
| 9 | all backends except `single.rs` | A malformed POM is logged and skipped ⇒ the report is silently incomplete but claims success. `single.rs` propagates the error. **Same input, different results depending on `-p`.** |
| 10 | `concurrency/threads.rs:33` | One OS thread per POM file. A repo with thousands of POMs spawns thousands of threads. (`crossbeam::extract_all_dependencies_optimized` batches by 100; this one doesn't.) |
| 11 | `depfiles.rs:238`, `depfiles.rs:300-302` | `.unwrap()` on `fs::canonicalize()` and `Path::file_name()` ⇒ panic on unusual paths. |
| 12 | `main.rs:18` | `input_dir.to_str().unwrap()` ⇒ panic on a non-UTF-8 path. |
| 13 | `wincall.rs:53-54` | `child.stdout.take().unwrap()` ⇒ **panic**: `Command::spawn` leaves stdout as `None` unless `.stdout(Stdio::piped())` is set. Currently dead code (main calls the API variant), but a live panic if wired up. |
| 14 | `wincall.rs:38` | File path interpolated into a PowerShell command string without escaping — a path containing `'` breaks the command (and is an injection vector). Use `powershell -NoProfile -Command Start-Process -LiteralPath <arg>`. |
| 15 | `ipc/restclient.rs:30-31` | A new `Client` per request (no connection reuse) and **no timeout** ⇒ a hung endpoint blocks forever. |
| 16 | `ipc.rs:28` | Base URL hardcoded to `http://127.0.0.1:8036/` — not configurable via CLI or env. |
| 17 | `main.rs:10` | `async fn main` with a fully synchronous body — the runtime is pure overhead today. |

---

## P3 — Maintainability

### 18. `#![allow(unused)]` × 3 hides 203 warnings — including all four dropped `Result`s
`utils.rs:1`, `depfiles.rs:1`, `extract.rs:1`. The attribute in `utils.rs` propagates to every submodule, silencing the whole crate.

Measured by removing all three and running `cargo check --all-targets`:

```
203  suppressed warnings
  4  unused `Result` that must be used   ← the export/IPC failures in finding #3
  8  unused import: `xml::reader::ParserConfig`
  7  unused imports: `PathBuf` and `Path`
 ... (≈30 distinct unused-import groups)
```

This is precisely why bugs #3 and #4 went unnoticed — the compiler was trying to tell you.

### 19. Four dead functions and one orphaned file
The graph confirms these are unreachable:

| Dead symbol | Notes |
|---|---|
| `threads::extract_all_dependencies_by_scope` | duplicate of `scope::extract_all_dependencies` |
| `threads::extract_all_dependencies_by_threads_crossbeam` | duplicate of `crossbeam::extract_all_dependencies_optimized` |
| `crossbeam::extract_all_dependencies` | non-optimized variant never called |
| `rayon::extract_all_dependencies` | non-optimized variant never called |
| `utils/ipc/sqlite.rs` | **not compiled** — `ipc.rs` declares only `pub mod restclient;`, and `sqlx` is not a dependency. Adding `pub mod sqlite;` would break the build. |

Eight near-identical concurrency backends (~350 LOC) implement one operation; the routed set is `{single, threads, scope, crossbeam-optimized, pool, rayon-optimized, futures}`.

### 20. Performance: the whitelist filter is O(n·m) with 2 allocations per comparison
`depfiles.rs:196-203`

```rust
fn compare_artifact_with_filter(deps: &str, filter: &str) -> bool {
    let deps_artifact_set: HashSet<String> = extract_filter_keyword(deps);   // allocates
    let filter_artifact_set: HashSet<String> = extract_filter_keyword(filter); // allocates
    deps_artifact_set.intersection(&filter_artifact_set).next().is_some()
}
```

Called once per (dependency × filter entry). With 10k dependencies and a 500-entry whitelist that is 5M comparisons, each building two `HashSet<String>`s. The filter sets are constant across the whole loop and could be pre-tokenized once.

Related: `depfiles.rs:150` uses `.iter().cloned()`, cloning every `Dependency` (two `String`s each).

### 21. `import_filter` section matching is substring-based and last-wins
`depfiles.rs:54-74`

`line.contains(dep_type)` matches any section header *containing* `"whitelist"`/`"blacklist"`, and the `else` branch resets the other type to `false` — so the **last** section header wins for both lists. The current `filter.ini` happens to be ordered `[whitelist]` (line 1) then `[blacklist]` (line 127), so it works; reordering the file silently empties a list. `filter.ini` also contains a duplicate entry (`Nacos` twice) that is never deduplicated.

### 22. Smaller items
- `src/main.rs:6` — unused import `warn`.
- `src/main.rs:42` — clap `.version("0.88")` vs `Cargo.toml` `version = "0.9.0"` — the binary reports a stale version.
- `src/main.rs:52-53` — `.default_value(".")` together with `.required(true)` is contradictory.
- `utils/filter.rs:8` — `use windows::Win32::Foundation::SCARD_W_CACHE_ITEM_STALE;` — an unrelated smart-card constant imported into a filtering module.
- `utils.rs:46` — `DepsUtilsError::EmptyUsername(u32)` — the variant name says "username", the message says "dep file is empty", and the payload is a `u32`.
- `utils.rs:43` — `ReqwestError(reqwest::Error)` lacks `#[from]`, unlike its siblings.
- `log.rs:113-117` — `reinit_logger()` / `init()` are no-ops: the `Lazy` is already initialised, so the function only logs a warning.
- `log.rs:155` — `test_initialization_flag` asserts `!is_initialized()` while `test_logger_initialization` sets that flag. **Latent order-dependency** (tests run in parallel): 12/12 runs passed during review, so it is not currently failing, but the assertion is unsound.
- `log.rs:140-148` — the test creates and deletes `./test_logs` inside the working directory.
- Dead dependencies (compiler-confirmed): `chrono`, `color-eyre`, `csv`, `futures` (submodule); `rust_xlsxwriter` (parent, and the parent pins `0.60.0` while the submodule uses `0.68.0`).
- `wincall.rs` — the entire module is `#[cfg(target_os = "windows")]`, but `main.rs` calls `open_exported_file_with_api` unconditionally ⇒ the crate does not compile on non-Windows.

---

## Test coverage

The graph's `TESTED_BY` edges cover exactly **3 functions**, all in `utils/log.rs`, and none of them assert anything about the tool's behaviour. **44 of 45 functions have no covering test** — including the entire XML parser, the filter, and all eight concurrency backends. `cargo test` passes (3/3).

Highest-value tests, in order:
1. `parse_dependencies_from_pom` against a POM with exclusions, `dependencyManagement`, and plugins — locks in finding #2.
2. A round-trip test: parse → filter → export → read the xlsx back. Locks in findings #3 and #4.
3. A golden test over the three concurrency backends asserting they produce **identical** dependency sets — locks in finding #9.

---

## Suggested order of work

1. **Fix the panic** (#1) — nothing else is testable until the tool runs.
2. **Stop dropping `Result`s** (#3) and remove the three `#![allow(unused)]` (#18) so the compiler keeps you honest.
3. **Fix the parser** (#2) — the tool's core output is currently wrong.
4. **Make `-f csv` real** or remove it from the CLI (#4); make `coro` real or remove it (#6).
5. **Propagate failures to the exit code** (#3, `main.rs:21-29`).
6. Then the P2/P3 cleanups.

Items #1, #2, #3 and #5 are individually small (a few lines each) and together they restore the tool to working order.
