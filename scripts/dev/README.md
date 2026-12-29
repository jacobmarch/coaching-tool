# Development-only tools

Not used by the app or CI. Synthetic data only.

- `crates/coach-core/examples/seed_demo.rs` seeds a scratch workspace: a team with three players, a strategy with a board and v1, a scrim with rounds and an attempt, a clip with a marker and an observation, a note, and a practice plan.
  Run: `mkdir -p /tmp/scratch/dev.coaching-tool.workspace && cargo run -q -p coach-core --example seed_demo -- /tmp/scratch/dev.coaching-tool.workspace/workspace.sqlite3`
- `scripts/dev/capture-sidebar-screens.sh <prefix>` clicks each sidebar entry in the native app and saves `/tmp/shots/<prefix>_<screen>.png`. Requires Xvfb on `:99`, `xdotool`, ImageMagick `import`, and the app running with `XDG_DATA_HOME=/tmp/scratch`. Coordinates match the 1280×720 sidebar layout with one strategy.
