use expect_test::{expect, Expect};

/// Global root that matches the proof flow fixtures.
/// Any change to this value requires regenerating the proof fixtures by running
/// `cargo +nightly-2026-01-15 test -p starknet_os_flow_tests --features
/// starknet_transaction_prover/stwo_proving --release generate_proof_fixtures -- --ignored`.
pub const EXPECTED_PROOF_FLOW_GENESIS_GLOBAL_ROOT: Expect =
    expect!["0x61c72f8f2c3e65ebd793a913b529e16c34ab9de3fad6c1c07dadbf301e05c3b"];
