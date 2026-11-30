# Distribution

Build and install the CLI from the source tree:

```sh
cargo build --release
cargo install --path apps/dn-cli
```

CI runs `sh scripts/install-smoke.sh` to build a release, copy only the
binary to a temporary directory outside the checkout, scan a separate fixture
with a minimal environment, and check `cargo install --path apps/dn-cli`.
