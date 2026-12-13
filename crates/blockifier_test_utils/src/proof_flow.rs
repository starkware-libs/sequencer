use expect_test::{expect, Expect};

/// Global root that matches the proof flow fixtures.
/// Any change to this value requires regenerating the proof fixtures by running
/// `cargo +nightly-2026-11-30 test -p starknet_os_flow_tests --features
/// starknet_transaction_prover/stwo_proving --release generate_proof_fixtures -- --ignored`.
pub const EXPECTED_PROOF_FLOW_GENESIS_GLOBAL_ROOT: Expect =
    expect!["0x693127250211dd920b9fb59e937918884442299bc504055b4210356a7097d31"];
