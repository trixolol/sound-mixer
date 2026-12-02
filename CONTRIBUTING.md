# Contributing

Contributions are welcome. Please keep changes focused, idiomatic, and free of unnecessary dependencies.

## Development Setup

1. Install the Rust toolchain via [rustup](https://rustup.rs/) on Windows 10 or Windows 11.
2. Clone the repository and build locally:

```powershell
git clone https://github.com/trixolol/sound-mixer.git
cd sound-mixer
cargo test
cargo run
```

## Guidelines

- Keep `cargo check`, `cargo test`, and `cargo build --release` passing with zero compiler warnings.
- Run `cargo fmt` before submitting changes.
- Release any Win32/GDI/COM resources deterministically on all code paths.
- Keep idle background CPU and memory usage minimal; avoid busy loops or unconditional continuous repaints.
- Add unit tests for pure logic (session grouping, formatting, font/theme invariants) where practical.

## Pull Requests

1. Create a branch from `main`.
2. Make focused commits with clear messages.
3. Verify `cargo test` and `cargo build --release` succeed on Windows.
4. Open a pull request describing the change and how it was verified.
