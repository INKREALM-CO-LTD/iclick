# Contributing / การมีส่วนร่วม

แจ้งปัญหาหรือเสนอความสามารถใหม่ได้ที่ [Issues](https://github.com/INKREALM-CO-LTD/iclick/issues/new/choose) เขียนภาษาไทยได้

## Change the code

1. Fork the repository and create a branch from `main`.
2. Run the checks:

   ```
   cargo fmt --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   cargo run --release --example rate
   powershell -ExecutionPolicy Bypass -File scripts/window-test.ps1
   ```

3. Open a pull request that says what changed and why.

| Command | What it shows |
|---|---|
| `cargo run --example shot` | draws every state of the window to `.artifacts`, no window opens |
| `cargo run --release --example rate` | speed and rhythm of the click thread, nothing is clicked |
| `scripts/window-test.ps1` | the real window on a hidden desktop: start time, size, settings, clean end |

## Map

| File | Job |
|---|---|
| `src/core.rs` | the rules: when to click, how fast. No Windows calls, so all of it has tests |
| `src/input.rs` | mouse and keyboard hooks, the click thread |
| `src/view.rs` | sizes, colours, drawing |
| `src/window.rs` | messages of Windows |
| `src/settings.rs` | the settings file |

## Rules

- A hook function sees every mouse event of the computer. It never waits and does as little as possible.
- A test sends nothing to Windows: no click, no key, no mouse move. Games read the raw mouse, also events that a hook has swallowed.
- Nothing that hides the program from the detection of a game.

Your contribution is licensed under the [MIT License](LICENSE).
