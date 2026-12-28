# Valorant Coaching Workspace

A personal, local-first desktop app for one coach. Tauri 2 shell, Rust core (SQLite via rusqlite), React with strict TypeScript and Vite. No accounts, no network needed for core work.

Current state is an early slice: strategies can be created, edited, autosaved and reopened. See `docs/TASKS.md` for what is done and what is not.

## Prerequisites

- Node 22 and npm
- Rust stable (`rustup`)
- Windows: WebView2 (installed with Windows 10/11) and the MSVC build tools
- Linux (used for development here): `libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libxdo-dev`

## Commands

```sh
npm ci                                 # locked frontend install
npm run typecheck                      # tsc --noEmit (strict)
npm test                               # Vitest
npm run build                          # typecheck + Vite build into dist/
cargo test -p coach-core               # domain and storage tests, no WebKit needed
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo build -p coaching-tool           # native shell (needs the WebKit packages above on Linux)
npm run tauri dev                      # run the desktop app with hot reload
```

## Where data lives

The workspace database is `workspace.sqlite3` in the Tauri app data directory:
- Windows: `%APPDATA%\dev.coaching-tool.workspace\`
- Linux: `~/.local/share/dev.coaching-tool.workspace/`

The file is plain SQLite and is **not encrypted**. Anyone with access to your Windows account can read it. Backups (not built yet) will follow the same rule.

## Layout

- `crates/coach-core`: domain types, validation, migrations, storage. No Tauri.
- `src-tauri`: window, database worker thread, IPC commands. Narrow permissions, no remote content.
- `src`: React UI. `src/services` is the only layer that calls Tauri.
- `docs/DECISIONS.md`, `docs/TASKS.md`: decisions and the ticket ledger.
