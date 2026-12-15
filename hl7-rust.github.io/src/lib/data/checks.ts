// Keep both contributor pages in sync with CONTRIBUTING.md.
export const checks = String.raw`cargo fmt --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-features && \
  cargo test --locked -p hl7-2-from-xsd-into-json-dictionary --example compare_fields
RUSTDOCFLAGS="-D missing-docs -D warnings" \
  cargo doc --locked --workspace --lib --all-features --no-deps
cargo +1.98 check --locked --workspace --all-targets --all-features
./bin/check-trademarks
./bin/check-docs
./bin/test-coverage
./bin/check-crypto`;
