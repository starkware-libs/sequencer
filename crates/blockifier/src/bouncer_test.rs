use std::collections::{BTreeMap, HashMap, HashSet};
use std::num::NonZeroU64;

use assert_matches::assert_matches;
use blockifier_test_utils::cairo_versions::{CairoVersion, RunnableCairo1};
use blockifier_test_utils::contracts::FeatureContract;
use cairo_vm::types::builtin_name::BuiltinName;
use cairo_vm::vm::runners::cairo_runner::ExecutionResources;
use expect_test::expect;
use metrics_exporter_prometheus::PrometheusBuilder;
use rstest::{fixture, rstest};
use starknet_api::block::BlockNumber;
use starknet_api::contract_class::compiled_class_hash::HashVersion;
use starknet_api::core::{ClassHash, CompiledClassHash};
use starknet_api::execution_resources::GasAmount;
use starknet_api::transaction::fields::Fee;
use starknet_api::{class_hash, contract_address, felt, storage_key};

use super::BouncerConfig;
use crate::blockifier::transaction_executor::TransactionExecutorError;
use crate::bouncer::{
    get_patricia_update_resources,
    get_tx_weights,
    map_class_hash_to_casm_hash_computation_resources,
    verify_tx_weights_within_max_capacity,
    Bouncer,
    BouncerWeights,
    BuiltinInstanceLimits,
    CasmHashComputationData,
    CasmHashMigrationData,
    TxWeights,
};
use crate::context::BlockContext;
use crate::execution::call_info::{
    cairo_primitive_counter_map,
    CairoPrimitiveCounterMap,
    CallInfo,
    ExecutionSummary,
    ExtendedExecutionResources,
    OpcodeCounterMap,
    StorageAccessTracker,
};
use crate::execution::entry_point::CallEntryPoint;
use crate::fee::resources::{
    ComputationResources,
    StarknetResources,
    StateResources,
    TransactionResources,
};
use crate::metrics::{BLOCKS_FULL_BY_RESOURCE, LABEL_NAME_BLOCK_FULL_RESOURCE};
use crate::state::cached_state::{
    CachedState,
    StateChangesCount,
    StateChangesKeys,
    StateMaps,
    StorageEntry,
    TransactionalState,
};
use crate::state::state_api::StateReader;
use crate::test_utils::contracts::FeatureContractData;
use crate::test_utils::dict_state_reader::DictStateReader;
use crate::test_utils::initial_test_state::test_state;
use crate::transaction::errors::TransactionExecutionError;
use crate::transaction::objects::ExecutionResourcesTraits;
use crate::transaction::test_utils::{
    create_init_data_for_compiled_class_hash_migration_test,
    TestInitData,
};
use crate::utils::{add_maps, u64_from_usize};

#[fixture]
fn block_context() -> BlockContext {
    BlockContext::create_for_account_testing()
}

#[fixture]
fn state(block_context: BlockContext) -> CachedState<DictStateReader> {
    test_state(&block_context.chain_info, Fee(0), &[])
}

#[fixture]
fn block_max_capacity() -> BouncerWeights {
    BouncerWeights {
        l1_gas: 20,
        message_segment_length: 20,
        n_events: 20,
        state_diff_size: 20,
        sierra_gas: GasAmount(20),
        n_txs: 20,
        proving_gas: GasAmount(20),
        receipt_l2_gas: GasAmount(20),
        n_storage_points: 20,
    }
}

#[fixture]
fn bouncer_config(block_max_capacity: BouncerWeights) -> BouncerConfig {
    BouncerConfig { block_max_capacity, builtin_instance_limits: BuiltinInstanceLimits::default() }
}

/// Offers the bouncer a transaction that accesses (reads or writes) the `accessed` storage keys,
/// writes the `written` ones, and allocates (writes from zero to nonzero) `n_allocated` of them.
fn try_add_tx_with_storage_keys(
    bouncer: &mut Bouncer,
    state: &mut CachedState<DictStateReader>,
    block_context: &BlockContext,
    accessed: &[StorageEntry],
    written: &[StorageEntry],
    n_allocated: usize,
) -> Result<(), TransactionExecutorError> {
    let tx_execution_summary = ExecutionSummary {
        visited_storage_entries: accessed.iter().copied().collect(),
        ..Default::default()
    };
    let tx_state_changes_keys =
        StateChangesKeys { storage_keys: written.iter().copied().collect(), ..Default::default() };
    bouncer.try_update(
        &TransactionalState::create_transactional(state),
        &tx_state_changes_keys,
        &tx_execution_summary,
        &CairoPrimitiveCounterMap::default(),
        &tx_resources_with_allocated_keys(n_allocated),
        &block_context.versioned_constants,
        GasAmount::ZERO,
    )
}

fn tx_resources_with_allocated_keys(n_allocated: usize) -> TransactionResources {
    TransactionResources {
        starknet_resources: StarknetResources {
            state: StateResources::new_for_testing(StateChangesCount::default(), n_allocated),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Pins the per-builtin proving-gas cost derived from `BuiltinInstanceLimits::default()` at a
/// 6B block proving-gas budget. Any change to a default limit or the derivation formula must
/// update this snapshot.
#[rstest]
fn test_induced_builtin_gas_costs_from_default_limits() {
    let costs = BuiltinInstanceLimits::default().induced_gas_costs(GasAmount(6_000_000_000));
    expect![[r#"
        BuiltinGasCosts {
            range_check: 90,
            range_check96: 179,
            keccak: 600000,
            pedersen: 3000,
            bitwise: 571,
            ecop: 46153,
            poseidon: 10000,
            add_mod: 2000,
            mul_mod: 2000,
            ecdsa: 2000000,
            blake: 3333,
        }
    "#]]
    .assert_debug_eq(&costs);
}

#[rstest]
fn test_block_weights_has_room_sierra_gas(block_max_capacity: BouncerWeights) {
    let bouncer_weights = BouncerWeights {
        l1_gas: 7,
        message_segment_length: 10,
        n_events: 2,
        state_diff_size: 7,
        sierra_gas: GasAmount(7),
        n_txs: 7,
        proving_gas: GasAmount(5),
        receipt_l2_gas: GasAmount(0),
        n_storage_points: 0,
    };

    assert!(block_max_capacity.has_room(bouncer_weights));

    let bouncer_weights_exceeds_max = BouncerWeights {
        l1_gas: 5,
        message_segment_length: 5,
        n_events: 5,
        state_diff_size: 5,
        n_txs: 5,
        sierra_gas: GasAmount(25),
        proving_gas: GasAmount(5),
        receipt_l2_gas: GasAmount(0),
        n_storage_points: 0,
    };

    assert!(!block_max_capacity.has_room(bouncer_weights_exceeds_max));
}

#[rstest]
#[case::not_exceeded(BouncerWeights {
        l1_gas: 7,
        message_segment_length: 10,
        n_events: 2,
        state_diff_size: 7,
        sierra_gas: GasAmount(7),
        n_txs: 7,
        proving_gas: GasAmount(5),
        receipt_l2_gas: GasAmount(0),
        n_storage_points: 0,
    }, "")]
#[case::sierra_gas_exceeded(BouncerWeights {
        l1_gas: 20,
        message_segment_length: 10,
        n_events: 2,
        state_diff_size: 7,
        sierra_gas: GasAmount(27),
        n_txs: 7,
        proving_gas: GasAmount(5),
        receipt_l2_gas: GasAmount(0),
        n_storage_points: 0,
    }, "sierra_gas")]
#[case::multiple_weights_exceeded(BouncerWeights {
        l1_gas: 7,
        message_segment_length: 25,
        n_events: 2,
        state_diff_size: 21,
        sierra_gas: GasAmount(7),
        n_txs: 7,
        proving_gas: GasAmount(22),
        receipt_l2_gas: GasAmount(0),
        n_storage_points: 0,
    }, "message_segment_length, state_diff_size, proving_gas")]
#[case::storage_points_exceeded(BouncerWeights {
        n_storage_points: 21,
        ..BouncerWeights::empty()
    }, "n_storage_points")]
fn test_block_weights_exceeded(
    #[case] accumulated_weight: BouncerWeights,
    #[case] exceeded_list: String,
    block_max_capacity: BouncerWeights,
) {
    assert_eq!(block_max_capacity.get_exceeded_weights(accumulated_weight), exceeded_list);
}

#[rstest]
#[case::has_room(19, true)]
#[case::at_max(20, true)]
#[case::no_room(21, false)]
fn test_block_weights_has_room_n_txs(
    #[case] n_txs: usize,
    #[case] has_room: bool,
    block_max_capacity: BouncerWeights,
) {
    let bouncer_weights = BouncerWeights {
        l1_gas: 7,
        message_segment_length: 7,
        n_events: 7,
        state_diff_size: 7,
        sierra_gas: GasAmount(7),
        n_txs,
        proving_gas: GasAmount(7),
        receipt_l2_gas: GasAmount(0),
        n_storage_points: 0,
    };

    assert_eq!(block_max_capacity.has_room(bouncer_weights), has_room);
}

#[rstest]
#[case::empty_initial_bouncer(Bouncer::new(BouncerConfig::empty()))]
#[case::non_empty_initial_bouncer(Bouncer {
    visited_storage_entries: HashSet::from([(
        contract_address!(0_u128),
        storage_key!(0_u128),
    )]),
    accessed_contract_addresses: HashSet::default(),
    state_changes_keys: StateChangesKeys::create_for_testing(HashSet::from([
        contract_address!(0_u128),
    ])),
    bouncer_config: BouncerConfig::empty(),
    accumulated_weights:
    TxWeights{
    bouncer_weights:
    BouncerWeights {
        l1_gas: 10,
        message_segment_length: 10,
        n_events: 10,
        state_diff_size: 10,
        sierra_gas: GasAmount(10),
        n_txs: 1,
        proving_gas: GasAmount(10),
        receipt_l2_gas: GasAmount(0),
        n_storage_points: 0,
    },
    casm_hash_computation_data_sierra_gas: CasmHashComputationData{
        class_hash_to_casm_hash_computation_gas: HashMap::from([
        (class_hash!(0_u128), GasAmount(5))]),
        gas_without_casm_hash_computation: GasAmount(5),
    },
    casm_hash_computation_data_proving_gas: CasmHashComputationData{class_hash_to_casm_hash_computation_gas: HashMap::from([
        (class_hash!(0_u128), GasAmount(5))]),
        gas_without_casm_hash_computation: GasAmount(5),},
    class_hashes_to_migrate: HashMap::from([
        (class_hash!(0_u128), (CompiledClassHash(felt!(2_u128)), CompiledClassHash(felt!(1_u128)))),
    ]),
},
    block_full_recorded: false,
})]
fn test_bouncer_update(#[case] initial_bouncer: Bouncer) {
    // TODO(Aviv): Use expect! to avoid magic numbers.
    let execution_summary_to_update = ExecutionSummary {
        executed_class_hashes: HashSet::from([class_hash!(1_u128), class_hash!(2_u128)]),
        visited_storage_entries: HashSet::from([
            (contract_address!(1_u128), storage_key!(1_u128)),
            (contract_address!(2_u128), storage_key!(2_u128)),
        ]),
        ..Default::default()
    };

    let weights_to_update = BouncerWeights {
        l1_gas: 9,
        message_segment_length: 10,
        n_events: 1,
        state_diff_size: 2,
        sierra_gas: GasAmount(9),
        n_txs: 1,
        proving_gas: GasAmount(5),
        receipt_l2_gas: GasAmount(0),
        n_storage_points: 0,
    };

    let class_hash_to_casm_hash_computation_gas_to_update =
        HashMap::from([(class_hash!(1_u128), GasAmount(1)), (class_hash!(2_u128), GasAmount(2))]);

    let casm_hash_computation_data_sierra_gas = CasmHashComputationData {
        class_hash_to_casm_hash_computation_gas: class_hash_to_casm_hash_computation_gas_to_update
            .clone(),
        gas_without_casm_hash_computation: GasAmount(6),
    };
    let casm_hash_computation_data_proving_gas = CasmHashComputationData {
        class_hash_to_casm_hash_computation_gas: class_hash_to_casm_hash_computation_gas_to_update,
        gas_without_casm_hash_computation: GasAmount(6),
    };
    let class_hashes_to_migrate = HashMap::from([
        (class_hash!(2_u128), (CompiledClassHash(felt!(4_u128)), CompiledClassHash(felt!(3_u128)))),
        (class_hash!(1_u128), (CompiledClassHash(felt!(6_u128)), CompiledClassHash(felt!(5_u128)))),
    ]);

    let tx_weights = TxWeights {
        bouncer_weights: weights_to_update,
        casm_hash_computation_data_sierra_gas: casm_hash_computation_data_sierra_gas.clone(),
        casm_hash_computation_data_proving_gas: casm_hash_computation_data_proving_gas.clone(),
        class_hashes_to_migrate: class_hashes_to_migrate.clone(),
    };

    let state_changes_keys_to_update =
        StateChangesKeys::create_for_testing(HashSet::from([contract_address!(1_u128)]));

    let mut updated_bouncer = initial_bouncer.clone();
    updated_bouncer.update(tx_weights, &execution_summary_to_update, &state_changes_keys_to_update);

    let mut expected_bouncer = initial_bouncer;
    expected_bouncer
        .visited_storage_entries
        .extend(&execution_summary_to_update.visited_storage_entries);
    expected_bouncer.state_changes_keys.extend(&state_changes_keys_to_update);
    expected_bouncer.accumulated_weights.bouncer_weights += weights_to_update;
    expected_bouncer
        .accumulated_weights
        .casm_hash_computation_data_sierra_gas
        .extend(casm_hash_computation_data_sierra_gas.clone());
    expected_bouncer
        .accumulated_weights
        .casm_hash_computation_data_proving_gas
        .extend(casm_hash_computation_data_proving_gas.clone());
    expected_bouncer
        .accumulated_weights
        .class_hashes_to_migrate
        .extend(class_hashes_to_migrate.clone());

    assert_eq!(updated_bouncer, expected_bouncer);
}

#[rstest]
#[case::sierra_gas_positive_flow("ok")]
#[case::sierra_gas_block_full("sierra_gas_block_full")]
#[case::proving_gas_positive_flow("ok")]
#[case::proving_gas_block_full("proving_gas_block_full")]
fn test_bouncer_try_update_gas_based(#[case] scenario: &'static str, block_context: BlockContext) {
    let state = &mut test_state(&block_context.chain_info, Fee(0), &[]);
    let mut transactional_state = TransactionalState::create_transactional(state);

    let range_check_count = 2;
    let builtin_counters = match scenario {
        "proving_gas_block_full" => {
            cairo_primitive_counter_map([(BuiltinName::range_check, range_check_count)])
        }
        // Use a minimal or empty map.
        "ok" | "sierra_gas_block_full" => {
            cairo_primitive_counter_map([(BuiltinName::range_check, range_check_count - 1)])
        }
        _ => panic!("Unexpected scenario: {scenario}"),
    };

    // Derive sierra_gas from scenario
    let sierra_gas = match scenario {
        "sierra_gas_block_full" => GasAmount(11), // Exceeds capacity
        "ok" | "proving_gas_block_full" => GasAmount(1), // Within capacity
        _ => panic!("Unexpected scenario: {scenario}"),
    };

    // Pick a range_check instance limit such that exactly `range_check_count` ops fill the
    // default block proving-gas budget (induced cost = proving_gas / range_check_count).
    let builtin_instance_limits = BuiltinInstanceLimits {
        range_check: NonZeroU64::new(u64_from_usize(range_check_count))
            .expect("range_check_count must be > 0"),
        ..BuiltinInstanceLimits::default()
    };
    let proving_gas_max_capacity = BouncerWeights::default().proving_gas;

    let block_max_capacity = BouncerWeights {
        l1_gas: 20,
        message_segment_length: 20,
        n_events: 20,
        state_diff_size: 20,
        n_txs: 20,
        sierra_gas: GasAmount(20),
        proving_gas: proving_gas_max_capacity,
        receipt_l2_gas: GasAmount(20),
        n_storage_points: 20,
    };
    let bouncer_config = BouncerConfig { block_max_capacity, builtin_instance_limits };

    let bouncer_weights = BouncerWeights {
        l1_gas: 10,
        message_segment_length: 10,
        n_events: 10,
        state_diff_size: 10,
        sierra_gas: GasAmount(10),
        n_txs: 10,
        proving_gas: GasAmount(10),
        receipt_l2_gas: GasAmount(0),
        n_storage_points: 0,
    };
    let accumulated_weights = TxWeights { bouncer_weights, ..Default::default() };

    let mut bouncer = Bouncer { accumulated_weights, bouncer_config, ..Bouncer::empty() };

    // Prepare the resources to be added to the bouncer.
    let execution_summary = ExecutionSummary::default();
    let tx_resources = TransactionResources {
        computation: ComputationResources { sierra_gas, ..Default::default() },
        ..Default::default()
    };
    let tx_state_changes_keys = transactional_state.to_state_diff().unwrap().state_maps.keys();

    let result = bouncer.try_update(
        &transactional_state,
        &tx_state_changes_keys,
        &execution_summary,
        &cairo_primitive_counter_map(builtin_counters),
        &tx_resources,
        &block_context.versioned_constants,
        GasAmount::ZERO,
    );

    match scenario {
        "ok" => assert_matches!(result, Ok(())),
        "proving_gas_block_full" | "sierra_gas_block_full" => {
            assert_matches!(result, Err(TransactionExecutorError::BlockFull))
        }
        _ => panic!("Unexpected scenario: {scenario}"),
    }
}

#[rstest]
fn test_block_full_metric_recorded_once_per_block(block_context: BlockContext) {
    // A single bouncer is shared across all chunks of a block, so `try_update` is invoked for many
    // candidate txs after the block is already full. Regression test: the
    // `blockifier_blocks_full_by_resource` counter must be incremented once per block, not once per
    // rejected tx.
    let recorder = PrometheusBuilder::new().build_recorder();
    let _recorder_guard = metrics::set_default_local_recorder(&recorder);

    let state = &mut test_state(&block_context.chain_info, Fee(0), &[]);
    let mut transactional_state = TransactionalState::create_transactional(state);

    // Block already near its (small) sierra_gas cap; proving_gas keeps its large default cap so the
    // overflowing tx exceeds sierra_gas only.
    let block_max_capacity = BouncerWeights {
        l1_gas: 20,
        message_segment_length: 20,
        n_events: 20,
        state_diff_size: 20,
        n_txs: 20,
        sierra_gas: GasAmount(20),
        proving_gas: BouncerWeights::default().proving_gas,
        receipt_l2_gas: GasAmount(20),
        n_storage_points: 20,
    };
    let bouncer_config = BouncerConfig {
        block_max_capacity,
        builtin_instance_limits: BuiltinInstanceLimits::default(),
    };
    let accumulated_weights = TxWeights {
        bouncer_weights: BouncerWeights {
            l1_gas: 10,
            message_segment_length: 10,
            n_events: 10,
            state_diff_size: 10,
            sierra_gas: GasAmount(10),
            n_txs: 10,
            proving_gas: GasAmount(10),
            receipt_l2_gas: GasAmount(0),
            n_storage_points: 0,
        },
        ..Default::default()
    };
    let mut bouncer = Bouncer { accumulated_weights, bouncer_config, ..Bouncer::empty() };

    let execution_summary = ExecutionSummary::default();
    // Accumulated sierra_gas 10 + tx sierra_gas (11 + builtins) exceeds the cap of 20.
    let tx_resources = TransactionResources {
        computation: ComputationResources { sierra_gas: GasAmount(11), ..Default::default() },
        ..Default::default()
    };
    let tx_state_changes_keys = transactional_state.to_state_diff().unwrap().state_maps.keys();

    // Simulate five post-full candidate txs hitting the same (shared) bouncer.
    for _ in 0..5 {
        let result = bouncer.try_update(
            &transactional_state,
            &tx_state_changes_keys,
            &execution_summary,
            &cairo_primitive_counter_map([(BuiltinName::range_check, 1)]),
            &tx_resources,
            &block_context.versioned_constants,
            GasAmount::ZERO,
        );
        assert_matches!(result, Err(TransactionExecutorError::BlockFull));
    }

    // Despite five rejected txs, sierra_gas is counted exactly once, and proving_gas — never the
    // binding dimension — is not counted at all.
    let metrics_string = recorder.handle().render();
    assert_eq!(
        BLOCKS_FULL_BY_RESOURCE.parse_numeric_metric::<u64>(
            &metrics_string,
            &[(LABEL_NAME_BLOCK_FULL_RESOURCE, "sierra_gas")]
        ),
        Some(1)
    );
    assert_eq!(
        BLOCKS_FULL_BY_RESOURCE.parse_numeric_metric::<u64>(
            &metrics_string,
            &[(LABEL_NAME_BLOCK_FULL_RESOURCE, "proving_gas")]
        ),
        None
    );
}

#[rstest]
fn test_transaction_too_large_sierra_gas_based(block_context: BlockContext) {
    let mut state = test_state(&block_context.chain_info, Fee(0), &[]);
    let mut transactional_state = TransactionalState::create_transactional(&mut state);
    let block_max_capacity = BouncerWeights { sierra_gas: GasAmount(20), ..Default::default() };
    let bouncer_config = BouncerConfig { block_max_capacity, ..Default::default() };

    // Use gas amount > block_max_capacity's.
    let exceeding_gas = GasAmount(30);
    let execution_summary = ExecutionSummary::default();
    let builtin_counters = CairoPrimitiveCounterMap::default();
    let tx_resources = TransactionResources {
        computation: ComputationResources { sierra_gas: exceeding_gas, ..Default::default() },
        ..Default::default()
    };
    let tx_state_changes_keys = transactional_state.to_state_diff().unwrap().state_maps.keys();

    let result = verify_tx_weights_within_max_capacity(
        &transactional_state,
        &execution_summary,
        &builtin_counters,
        &tx_resources,
        &tx_state_changes_keys,
        &bouncer_config,
        &block_context.versioned_constants,
        GasAmount::ZERO,
    )
    .map_err(TransactionExecutorError::TransactionExecutionError);

    let expected_weights = BouncerWeights {
        sierra_gas: exceeding_gas,
        n_txs: 1,
        proving_gas: exceeding_gas,
        ..BouncerWeights::empty()
    };

    assert_matches!(result, Err(
        TransactionExecutorError::TransactionExecutionError(
            TransactionExecutionError::TransactionTooLarge { max_capacity, tx_size }
        )
    )  if *max_capacity == bouncer_config.block_max_capacity && *tx_size == expected_weights);
}

#[rstest]
fn test_bouncer_try_update_n_txs(
    block_context: BlockContext,
    bouncer_config: BouncerConfig,
    mut state: CachedState<DictStateReader>,
) {
    let bouncer_weights = BouncerWeights {
        l1_gas: 10,
        message_segment_length: 10,
        n_events: 10,
        state_diff_size: 10,
        sierra_gas: GasAmount(10),
        n_txs: 19,
        proving_gas: GasAmount(10),
        receipt_l2_gas: GasAmount(0),
        n_storage_points: 0,
    };

    let accumulated_weights = TxWeights { bouncer_weights, ..Default::default() };

    let mut bouncer = Bouncer { accumulated_weights, bouncer_config, ..Bouncer::empty() };
    // Raise sierra/proving caps high enough that they never trigger block_full for this test
    // (which targets the n_txs threshold). proving_gas stays finite so the lazily-derived
    // builtin gas costs stay in a sane range.
    bouncer.bouncer_config.block_max_capacity.sierra_gas = GasAmount::MAX;
    bouncer.bouncer_config.block_max_capacity.proving_gas = BouncerWeights::default().proving_gas;

    // Prepare first tx resources.
    let mut first_transactional_state = TransactionalState::create_transactional(&mut state);

    let first_tx_state_changes_keys = StateChangesKeys {
        storage_keys: HashSet::from([(contract_address!(1_u128), storage_key!(1_u128))]),
        modified_contracts: HashSet::from([contract_address!(1_u128)]),
        ..StateChangesKeys::default()
    };
    let first_tx_execution_summary = ExecutionSummary {
        visited_storage_entries: HashSet::from([
            (contract_address!(1_u128), storage_key!(1_u128)),
            (contract_address!(2_u128), storage_key!(2_u128)),
        ]),
        ..ExecutionSummary::default()
    };
    // Try to update the bouncer.
    let mut result = bouncer.try_update(
        &first_transactional_state,
        &first_tx_state_changes_keys,
        &first_tx_execution_summary,
        &CairoPrimitiveCounterMap::default(),
        &TransactionResources::default(),
        &block_context.versioned_constants,
        GasAmount::ZERO,
    );
    assert_matches!(result, Ok(()));

    // Regression test to cover complicated calculations such as patricia update.
    expect![[r#"
        BouncerWeights {
            l1_gas: 10,
            message_segment_length: 10,
            n_events: 10,
            state_diff_size: 14,
            sierra_gas: GasAmount(
                1911010,
            ),
            n_txs: 20,
            proving_gas: GasAmount(
                1508010,
            ),
            receipt_l2_gas: GasAmount(
                0,
            ),
            n_storage_points: 4,
        }
    "#]]
    .assert_debug_eq(&bouncer.accumulated_weights.bouncer_weights);

    // Prepare second tx resources.
    let mut second_transactional_state =
        TransactionalState::create_transactional(&mut first_transactional_state);
    let second_tx_state_changes_keys =
        second_transactional_state.to_state_diff().unwrap().state_maps.keys();

    result = bouncer.try_update(
        &second_transactional_state,
        &second_tx_state_changes_keys,
        &ExecutionSummary::default(),
        &CairoPrimitiveCounterMap::default(),
        &TransactionResources::default(),
        &block_context.versioned_constants,
        GasAmount::ZERO,
    );

    assert_matches!(result, Err(TransactionExecutorError::BlockFull));
}

/// Storage points per block: 1 per key read, 3 per key written, and 4 per key allocated (written
/// from zero to nonzero). A key counts once per block, however many transactions touch it; the
/// block closes once it reaches the limit.
#[rstest]
fn test_bouncer_storage_points_limit(
    block_context: BlockContext,
    mut state: CachedState<DictStateReader>,
) {
    let [key_a, key_b, key_c, key_d] =
        [1_u8, 2, 3, 4].map(|id| (contract_address!(id), storage_key!(id)));
    let block_max_capacity =
        BouncerWeights { n_storage_points: 11, ..BouncerConfig::max().block_max_capacity };
    let mut bouncer = Bouncer::new(BouncerConfig { block_max_capacity, ..BouncerConfig::max() });
    let mut try_add_tx = |accessed: &[StorageEntry], written: &[StorageEntry], n_allocated| {
        let result = try_add_tx_with_storage_keys(
            &mut bouncer,
            &mut state,
            &block_context,
            accessed,
            written,
            n_allocated,
        );
        (result, bouncer.get_bouncer_weights().n_storage_points)
    };

    // Reads A: +1.
    assert_matches!(try_add_tx(&[key_a], &[], 0), (Ok(()), 1));
    // Allocates B: +4.
    assert_matches!(try_add_tx(&[key_b], &[key_b], 1), (Ok(()), 5));
    // Reads A and writes B again: +0.
    assert_matches!(try_add_tx(&[key_a, key_b], &[key_b], 0), (Ok(()), 5));
    // Only reads B, which was written: +0.
    assert_matches!(try_add_tx(&[key_b], &[], 0), (Ok(()), 5));
    // Writes C, which already has a value: +3.
    assert_matches!(try_add_tx(&[key_c], &[key_c], 0), (Ok(()), 8));
    // Writes A, which was only read: +2.
    assert_matches!(try_add_tx(&[key_a], &[key_a], 0), (Ok(()), 10));
    // Allocates B again (it was set back to zero): +1, so the block reaches exactly the limit.
    assert_matches!(try_add_tx(&[key_b], &[key_b], 1), (Ok(()), 11));
    // Reads D: no room.
    assert_matches!(try_add_tx(&[key_d], &[], 0), (Err(TransactionExecutorError::BlockFull), 11));
    // Writes D: no room.
    assert_matches!(
        try_add_tx(&[key_d], &[key_d], 0),
        (Err(TransactionExecutorError::BlockFull), 11)
    );
}

/// A transaction fits a block only if its storage points are within the limit (3).
#[rstest]
#[case::existing_key_write_at_limit(&[1], &[1], 0, 3)]
#[case::reads_above_limit(&[1, 2, 3, 4], &[], 0, 4)]
#[case::allocating_write_above_limit(&[1], &[1], 1, 4)]
fn test_transaction_storage_points_within_max_capacity(
    #[case] accessed_ids: &[u8],
    #[case] written_ids: &[u8],
    #[case] n_allocated: usize,
    #[case] expected_n_storage_points: usize,
    block_context: BlockContext,
    mut state: CachedState<DictStateReader>,
) {
    const MAX_N_STORAGE_POINTS: usize = 3;
    let block_max_capacity = BouncerWeights {
        n_storage_points: MAX_N_STORAGE_POINTS,
        ..BouncerConfig::max().block_max_capacity
    };
    let bouncer_config = BouncerConfig { block_max_capacity, ..BouncerConfig::max() };
    let tx_execution_summary = ExecutionSummary {
        visited_storage_entries: accessed_ids
            .iter()
            .map(|id| (contract_address!(*id), storage_key!(*id)))
            .collect(),
        ..Default::default()
    };
    let tx_state_changes_keys = StateChangesKeys {
        storage_keys: written_ids
            .iter()
            .map(|id| (contract_address!(*id), storage_key!(*id)))
            .collect(),
        ..Default::default()
    };

    let result = verify_tx_weights_within_max_capacity(
        &TransactionalState::create_transactional(&mut state),
        &tx_execution_summary,
        &CairoPrimitiveCounterMap::default(),
        &tx_resources_with_allocated_keys(n_allocated),
        &tx_state_changes_keys,
        &bouncer_config,
        &block_context.versioned_constants,
        GasAmount::ZERO,
    );

    if expected_n_storage_points <= MAX_N_STORAGE_POINTS {
        assert_matches!(result, Ok(()));
    } else {
        assert_matches!(
            result,
            Err(TransactionExecutionError::TransactionTooLarge { tx_size, .. })
                if tx_size.n_storage_points == expected_n_storage_points
        );
    }
}

/// This test verifies that `get_tx_weights` returns a reasonable casm hash computation data.
/// Each distinct block number read via `get_block_hash` is a storage point, once per block.
#[rstest]
fn test_bouncer_counts_block_hash_reads_as_storage_points(
    block_context: BlockContext,
    mut state: CachedState<DictStateReader>,
) {
    let call_reading_blocks = |block_numbers: &[u64]| CallInfo {
        call: CallEntryPoint { class_hash: Some(class_hash!(1_u8)), ..Default::default() },
        storage_access_tracker: StorageAccessTracker {
            accessed_blocks: block_numbers.iter().copied().map(BlockNumber).collect(),
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bouncer = Bouncer::new(BouncerConfig::max());
    let mut add_tx = |call_info: CallInfo| {
        let mut tx_execution_summary = call_info.summarize(&block_context.versioned_constants);
        // The class hash is not declared in the test state, so skip its CASM hash pricing.
        tx_execution_summary.executed_class_hashes.clear();
        bouncer
            .try_update(
                &TransactionalState::create_transactional(&mut state),
                &StateChangesKeys::default(),
                &tx_execution_summary,
                &CairoPrimitiveCounterMap::default(),
                &TransactionResources::default(),
                &block_context.versioned_constants,
                GasAmount::ZERO,
            )
            .unwrap();
        bouncer.get_bouncer_weights().n_storage_points
    };

    // Distinct block numbers in one transaction.
    assert_eq!(add_tx(call_reading_blocks(&[10, 11, 12])), 3);
    // A block number read by both a call and its inner call counts once.
    let call_with_inner_call =
        CallInfo { inner_calls: vec![call_reading_blocks(&[13])], ..call_reading_blocks(&[13]) };
    assert_eq!(add_tx(call_with_inner_call), 4);
    // A block number already read by an earlier transaction in the block counts nothing.
    assert_eq!(add_tx(call_reading_blocks(&[10])), 4);
}

/// A contract tree traversal costs the same as a storage read, but it is not a storage point.
#[rstest]
fn test_contract_tree_traversals_are_priced_but_not_limited(block_context: BlockContext) {
    let state = CachedState::new(DictStateReader::default());
    let tx_weights = |n_visited_storage_entries, n_visited_contract_entries| {
        get_tx_weights(
            &state,
            &HashSet::new(),
            n_visited_storage_entries,
            n_visited_contract_entries,
            &TransactionResources::default(),
            &StateMaps::default().keys(),
            &block_context.versioned_constants,
            &CairoPrimitiveCounterMap::default(),
            &BouncerConfig::default(),
            GasAmount::ZERO,
        )
        .unwrap()
        .bouncer_weights
    };

    let storage_reads_weights = tx_weights(3, 0);
    let contract_accesses_weights = tx_weights(0, 3);
    assert_eq!(storage_reads_weights.n_storage_points, 3);
    assert_eq!(contract_accesses_weights.n_storage_points, 0);
    assert_eq!(contract_accesses_weights.sierra_gas, storage_reads_weights.sierra_gas);
    assert_eq!(contract_accesses_weights.proving_gas, storage_reads_weights.proving_gas);
}

#[rstest]
fn test_get_tx_weights_with_casm_hash_computation(block_context: BlockContext) {
    // Set up state with declared contracts.
    let mut state_reader = DictStateReader::default();
    let test_contract_v0 = FeatureContract::TestContract(CairoVersion::Cairo0);
    let test_contract_v1 =
        FeatureContract::TestContract(CairoVersion::Cairo1(RunnableCairo1::Casm));

    state_reader.add_class(&FeatureContractData::from(test_contract_v0), &HashVersion::V2);
    state_reader.add_class(&FeatureContractData::from(test_contract_v1), &HashVersion::V2);
    let state = CachedState::new(state_reader);

    let executed_class_hashes =
        HashSet::from([test_contract_v0.get_class_hash(), test_contract_v1.get_class_hash()]);

    // Call get_tx_weights.
    let result = get_tx_weights(
        &state,
        &executed_class_hashes,
        10, // n_visited_storage_entries
        0,  // n_visited_contract_entries
        &TransactionResources::default(),
        &StateMaps::default().keys(),
        &block_context.versioned_constants,
        &CairoPrimitiveCounterMap::default(),
        &BouncerConfig::default(),
        GasAmount::ZERO,
    );

    let tx_weights = result.unwrap();

    // Test that casm hash computation data keys equal executed class hashes
    let sierra_keys: HashSet<_> = tx_weights
        .casm_hash_computation_data_sierra_gas
        .class_hash_to_casm_hash_computation_gas
        .keys()
        .cloned()
        .collect();
    let proving_keys: HashSet<_> = tx_weights
        .casm_hash_computation_data_proving_gas
        .class_hash_to_casm_hash_computation_gas
        .keys()
        .cloned()
        .collect();

    assert_eq!(
        sierra_keys, executed_class_hashes,
        "Sierra gas keys should match executed class hashes"
    );
    assert_eq!(
        proving_keys, executed_class_hashes,
        "Proving gas keys should match executed class hashes"
    );

    // Verify gas amounts of casm hash computation data are positive.
    assert!(
        tx_weights
            .casm_hash_computation_data_sierra_gas
            .class_hash_to_casm_hash_computation_gas
            .values()
            .all(|&gas| gas > GasAmount::ZERO)
    );
    assert!(
        tx_weights
            .casm_hash_computation_data_proving_gas
            .class_hash_to_casm_hash_computation_gas
            .values()
            .all(|&gas| gas > GasAmount::ZERO)
    );

    // Test gas without casm hash computation is positive.
    assert!(
        tx_weights.casm_hash_computation_data_sierra_gas.gas_without_casm_hash_computation
            > GasAmount::ZERO
    );
    assert!(
        tx_weights.casm_hash_computation_data_proving_gas.gas_without_casm_hash_computation
            > GasAmount::ZERO
    );

    // Test that bouncer weights are equal to casm hash computation data total gas.
    let bouncer_weights = tx_weights.bouncer_weights;
    assert_eq!(
        bouncer_weights.sierra_gas,
        tx_weights.casm_hash_computation_data_sierra_gas.total_gas()
    );
    assert_eq!(
        bouncer_weights.proving_gas,
        tx_weights.casm_hash_computation_data_proving_gas.total_gas()
    );
}

/// Verifies that the difference between proving gas and Sierra gas
/// is fully accounted for by the builtin gas delta (Stone vs Stwo).
///
/// Covers combinations of OS computation builtins and CASM hash computation builtins.
#[rstest]
#[case::tx_builtins_only(&[], ExecutionResources::default())]
#[case::tx_builtins_plus_os_tx_builtins(
    &[],
    ExecutionResources {
        builtin_instance_counter: BTreeMap::from([
            (BuiltinName::bitwise, 1),
        ]),
        ..Default::default()
    },
)]
#[case::tx_builtins_plus_os_additional_cost(
    &[
        (FeatureContract::TestContract(CairoVersion::Cairo0), 1),
        (FeatureContract::TestContract(CairoVersion::Cairo1(RunnableCairo1::Casm)), 1),
    ],
    ExecutionResources::default(),
)]
#[case::tx_builtins_plus_os_tx_builtins_plus_os_additional_cost(
    &[
        (FeatureContract::TestContract(CairoVersion::Cairo0), 1),
        (FeatureContract::TestContract(CairoVersion::Cairo1(RunnableCairo1::Casm)), 1),
    ],
    ExecutionResources {
        builtin_instance_counter: BTreeMap::from([
            (BuiltinName::range_check, 1),
            (BuiltinName::bitwise, 2),
        ]),
        ..Default::default()
    },
)]
fn test_proving_gas_minus_sierra_gas_equals_builtin_gas(
    #[case] contract_instances: &[(FeatureContract, u16)],
    #[case] os_vm_resources: ExecutionResources,
) {
    let block_context = BlockContext::create_for_account_testing();
    let state = test_state(&block_context.chain_info, Fee(0), contract_instances);

    // Derive executed_class_hashes from contract_instances
    let executed_class_hashes: HashSet<ClassHash> =
        contract_instances.iter().map(|(contract, _)| contract.get_class_hash()).collect();

    // Transaction builtin counters.
    let tx_builtin_counters =
        BTreeMap::from([(BuiltinName::range_check, 2), (BuiltinName::pedersen, 1)]);

    let tx_resources = TransactionResources {
        computation: ComputationResources {
            sierra_gas: GasAmount::ZERO,
            tx_extended_vm_resources: ExtendedExecutionResources {
                vm_resources: ExecutionResources {
                    builtin_instance_counter: tx_builtin_counters.clone(),
                    ..Default::default()
                },
                // TODO(AvivG): Consider testing with non-default opcode instance counter.
                opcode_instance_counter: OpcodeCounterMap::default(),
            },
            os_vm_resources: os_vm_resources.clone(),
            ..Default::default()
        },
        ..Default::default()
    };

    // Create the os additional resources, which contains both patricia updates and CASM hash
    // computation. CASM hash uses Blake opcodes so we accumulate cairo primitives (builtins +
    // opcodes), not just builtins.
    let casm_hash_computation_cairo_primitives = if contract_instances.is_empty() {
        CairoPrimitiveCounterMap::default()
    } else {
        map_class_hash_to_casm_hash_computation_resources(&state, &executed_class_hashes)
            .unwrap()
            .iter()
            .fold(
                ExtendedExecutionResources::default(),
                |mut acc, (_class_hash, estimated_resources)| {
                    acc += estimated_resources;
                    acc
                },
            )
            .prover_cairo_primitives()
    };

    // Create the patricia update builtins.
    let n_visited_storage_entries =
        if casm_hash_computation_cairo_primitives.is_empty() { 0 } else { 1 };

    let mut additional_os_cairo_primitives = cairo_primitive_counter_map(
        get_patricia_update_resources(n_visited_storage_entries).prover_builtins(),
    );
    add_maps(&mut additional_os_cairo_primitives, &casm_hash_computation_cairo_primitives);

    let result = get_tx_weights(
        &state,
        &executed_class_hashes,
        n_visited_storage_entries,
        0, // n_visited_contract_entries
        &tx_resources,
        &StateMaps::default().keys(), // state changes keys
        &block_context.versioned_constants,
        &cairo_primitive_counter_map(tx_builtin_counters.clone()),
        &block_context.bouncer_config,
        GasAmount::ZERO,
    )
    .unwrap();

    // Combine TX + TX overhead (OS) + CASM and patricia primitive usage (builtins + opcodes).
    let mut all_cairo_primitives = cairo_primitive_counter_map(tx_builtin_counters);
    add_maps(
        &mut all_cairo_primitives,
        &cairo_primitive_counter_map(os_vm_resources.builtin_instance_counter),
    );
    add_maps(&mut all_cairo_primitives, &additional_os_cairo_primitives);

    // Compute expected gas delta from primitive delta (absolute difference between Stwo and Stone).
    let (total_stwo_gas, total_stone_gas) = all_cairo_primitives
        .iter()
        .map(|(name, count)| {
            let stwo_gas = block_context
                .bouncer_config
                .builtin_gas_costs()
                .get_cairo_primitive_gas_cost(name)
                .unwrap_or_else(|_| panic!("Primitive {:?} is not supported in the bouncer weights.", name));
            let stone_gas = block_context
                .versioned_constants
                .os_constants
                .gas_costs
                .builtins
                .get_cairo_primitive_gas_cost(name)
                .unwrap();

            let stwo_total = stwo_gas.checked_mul(u64_from_usize(*count)).expect("overflow");
            let stone_total = u64_from_usize(*count).checked_mul(stone_gas).expect("overflow");
            (stwo_total, stone_total)
        })
        // Sum stwo and stone gas separately.
        .try_fold((0u64, 0u64), |(acc_stwo, acc_stone), (stwo, stone)| {
            Some((acc_stwo.checked_add(stwo)?, acc_stone.checked_add(stone)?))
        })
        .expect("overflow in sum");
    let expected_builtin_gas_delta = total_stwo_gas.abs_diff(total_stone_gas);

    assert_eq!(
        result.bouncer_weights.proving_gas.0.abs_diff(result.bouncer_weights.sierra_gas.0),
        expected_builtin_gas_delta,
        "|Proving gas: {} - Sierra gas: {}| ≠ builtins gap: {}",
        result.bouncer_weights.proving_gas.0,
        result.bouncer_weights.sierra_gas.0,
        expected_builtin_gas_delta
    );
}

fn build_state_and_executed(
    block_context: &BlockContext,
    cairo_version: CairoVersion,
    declare_with_casm_hash_v1: bool,
) -> (CachedState<DictStateReader>, HashSet<ClassHash>) {
    let TestInitData { state, account_address, contract_address, nonce_manager: _ } =
        create_init_data_for_compiled_class_hash_migration_test(
            &block_context.chain_info,
            cairo_version,
            declare_with_casm_hash_v1,
        );

    let executed_class_hashes = HashSet::from([
        state.get_class_hash_at(account_address).unwrap(),
        state.get_class_hash_at(contract_address).unwrap(),
    ]);

    (state, executed_class_hashes)
}

/// Ensures `CasmHashMigrationData::from_state` produces migration data only when migration is
/// enabled, classes use v1 hashes, and the Cairo version is not Cairo0.
#[rstest]
#[cfg_attr(feature = "cairo_native", case(CairoVersion::Cairo1(RunnableCairo1::Native)))]
#[case(CairoVersion::Cairo1(RunnableCairo1::Casm))]
fn class_hash_migration_data_from_state(
    #[case] cairo_version: CairoVersion,
    #[values(true, false)] enable_casm_hash_migration: bool,
    #[values(true, false)] declare_with_casm_hash_v1: bool,
) {
    let mut block_context = BlockContext::create_for_account_testing();
    block_context.versioned_constants.enable_casm_hash_migration = enable_casm_hash_migration;
    let should_migrate =
        enable_casm_hash_migration && declare_with_casm_hash_v1 && !cairo_version.is_cairo0();

    let (state, executed) =
        build_state_and_executed(&block_context, cairo_version, declare_with_casm_hash_v1);

    let migration_data =
        CasmHashMigrationData::from_state(&state, &executed, &block_context.versioned_constants)
            .unwrap();

    // Assert class-hash mapping.
    let mut expected = HashMap::new();
    if should_migrate {
        for class_hash in &executed {
            let compiled_class = state.get_compiled_class(*class_hash).unwrap();
            let v2_hash = state.get_compiled_class_hash_v2(*class_hash, &compiled_class).unwrap();
            let v1_hash = state.get_compiled_class_hash(*class_hash).unwrap();
            expected.insert(*class_hash, (v2_hash, v1_hash));
        }
    }
    assert_eq!(migration_data.class_hashes_to_migrate, expected);

    // Assert migration gas.
    let migration_sierra_gas = migration_data.to_gas(
        &block_context.versioned_constants.os_constants.gas_costs.builtins,
        &block_context.versioned_constants,
    );
    let migration_proving_gas = migration_data.to_gas(
        &block_context.bouncer_config.builtin_gas_costs(),
        &block_context.versioned_constants,
    );

    if should_migrate {
        expect![[r#"
<<<<<<< HEAD
            112178037
||||||| 01e4b43fa6
            111447819
=======
            113153888
>>>>>>> origin/main-v0.14.4
        "#]]
        .assert_debug_eq(&migration_sierra_gas.0);
        expect![[r#"
<<<<<<< HEAD
            242554191
||||||| 01e4b43fa6
            241056552
=======
            244879629
>>>>>>> origin/main-v0.14.4
        "#]]
        .assert_debug_eq(&migration_proving_gas.0);
    } else {
        assert_eq!(migration_sierra_gas, GasAmount::ZERO);
        assert_eq!(migration_proving_gas, GasAmount::ZERO);
    }
}

/// Ensures `get_tx_weights` adds the migration gas when (and only when) migration is applicable.
#[rstest]
#[cfg_attr(feature = "cairo_native", case(CairoVersion::Cairo1(RunnableCairo1::Native)))]
#[case(CairoVersion::Cairo1(RunnableCairo1::Casm))]
#[case(CairoVersion::Cairo0)]
fn get_tx_weights_applies_migration_gas_delta(
    #[case] cairo_version: CairoVersion,
    #[values(true, false)] declare_with_casm_hash_v1: bool,
) {
    let mut bc_migration_enabled = BlockContext::create_for_account_testing();
    bc_migration_enabled.versioned_constants.enable_casm_hash_migration = true;

    let mut vc_migration_disabled = bc_migration_enabled.versioned_constants.clone();
    vc_migration_disabled.enable_casm_hash_migration = false;

    let (state, executed) =
        build_state_and_executed(&bc_migration_enabled, cairo_version, declare_with_casm_hash_v1);

    // Expected migration gas computed directly from state.
    let migration_data = CasmHashMigrationData::from_state(
        &state,
        &executed,
        &bc_migration_enabled.versioned_constants,
    )
    .unwrap();

    let migration_applicable = !cairo_version.is_cairo0() && declare_with_casm_hash_v1;

    // Sanity check - class hashes to migrate empty only when migration is not applicable.
    if !migration_applicable {
        assert!(migration_data.class_hashes_to_migrate.is_empty());
    } else {
        assert!(!migration_data.class_hashes_to_migrate.is_empty());
    }

    let expected_migration_sierra_gas = migration_data.to_gas(
        &bc_migration_enabled.versioned_constants.os_constants.gas_costs.builtins,
        &bc_migration_enabled.versioned_constants,
    );
    let expected_migration_proving_gas = migration_data.to_gas(
        &bc_migration_enabled.bouncer_config.builtin_gas_costs(),
        &bc_migration_enabled.versioned_constants,
    );

    // Sanity check - migration gas is zero only when not applicable.
    if !migration_applicable {
        assert_eq!(expected_migration_sierra_gas, GasAmount::ZERO);
        assert_eq!(expected_migration_proving_gas, GasAmount::ZERO);
    } else {
        assert_ne!(expected_migration_sierra_gas, GasAmount::ZERO);
        assert_ne!(expected_migration_proving_gas, GasAmount::ZERO);
    }

    // Actual weights - migration disabled.
    let weights_migration_disabled = get_tx_weights(
        &state,
        &executed,
        0,
        0, // n_visited_contract_entries
        &TransactionResources::default(),
        &StateMaps::default().keys(),
        &vc_migration_disabled,
        &CairoPrimitiveCounterMap::default(),
        &bc_migration_enabled.bouncer_config,
        GasAmount::ZERO,
    )
    .unwrap();

    // Sanity check - class hashes to migrate are empty when migration is disabled.
    assert!(weights_migration_disabled.class_hashes_to_migrate.is_empty());

    // Actual weights - migration enabled.
    let weights_migration_enabled = get_tx_weights(
        &state,
        &executed,
        0,
        0, // n_visited_contract_entries
        &TransactionResources::default(),
        &StateMaps::default().keys(),
        &bc_migration_enabled.versioned_constants,
        &CairoPrimitiveCounterMap::default(),
        &bc_migration_enabled.bouncer_config,
        GasAmount::ZERO,
    )
    .unwrap();

    // Class-hash mapping propagates only when migration is applicable.
    assert_eq!(
        weights_migration_enabled.class_hashes_to_migrate,
        migration_data.class_hashes_to_migrate
    );

    // Delta(with_migration − without_migration) must equal computed migration gas.
    let sierra_migration_delta = weights_migration_enabled.bouncer_weights.sierra_gas
        - weights_migration_disabled.bouncer_weights.sierra_gas;

    let proving_migration_delta = weights_migration_enabled.bouncer_weights.proving_gas
        - weights_migration_disabled.bouncer_weights.proving_gas;

    assert_eq!(sierra_migration_delta, expected_migration_sierra_gas);
    assert_eq!(proving_migration_delta, expected_migration_proving_gas);
}
