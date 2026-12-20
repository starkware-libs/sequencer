use std::sync::{Arc, LazyLock};
use std::vec;

use apollo_config::behavior_mode::BehaviorMode;
use apollo_gateway_config::compiler_version::{VersionId, VersionIdError};
use apollo_gateway_config::config::StatelessTransactionValidatorConfig;
use assert_matches::assert_matches;
use blockifier::test_utils::create_valid_proof_facts_for_testing;
use rstest::rstest;
use starknet_api::block::GasPrice;
use starknet_api::core::{EntryPointSelector, L2_ADDRESS_UPPER_BOUND};
use starknet_api::data_availability::DataAvailabilityMode;
use starknet_api::execution_resources::GasAmount;
use starknet_api::rpc_transaction::EntryPointByType;
use starknet_api::state::{EntryPoint, SierraContractClass};
use starknet_api::test_utils::declare::rpc_declare_tx;
use starknet_api::transaction::fields::{
    AccountDeploymentData,
    AllResourceBounds,
    PaymasterData,
    Proof,
    ProofFacts,
    ProofVersion,
    ResourceBounds,
    TransactionSignature,
};
use starknet_api::{
    calldata,
    contract_address,
    declare_tx_args,
    felt,
    proof,
    proof_facts,
    StarknetApiError,
};
use starknet_types_core::felt::Felt;

use crate::errors::StatelessTransactionValidatorResult;
use crate::stateless_transaction_validator::{
    StatelessTransactionValidator,
    StatelessTransactionValidatorError,
};
use crate::test_utils::{
    create_sierra_program,
    rpc_tx_for_testing,
    RpcTransactionArgs,
    TransactionType,
    NON_EMPTY_RESOURCE_BOUNDS,
};

fn stateless_validator(
    config: StatelessTransactionValidatorConfig,
) -> StatelessTransactionValidator {
    StatelessTransactionValidator { config, behavior_mode: BehaviorMode::default() }
}

static DEFAULT_VALIDATOR_CONFIG: LazyLock<StatelessTransactionValidatorConfig> =
    LazyLock::new(StatelessTransactionValidatorConfig::default);
static MIN_SIERRA_VERSION: LazyLock<VersionId> = LazyLock::new(|| VersionId::new(1, 1, 0));
static MAX_SIERRA_VERSION: LazyLock<VersionId> = LazyLock::new(|| VersionId::new(1, 5, usize::MAX));

static DEFAULT_VALIDATOR_CONFIG_FOR_TESTING: LazyLock<StatelessTransactionValidatorConfig> =
    LazyLock::new(|| StatelessTransactionValidatorConfig {
        validate_resource_bounds: false,
        min_gas_price: 0,
        max_l2_gas_amount: 1_000_000_000,
        max_calldata_length: 10,
        max_signature_length: 1,
        max_proof_size: 10,
        min_proof_size: 0,
        max_contract_bytecode_size: 100_000,
        max_contract_class_object_size: 100_000,
        min_sierra_version: *MIN_SIERRA_VERSION,
        max_sierra_version: *MAX_SIERRA_VERSION,
        allow_client_side_proving: true,
    });

#[rstest]
#[case::valid_l1_gas(
    StatelessTransactionValidatorConfig {
        validate_resource_bounds: true,
        ..*DEFAULT_VALIDATOR_CONFIG_FOR_TESTING
    },
    RpcTransactionArgs {
        resource_bounds: AllResourceBounds {
            l1_gas: NON_EMPTY_RESOURCE_BOUNDS,
            ..Default::default()
        },
        ..Default::default()
    }
)]
#[case::valid_l2_gas(
    StatelessTransactionValidatorConfig {
        validate_resource_bounds: true,
        ..*DEFAULT_VALIDATOR_CONFIG_FOR_TESTING
    },
    RpcTransactionArgs {
        resource_bounds: AllResourceBounds {
            l2_gas: NON_EMPTY_RESOURCE_BOUNDS,
            ..Default::default()
        },
        ..Default::default()
    }
)]
#[case::valid_l1_and_l2_gas(
    StatelessTransactionValidatorConfig {
        validate_resource_bounds: true,
        ..*DEFAULT_VALIDATOR_CONFIG_FOR_TESTING
    },
    RpcTransactionArgs {
        resource_bounds: AllResourceBounds {
            l1_gas: NON_EMPTY_RESOURCE_BOUNDS,
            l2_gas: NON_EMPTY_RESOURCE_BOUNDS,
            ..Default::default()
        },
        ..Default::default()
    }
)]
#[case::valid_l1_data_gas(
    StatelessTransactionValidatorConfig {
        validate_resource_bounds: true,
        ..*DEFAULT_VALIDATOR_CONFIG_FOR_TESTING
    },
    RpcTransactionArgs {
        resource_bounds: AllResourceBounds {
            l1_data_gas: NON_EMPTY_RESOURCE_BOUNDS,
            ..Default::default()
        },
        ..Default::default()
    }
)]
#[case::valid_l2_gas_amount_within_limit(
    StatelessTransactionValidatorConfig {
        validate_resource_bounds: true,
        max_l2_gas_amount: 100,
        ..*DEFAULT_VALIDATOR_CONFIG_FOR_TESTING
    },
    RpcTransactionArgs {
        resource_bounds: AllResourceBounds {
            l2_gas: ResourceBounds {
                max_amount: GasAmount(50),
                ..NON_EMPTY_RESOURCE_BOUNDS
            },
            ..Default::default()
        },
        ..Default::default()
    }
)]
#[case::non_empty_valid_calldata(
    DEFAULT_VALIDATOR_CONFIG_FOR_TESTING.clone(),
    RpcTransactionArgs { calldata: calldata![Felt::ONE], ..Default::default()}
)]
#[case::non_empty_valid_signature(
    DEFAULT_VALIDATOR_CONFIG_FOR_TESTING.clone(),
    RpcTransactionArgs { signature: TransactionSignature(vec![Felt::ONE].into()), ..Default::default()}
)]
#[case::client_side_proving(
    DEFAULT_VALIDATOR_CONFIG_FOR_TESTING.clone(),
    RpcTransactionArgs { proof_facts: create_valid_proof_facts_for_testing(), proof: Proof::proof_for_testing(), ..Default::default()}
)]
#[case::client_side_proving_disabled(
    StatelessTransactionValidatorConfig {
        allow_client_side_proving: false,
        ..*DEFAULT_VALIDATOR_CONFIG_FOR_TESTING
    },
    RpcTransactionArgs::default()
)]
#[case::valid_tx(DEFAULT_VALIDATOR_CONFIG_FOR_TESTING.clone(), RpcTransactionArgs::default())]
fn test_positive_flow(
    #[case] config: StatelessTransactionValidatorConfig,
    #[case] rpc_tx_args: RpcTransactionArgs,
    #[values(TransactionType::Declare, TransactionType::DeployAccount, TransactionType::Invoke)]
    tx_type: TransactionType,
) {
    let tx_validator = stateless_validator(config);

    let tx = rpc_tx_for_testing(tx_type, rpc_tx_args);

    assert_matches!(tx_validator.validate(&tx), Ok(()));
}

#[rstest]
#[case::l2_gas_amount_out_of_limit(
    StatelessTransactionValidatorConfig {
        validate_resource_bounds: true,
        max_l2_gas_amount: 100,
        ..*DEFAULT_VALIDATOR_CONFIG_FOR_TESTING
    },
    RpcTransactionArgs {
        resource_bounds: AllResourceBounds {
            l2_gas: ResourceBounds {
                max_amount: GasAmount(200),
                ..NON_EMPTY_RESOURCE_BOUNDS
            },
            ..Default::default()
        },
        ..Default::default()
    }
)]
fn valid_l2_gas_amount_on_declare(
    #[case] config: StatelessTransactionValidatorConfig,
    #[case] rpc_tx_args: RpcTransactionArgs,
) {
    let tx_type = TransactionType::Declare;
    let tx_validator = stateless_validator(config);

    let tx = rpc_tx_for_testing(tx_type, rpc_tx_args);

    assert_matches!(tx_validator.validate(&tx), Ok(()));
}

#[rstest]
#[case::zero_resource_bounds(
    RpcTransactionArgs {
        resource_bounds: AllResourceBounds::default(),
        ..Default::default()
    },
    StatelessTransactionValidatorError::ZeroResourceBounds {
        resource_bounds: AllResourceBounds::default()
    },
)]
#[case::max_l2_gas_price_below_min(
    RpcTransactionArgs {
        resource_bounds: AllResourceBounds {
            l2_gas: ResourceBounds {
                max_price_per_unit: GasPrice(DEFAULT_VALIDATOR_CONFIG.min_gas_price - 1),
                ..NON_EMPTY_RESOURCE_BOUNDS
            },
            ..Default::default()
        },
        ..Default::default()
    },
    StatelessTransactionValidatorError::MaxGasPriceTooLow {
        gas_price: GasPrice(DEFAULT_VALIDATOR_CONFIG.min_gas_price - 1),
        min_gas_price: DEFAULT_VALIDATOR_CONFIG.min_gas_price
    },
)]
fn test_invalid_resource_bounds(
    #[case] rpc_tx_args: RpcTransactionArgs,
    #[case] expected_error: StatelessTransactionValidatorError,
    #[values(TransactionType::Declare, TransactionType::DeployAccount, TransactionType::Invoke)]
    tx_type: TransactionType,
) {
    let tx_validator = stateless_validator(DEFAULT_VALIDATOR_CONFIG.to_owned());

    let tx = rpc_tx_for_testing(tx_type, rpc_tx_args);

    assert_eq!(tx_validator.validate(&tx).unwrap_err(), expected_error);
}

#[rstest]
#[case::max_l2_gas_amount_too_high(
    RpcTransactionArgs {
        resource_bounds: AllResourceBounds {
            l2_gas: ResourceBounds {
                max_amount: GasAmount(DEFAULT_VALIDATOR_CONFIG.max_l2_gas_amount + 1),
                max_price_per_unit: GasPrice(DEFAULT_VALIDATOR_CONFIG.min_gas_price),
            },
            ..Default::default()
        },
        ..Default::default()
    },
    StatelessTransactionValidatorError::MaxGasAmountTooHigh {
        gas_amount: GasAmount(DEFAULT_VALIDATOR_CONFIG.max_l2_gas_amount + 1),
        max_gas_amount: DEFAULT_VALIDATOR_CONFIG.max_l2_gas_amount
    },
)]
fn test_invalid_max_l2_gas_amount(
    #[case] rpc_tx_args: RpcTransactionArgs,
    #[case] expected_error: StatelessTransactionValidatorError,
    #[values(TransactionType::DeployAccount, TransactionType::Invoke)] tx_type: TransactionType,
) {
    let tx_validator = stateless_validator(DEFAULT_VALIDATOR_CONFIG.to_owned());

    let tx = rpc_tx_for_testing(tx_type, rpc_tx_args);

    assert_eq!(tx_validator.validate(&tx).unwrap_err(), expected_error);
}

#[rstest]
#[case::calldata_too_long(
    StatelessTransactionValidatorConfig {
        max_calldata_length: 1,
        ..*DEFAULT_VALIDATOR_CONFIG_FOR_TESTING
    },
    RpcTransactionArgs { calldata: calldata![Felt::ONE, Felt::TWO], ..Default::default() },
    StatelessTransactionValidatorError::CalldataTooLong {
        calldata_length: 2,
        max_calldata_length: 1
    },
    vec![TransactionType::DeployAccount, TransactionType::Invoke],
)]
#[case::client_side_proving_calldata_too_long(
    StatelessTransactionValidatorConfig {
        max_calldata_length: 1,
        ..*DEFAULT_VALIDATOR_CONFIG_FOR_TESTING
    },
    RpcTransactionArgs { calldata: calldata![Felt::ONE], proof_facts: proof_facts![Felt::TWO], ..Default::default() },
    StatelessTransactionValidatorError::CalldataTooLong {
        calldata_length: 2,
        max_calldata_length: 1
    },
    vec![TransactionType::Invoke],
)]
#[case::signature_too_long(
    DEFAULT_VALIDATOR_CONFIG_FOR_TESTING.clone(),
    RpcTransactionArgs {
        signature: TransactionSignature(vec![Felt::ONE, Felt::TWO].into()),
        ..Default::default()
    },
    StatelessTransactionValidatorError::SignatureTooLong {
        signature_length: 2,
        max_signature_length: 1
    },
    vec![TransactionType::Declare, TransactionType::DeployAccount, TransactionType::Invoke],
)]
#[case::client_side_proving_proof_too_large(
    StatelessTransactionValidatorConfig {
        max_proof_size: 1,
        ..*DEFAULT_VALIDATOR_CONFIG_FOR_TESTING
    },
    RpcTransactionArgs { proof_facts: proof_facts![Felt::ONE], proof: proof![1, 2], ..Default::default() },
    StatelessTransactionValidatorError::ProofTooLarge {
        proof_size: 2,
        max_proof_size: 1
    },
    vec![TransactionType::Invoke],
)]
#[case::client_side_proving_proof_too_small(
    StatelessTransactionValidatorConfig {
        min_proof_size: 3,
        ..*DEFAULT_VALIDATOR_CONFIG_FOR_TESTING
    },
    RpcTransactionArgs { proof_facts: proof_facts![Felt::ONE], proof: proof![1, 2], ..Default::default() },
    StatelessTransactionValidatorError::ProofTooSmall {
        proof_size: 2,
        min_proof_size: 3
    },
    vec![TransactionType::Invoke],
)]
#[case::nonce_data_availability_mode(
    DEFAULT_VALIDATOR_CONFIG_FOR_TESTING.clone(),
    RpcTransactionArgs {
        nonce_data_availability_mode: DataAvailabilityMode::L2,
        ..Default::default()
    },
    StatelessTransactionValidatorError::InvalidDataAvailabilityMode {
        field_name: "nonce".to_string()
    },
    vec![TransactionType::Declare, TransactionType::DeployAccount, TransactionType::Invoke],
)]
#[case::fee_data_availability_mode(
    DEFAULT_VALIDATOR_CONFIG_FOR_TESTING.clone(),
    RpcTransactionArgs {
        fee_data_availability_mode: DataAvailabilityMode::L2,
        ..Default::default()
    },
    StatelessTransactionValidatorError::InvalidDataAvailabilityMode {
        field_name: "fee".to_string()
    },
    vec![TransactionType::Declare, TransactionType::DeployAccount, TransactionType::Invoke],
)]
#[case::non_empty_account_deployment_data(
    DEFAULT_VALIDATOR_CONFIG_FOR_TESTING.clone(),
    RpcTransactionArgs {
        account_deployment_data: AccountDeploymentData(vec![felt!(1_u128)]),
        ..Default::default()
    },
    StatelessTransactionValidatorError::NonEmptyField {
        field_name: "account_deployment_data".to_string()
    },
    vec![TransactionType::Declare, TransactionType::Invoke],
)]
#[case::non_empty_paymaster_data(
    DEFAULT_VALIDATOR_CONFIG_FOR_TESTING.clone(),
    RpcTransactionArgs {
        paymaster_data: PaymasterData(vec![felt!(1_u128)]),
        ..Default::default()
    },
    StatelessTransactionValidatorError::NonEmptyField {
        field_name: "paymaster_data".to_string()
    },
    vec![TransactionType::Declare, TransactionType::Invoke],
)]
#[case::contract_address_1(
    DEFAULT_VALIDATOR_CONFIG_FOR_TESTING.clone(),
    RpcTransactionArgs {
        sender_address: contract_address!(1_u32),
        ..Default::default()
    },
    StatelessTransactionValidatorError::StarknetApiError(StarknetApiError::OutOfRange {
        string: format!("[0x2, {})", Felt::from(*L2_ADDRESS_UPPER_BOUND))
    }),
    vec![TransactionType::Declare, TransactionType::Invoke],
)]
#[case::contract_address_upper_bound(
    DEFAULT_VALIDATOR_CONFIG_FOR_TESTING.clone(),
    RpcTransactionArgs {
        sender_address: contract_address!("7FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF00"),
        ..Default::default()
    },
    StatelessTransactionValidatorError::StarknetApiError(StarknetApiError::OutOfRange {
        string: format!("[0x2, {})", Felt::from(*L2_ADDRESS_UPPER_BOUND))
    }),
    vec![TransactionType::Declare, TransactionType::Invoke],
)]
fn test_invalid_tx(
    #[case] config: StatelessTransactionValidatorConfig,
    #[case] rpc_tx_args: RpcTransactionArgs,
    #[case] expected_error: StatelessTransactionValidatorError,
    #[case] tx_types: Vec<TransactionType>,
) {
    let tx_validator = stateless_validator(config);
    for tx_type in tx_types {
        let tx = rpc_tx_for_testing(tx_type, rpc_tx_args.clone());

        assert_eq!(tx_validator.validate(&tx).unwrap_err(), expected_error);
    }
}

#[rstest]
#[case::sierra_program_length_zero(
    vec![],
    StatelessTransactionValidatorError::InvalidSierraVersion (
        VersionIdError::InvalidVersion {
            message: "Failed to retrieve version from the program: insufficient length. Expected \
                     at least 6 felts (got 0).".into()
        }
    )
)]
#[case::sierra_program_length_one(
    vec![felt!(1_u128)],
    StatelessTransactionValidatorError::InvalidSierraVersion (
        VersionIdError::InvalidVersion {
            message: "Failed to retrieve version from the program: insufficient length. Expected \
                     at least 6 felts (got 1).".into()
        }
    )
)]
#[case::sierra_program_length_three(
    vec![felt!(1_u128), felt!(3_u128), felt!(0_u128)],
    StatelessTransactionValidatorError::InvalidSierraVersion (
        VersionIdError::InvalidVersion {
            message: "Failed to retrieve version from the program: insufficient length. Expected \
                     at least 6 felts (got 3).".into()
        }
    )
)]
#[case::sierra_program_length_four(
    vec![felt!(1_u128), felt!(3_u128), felt!(0_u128), felt!(0_u128)],
    StatelessTransactionValidatorError::InvalidSierraVersion (
        VersionIdError::InvalidVersion {
            message: "Failed to retrieve version from the program: insufficient length. Expected \
                     at least 6 felts (got 4).".into()
        }
    )
)]
#[case::invalid_character_in_sierra_version(
    vec![
            felt!(1_u128),
            felt!(3_u128),
            felt!(0x10000000000000000_u128), // Does not fit into a usize.
            felt!(0_u128),
            felt!(0_u128),
            felt!(0_u128),
    ],
    StatelessTransactionValidatorError::InvalidSierraVersion (
            VersionIdError::InvalidVersion {
                message: "Error extracting version ID from Sierra program: \
                         Invalid input for deserialization.".into()
            }
        )
    )
]
#[case::sierra_version_too_low(
    create_sierra_program(&VersionId::new(0,3,0)),
    StatelessTransactionValidatorError::UnsupportedSierraVersion {
            version: VersionId::new(0,3,0),
            min_version: *MIN_SIERRA_VERSION,
            max_version: *MAX_SIERRA_VERSION,
    })
]
#[case::sierra_version_too_high(
    create_sierra_program(&VersionId::new(1,6,0)),
    StatelessTransactionValidatorError::UnsupportedSierraVersion {
            version: VersionId::new(1,6,0),
            min_version: *MIN_SIERRA_VERSION,
            max_version: *MAX_SIERRA_VERSION,
    })
]
fn test_declare_sierra_version_failure(
    #[case] sierra_program: Vec<Felt>,
    #[case] expected_error: StatelessTransactionValidatorError,
) {
    let tx_validator = stateless_validator(DEFAULT_VALIDATOR_CONFIG_FOR_TESTING.clone());

    let contract_class = SierraContractClass { sierra_program, ..Default::default() };
    let tx = rpc_declare_tx(declare_tx_args!(), contract_class);

    assert_eq!(tx_validator.validate(&tx).unwrap_err(), expected_error);
}

#[rstest]
#[case::min_sierra_version(create_sierra_program(&MIN_SIERRA_VERSION))]
#[case::valid_sierra_version(create_sierra_program(&VersionId::new( 1, 3, 0 )))]
#[case::max_sierra_version_patch_zero(create_sierra_program(
    &VersionId::new( MAX_SIERRA_VERSION.0.major, MAX_SIERRA_VERSION.0.minor, 0)
))]
#[case::max_sierra_version_patch_non_trivial(create_sierra_program(
    &VersionId::new(MAX_SIERRA_VERSION.0.major, MAX_SIERRA_VERSION.0.minor, 1)
))]
#[case::max_sierra_version(create_sierra_program(&MAX_SIERRA_VERSION))]
fn test_declare_sierra_version_sucsses(#[case] sierra_program: Vec<Felt>) {
    let tx_validator = stateless_validator(DEFAULT_VALIDATOR_CONFIG_FOR_TESTING.clone());

    let contract_class = SierraContractClass { sierra_program, ..Default::default() };
    let tx = rpc_declare_tx(declare_tx_args!(), contract_class);

    assert_matches!(tx_validator.validate(&tx), Ok(()));
}

#[test]
fn test_declare_contract_class_size_too_long() {
    let config_max_contract_class_object_size = 100; // Some arbitrary value, which will fail the test.
    let tx_validator = stateless_validator(StatelessTransactionValidatorConfig {
        max_contract_class_object_size: config_max_contract_class_object_size,
        ..*DEFAULT_VALIDATOR_CONFIG_FOR_TESTING
    });
    let contract_class = SierraContractClass {
        sierra_program: create_sierra_program(&MIN_SIERRA_VERSION),
        ..Default::default()
    };
    let contract_class_length = serde_json::to_string(&contract_class).unwrap().len();
    let tx = rpc_declare_tx(declare_tx_args!(), contract_class);

    assert_matches!(
        tx_validator.validate(&tx).unwrap_err(),
        StatelessTransactionValidatorError::ContractClassObjectSizeTooLarge {
            contract_class_object_size, max_contract_class_object_size
        } if (
            contract_class_object_size, max_contract_class_object_size
        ) == (contract_class_length, config_max_contract_class_object_size)
    )
}

#[test]
fn test_declare_contract_bytecode_size_too_long() {
    let sierra_program = create_sierra_program(&MIN_SIERRA_VERSION);
    assert!(sierra_program.len() > 1);
    let tx_validator = stateless_validator(StatelessTransactionValidatorConfig {
        max_contract_bytecode_size: sierra_program.len() - 1,
        ..*DEFAULT_VALIDATOR_CONFIG_FOR_TESTING
    });

    let tx = rpc_declare_tx(
        declare_tx_args!(),
        SierraContractClass { sierra_program, ..Default::default() },
    );

    assert_matches!(
        tx_validator.validate(&tx),
        Err(StatelessTransactionValidatorError::ContractBytecodeSizeTooLarge { .. })
    );
}

#[rstest]
#[case::valid(
    vec![
        EntryPoint { selector: EntryPointSelector(felt!(1_u128)), ..Default::default() },
        EntryPoint { selector: EntryPointSelector(felt!(2_u128)), ..Default::default() }
    ],
    Ok(())
)]
#[case::no_entry_points(
    vec![],
    Ok(())
)]
#[case::single_entry_point(
    vec![
        EntryPoint { selector: EntryPointSelector(felt!(1_u128)), ..Default::default() }
    ],
    Ok(())
)]
#[case::not_sorted(
    vec![
        EntryPoint { selector: EntryPointSelector(felt!(2_u128)), ..Default::default() },
        EntryPoint { selector: EntryPointSelector(felt!(1_u128)), ..Default::default() },
    ],
    Err(StatelessTransactionValidatorError::EntryPointsNotUniquelySorted)
)]
#[case::not_unique(
    vec![
        EntryPoint { selector: EntryPointSelector(felt!(1_u128)), ..Default::default() },
        EntryPoint { selector: EntryPointSelector(felt!(1_u128)), ..Default::default() },
    ],
    Err(StatelessTransactionValidatorError::EntryPointsNotUniquelySorted)
)]
#[case::many_entry_points(
    vec![
        EntryPoint { selector: EntryPointSelector(felt!(1_u128)), ..Default::default() },
        EntryPoint { selector: EntryPointSelector(felt!(2_u128)), ..Default::default() },
        EntryPoint { selector: EntryPointSelector(felt!(1_u128)), ..Default::default() },
    ],
    Err(StatelessTransactionValidatorError::EntryPointsNotUniquelySorted)
)]
fn test_declare_entry_points_not_sorted_by_selector(
    #[case] entry_points: Vec<EntryPoint>,
    #[case] expected: StatelessTransactionValidatorResult<()>,
) {
    let tx_validator = stateless_validator(DEFAULT_VALIDATOR_CONFIG_FOR_TESTING.clone());

    let contract_class = SierraContractClass {
        sierra_program: create_sierra_program(&MIN_SIERRA_VERSION),
        entry_points_by_type: EntryPointByType {
            constructor: entry_points.clone(),
            external: vec![],
            l1handler: vec![],
        },
        ..Default::default()
    };
    let tx = rpc_declare_tx(declare_tx_args!(), contract_class);

    assert_eq!(tx_validator.validate(&tx), expected);

    let contract_class = SierraContractClass {
        sierra_program: create_sierra_program(&MIN_SIERRA_VERSION),
        entry_points_by_type: EntryPointByType {
            constructor: vec![],
            external: entry_points.clone(),
            l1handler: vec![],
        },
        ..Default::default()
    };
    let tx = rpc_declare_tx(declare_tx_args!(), contract_class);

    assert_eq!(tx_validator.validate(&tx), expected);

    let contract_class = SierraContractClass {
        sierra_program: create_sierra_program(&MIN_SIERRA_VERSION),
        entry_points_by_type: EntryPointByType {
            constructor: vec![],
            external: vec![],
            l1handler: entry_points,
        },
        ..Default::default()
    };
    let tx = rpc_declare_tx(declare_tx_args!(), contract_class);

    assert_eq!(tx_validator.validate(&tx), expected);
}

#[rstest]
#[case::no_proof_data_allowed_when_disabled(false, None, None)]
#[case::proof_facts_only(false, Some(create_valid_proof_facts_for_testing()), None)]
#[case::proof_only(false, None, Some(Proof::proof_for_testing()))]
#[case::both_proof_and_facts(
    false,
    Some(create_valid_proof_facts_for_testing()),
    Some(Proof::proof_for_testing())
)]
#[case::enabled_accepts_both(
    true,
    Some(create_valid_proof_facts_for_testing()),
    Some(Proof::proof_for_testing())
)]
fn test_client_side_proving_flag(
    #[case] allow_client_side_proving: bool,
    #[case] proof_facts: Option<ProofFacts>,
    #[case] proof: Option<Proof>,
) {
    let config = StatelessTransactionValidatorConfig {
        allow_client_side_proving,
        ..*DEFAULT_VALIDATOR_CONFIG_FOR_TESTING
    };
    let tx_validator = stateless_validator(config);

    // Check for proof data before moving values.
    let has_proof_data = proof_facts.is_some() || proof.is_some();

    let rpc_tx_args = RpcTransactionArgs {
        proof_facts: proof_facts.unwrap_or_default(),
        proof: proof.unwrap_or_default(),
        ..Default::default()
    };

    let tx = rpc_tx_for_testing(TransactionType::Invoke, rpc_tx_args);

    // Disabled ⇒ reject txs with proof data.
    // Enabled  ⇒ always accept.
    if !allow_client_side_proving && has_proof_data {
        assert_eq!(
            tx_validator.validate(&tx).unwrap_err(),
            StatelessTransactionValidatorError::ClientSideProvingNotAllowed
        );
    } else {
        assert_matches!(tx_validator.validate(&tx), Ok(()));
    }
}

<<<<<<< HEAD
/// V2 proofs are accepted; V0 and V1 proofs are rejected, as the protocol no longer accepts them.
||||||| 01e4b43fa6
/// A proof whose version the gateway has been configured to stop accepting is rejected, even
/// though the protocol still allows it. The fixture proof facts are stamped V2, so only
/// `allow_proof_version_v2` gates them.
=======
/// Only V2 proofs are accepted; proofs stamped with any other supported version are rejected,
/// even where the protocol still allows them.
>>>>>>> origin/main-v0.14.4
#[rstest]
<<<<<<< HEAD
#[case::v2_allowed(ProofVersion::V2, true)]
#[case::v0_rejected(ProofVersion::V0, false)]
#[case::v1_rejected(ProofVersion::V1, false)]
fn test_allow_proof_version(#[case] proof_version: ProofVersion, #[case] should_pass: bool) {
    let mut proof_facts = create_valid_proof_facts_for_testing();
    Arc::make_mut(&mut proof_facts.0)[0] = proof_version.as_felt();
||||||| 01e4b43fa6
#[case::v2_allowed(true, true)]
#[case::v2_disallowed(false, false)]
fn test_allow_proof_version(#[case] allow_proof_version_v2: bool, #[case] should_pass: bool) {
    let config = StatelessTransactionValidatorConfig {
        allow_proof_version_v2,
        ..*DEFAULT_VALIDATOR_CONFIG_FOR_TESTING
    };
=======
#[case::v0(ProofVersion::V0)]
#[case::v1(ProofVersion::V1)]
#[case::v2(ProofVersion::V2)]
fn test_allowed_proof_version(#[case] proof_version: ProofVersion) {
    let mut proof_facts = create_valid_proof_facts_for_testing();
    Arc::make_mut(&mut proof_facts.0)[0] = proof_version.as_felt();
>>>>>>> origin/main-v0.14.4
    let tx = rpc_tx_for_testing(
        TransactionType::Invoke,
        RpcTransactionArgs { proof_facts, proof: Proof::proof_for_testing(), ..Default::default() },
    );

<<<<<<< HEAD
    let result = stateless_validator(DEFAULT_VALIDATOR_CONFIG_FOR_TESTING.clone()).validate(&tx);
    if should_pass {
||||||| 01e4b43fa6
    let result = stateless_validator(config).validate(&tx);
    if should_pass {
=======
    let result = stateless_validator(DEFAULT_VALIDATOR_CONFIG_FOR_TESTING.clone()).validate(&tx);
    if proof_version == ProofVersion::V2 {
>>>>>>> origin/main-v0.14.4
        assert_matches!(result, Ok(()));
    } else {
        assert_eq!(
            result.unwrap_err(),
            StatelessTransactionValidatorError::ProofVersionNotAllowed { proof_version }
        );
    }
}

// Tests that the proof facts and the proof must be either both empty or both non-empty.
#[rstest]
#[case::both_empty(ProofFacts::default(), Proof::default(), true)]
#[case::both_non_empty(create_valid_proof_facts_for_testing(), Proof::proof_for_testing(), true)]
#[case::proof_facts_only(create_valid_proof_facts_for_testing(), Proof::default(), false)]
#[case::proof_only(ProofFacts::default(), Proof::proof_for_testing(), false)]
fn test_proof_facts_and_proof_consistency(
    #[case] proof_facts: ProofFacts,
    #[case] proof: Proof,
    #[case] should_pass: bool,
) {
    let expected_has_proof_facts = !proof_facts.is_empty();
    let expected_has_proof = !proof.is_empty();
    let config = StatelessTransactionValidatorConfig {
        allow_client_side_proving: true,
        ..*DEFAULT_VALIDATOR_CONFIG_FOR_TESTING
    };
    let tx_validator = stateless_validator(config);

    let rpc_tx_args = RpcTransactionArgs { proof_facts, proof, ..Default::default() };

    let tx = rpc_tx_for_testing(TransactionType::Invoke, rpc_tx_args);

    if should_pass {
        assert_matches!(tx_validator.validate(&tx), Ok(()));
    } else {
        assert_matches!(
            tx_validator.validate(&tx),
            Err(StatelessTransactionValidatorError::ProofFactsAndProofConsistency {
                has_proof_facts,
                has_proof,
            }) if has_proof_facts == expected_has_proof_facts && has_proof == expected_has_proof
        );
    }
}

// In Echonet mode replayed txs arrive with proof facts but no proof (mainnet's feeder strips
// it); the consistency check must accept that. A proof without facts is still rejected.
#[rstest]
#[case::both_empty(ProofFacts::default(), Proof::default(), true)]
#[case::both_non_empty(create_valid_proof_facts_for_testing(), Proof::proof_for_testing(), true)]
#[case::proof_facts_only(create_valid_proof_facts_for_testing(), Proof::default(), true)]
#[case::proof_only(ProofFacts::default(), Proof::proof_for_testing(), false)]
fn test_proof_facts_and_proof_consistency_in_echonet_mode(
    #[case] proof_facts: ProofFacts,
    #[case] proof: Proof,
    #[case] should_pass: bool,
) {
    let tx_validator = StatelessTransactionValidator {
        config: StatelessTransactionValidatorConfig {
            allow_client_side_proving: true,
            ..*DEFAULT_VALIDATOR_CONFIG_FOR_TESTING
        },
        behavior_mode: BehaviorMode::Echonet,
    };

    let rpc_tx_args = RpcTransactionArgs { proof_facts, proof, ..Default::default() };
    let tx = rpc_tx_for_testing(TransactionType::Invoke, rpc_tx_args);

    if should_pass {
        assert_matches!(tx_validator.validate(&tx), Ok(()));
    } else {
        assert_matches!(
            tx_validator.validate(&tx),
            Err(StatelessTransactionValidatorError::ProofFactsAndProofConsistency { .. })
        );
    }
}
