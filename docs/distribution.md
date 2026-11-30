# Distribution

Build and install the CLI from the source tree:

```sh
cargo build --release
cargo install --path apps/dn-cli
```

CI runs `sh scripts/install-smoke.sh` to check a local installation.

## Homebrew

A starter formula is provided at `packaging/homebrew/dn-kernel.rb`.

Before publishing a formula externally, replace the placeholder SHA256 values with the real checksums from the tagged release artifacts.
