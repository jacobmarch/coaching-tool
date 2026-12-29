# Rust learning guide for this app

Written for someone who reads TypeScript and React and wants to understand the Rust side. Every
example is a real function in this repo. Read the save flow first; the rest of the code repeats it.

## The shape of the code

- `crates/coach-core`: plain Rust, no Tauri. All rules, SQL, validation and exports live here.
  Its tests run without a window (`cargo test -p coach-core`).
- `src-tauri`: the thin shell. It turns the core into commands the webview can call, owns the
  database worker thread, and opens the native dialogs.
- `src`: React and TypeScript. It calls commands through `src/services/*Api.ts`.

## One save, end to end

The user types in the strategy editor, and the text is saved after 750 ms of idle time.

1. **React** (`src/features/playbook/StrategyEditor.tsx`): the editor writes a local draft first
   (`writeDraft` in `src/services/draftStore.ts`), then calls the API with the revision it started from.
2. **Typed call** (`src/services/strategyApi.ts`): `invoke("strategy_save_draft", { id, expectedRevision, draft })`.
   Tauri serialises the arguments to JSON and sends them to Rust.
3. **Command** (`src-tauri/src/commands.rs`, `strategy_save_draft`): the function takes the arguments
   as owned Rust values. `parse_id` turns the string into a `StrategyId` or returns an error. The
   `State<'_, DbWorker>` argument is a shared handle that Tauri injects.
4. **Ownership transfer** (`src-tauri/src/worker.rs`, `DbWorker::run`): the closure
   `move |s| s.save_draft(&id, expected_revision, draft, now)` takes ownership of `id` and `draft`.
   `move` means the closure owns them, so they can cross to the worker thread. Nothing is copied
   or shared. The database connection is owned by that one thread, so no two threads ever use it
   at once. `Send + 'static` in the signature is the compiler's proof of that.
5. **Transaction** (`crates/coach-core/src/storage.rs`, `Store::save_draft`): the function validates the
   draft, opens a transaction, and runs one `UPDATE ... WHERE id = ? AND revision = ?`.
   `changed == 0` means the revision moved on, so the function reads the real revision inside the same
   transaction and returns `StaleRevision`. Nothing is written in that case.
6. **Typed error**: `CoreError` is an enum. Each variant has a stable code (`CoreError::code`), and
   `to_wire()` turns it into a `WireError` with camelCase fields and no SQL text. The webview
   receives a rejected promise with that shape, and the editor shows "stale write" only for that code.
7. **Back in React**: the resolved `Strategy` carries the new revision, the editor stores it as the
   revision for the next save, and it clears the local draft.

If the save fails, the local draft is still there, so the next launch can offer to recover it
(`classifyDraft` in `draftStore.ts`). That is the path tested by killing the app mid-edit.

## Concepts used in that flow

- **`Result` and `?`**: a function that can fail returns `CoreResult<T>`, and `?` returns early with
  the error. There are no exceptions to forget about.
- **`Option`**: `optional()` on a query turns "no row" into `None`. The code then decides what that means.
- **Ownership and borrowing**: `&self` reads, `&mut self` writes. A `Store` method that writes takes
  `&mut self`, so the compiler stops two writers at once.
- **Enums with data**: `Side`, `Outcome` and `CoreError` hold a closed set of cases. A `match` must
  handle each one, so adding a case forces every caller to decide.
- **Traits**: `Serialize` and `Deserialize` (from serde) turn structs into JSON for the wire.
  `Default` gives an empty value. `FromStr`-style parsers return `Option` rather than panicking.
- **Lifetimes**: you will rarely write one here. Borrowed row data is copied into owned strings before
  the query returns, so no reference outlives its statement.
- **Iterators**: `collect::<Result<Vec<_>, _>>()` stops at the first error and returns it. That is the
  pattern used to read rows (`list_images` in `assets.rs`).

## Reading order

1. `crates/coach-core/src/ids.rs`: the typed IDs and their prefixes.
2. `crates/coach-core/src/error.rs`: `CoreError`, its codes and `to_wire`.
3. `crates/coach-core/src/storage.rs`: `Store`, `migrate`, `create_strategy`, `save_draft`.
4. `src-tauri/src/worker.rs`: the worker thread and `run`.
5. `src-tauri/src/commands.rs`: a few commands, starting with `strategy_save_draft`.
6. `crates/coach-core/tests/storage.rs`: the tests show each rule in use.

## Things that trip people up

- A `String` is owned and a `&str` is borrowed. Most functions take `&str` and return `String`.
- `clone()` is explicit. Cloning a large board is expensive, so the code clones only what it must.
- `unwrap()` appears only in tests and examples. Production code returns errors.
- The compiler is strict about integer types: `i64` in SQL, `u32` in some APIs. Convert on purpose.
- Build a single crate with `cargo test -p coach-core`; the Tauri crate needs system libraries
  (see the container notes) and is checked with `cargo check -p coaching-tool`.
