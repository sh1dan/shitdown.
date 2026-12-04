# Contributing to shitdown.

Thank you for your interest in contributing to **shitdown.** (`capture. edit. share.`).

## Ways to Contribute

- **Report bugs** using the [Bug Report](https://github.com/sh1dan/shitdown./issues/new?template=bug-report.yml) form.
- **Suggest features** using the [Feature Request](https://github.com/sh1dan/shitdown./issues/new?template=feature-request.yml) form.
- **Submit pull requests** for bug fixes, performance improvements, packaging, or editor tools.

## Development Setup

### Prerequisites

- Rust stable toolchain (`rustup`, `cargo`, `rustfmt`, `clippy`)
- **Linux**: `pkg-config`, `libgtk-3-dev`, `libxcb-shape0-dev`, `libxcb-xfixes0-dev`, `libxdo-dev`, `libpipewire-0.3-dev`, `libclang-dev`, `libayatana-appindicator3-dev`, `libgbm-dev`, `libegl1-mesa-dev`
- **Windows**: Visual Studio Build Tools (MSVC)
- **macOS**: Xcode Command Line Tools

### Build & Verify Locally

Before opening a pull request, make sure all checks pass cleanly:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets
cargo build --release
```

## Guidelines

- Keep idle tray memory (~2 MB) and idle CPU (0%) overhead minimal — avoid waking the event loop unnecessarily.
- Avoid introducing heavy runtime dependencies when native OS APIs or existing crates suffice.
- Test UI changes on HiDPI/Retina displays when touching capture overlay, pin windows, or toolbar layout.
- Keep pull requests focused on a single bug fix or feature and describe how you verified the change.

## License

By contributing to **shitdown.**, you agree that your contributions will be licensed under the **AGPL-3.0-only** license (see [LICENSE](LICENSE)).
