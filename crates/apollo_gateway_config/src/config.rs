use apollo_config::behavior_mode::BehaviorMode;
<<<<<<< HEAD
use apollo_versioned_constants::VersionedConstants;
||||||| 01e4b43fa6
use apollo_config::converters::{
    deserialize_comma_separated_str,
    serialize_optional_comma_separated,
};
use apollo_config::dumping::{
    prepend_sub_config_name,
    ser_optional_param,
    ser_optional_sub_config,
    ser_param,
    SerializeConfig,
};
use apollo_config::{ParamPath, ParamPrivacyInput, SerializedParam};
=======
use apollo_config::converters::{
    deserialize_comma_separated_str,
    serialize_optional_comma_separated,
};
use apollo_config::dumping::{
    prepend_sub_config_name,
    ser_optional_param,
    ser_optional_sub_config,
    ser_param,
    SerializeConfig,
};
use apollo_config::{ParamPath, ParamPrivacyInput, SerializedParam};
use apollo_versioned_constants::VersionedConstants;
>>>>>>> origin/main-v0.14.4
use blockifier::blockifier::config::{ContractClassManagerConfig, NativeClassesWhitelist};
use blockifier::blockifier_versioned_constants::VersionedConstantsOverrides;
use blockifier::context::ChainInfo;
use serde::{Deserialize, Serialize};
use starknet_api::core::{ContractAddress, Nonce};
use starknet_api::versioned_constants_logic::VersionedConstantsTrait;
use starknet_types_core::felt::Felt;
use url::Url;
use validator::Validate;

use crate::compiler_version::VersionId;

const DEFAULT_BUCKET_NAME: &str = "proof-archive";

// Compiling a declared Sierra class to CASM is CPU- and memory-intensive, and it happens during
// transaction ingestion before the transaction's signature and balance are verified. Bound the
// number of compilations running concurrently to protect the node from resource exhaustion.
//
// Derivation: compilations are served by the sierracompiler instances, so the safe per-gateway
// bound is the sierracompiler fleet's headroom divided across the gateway fleet, i.e.
// `per_instance_capacity * num_sierracompiler_instances / num_gateway_instances`. Observed
// sierracompiler usage per compilation is small (memory spike ~0.75% of an instance), so a single
// instance can absorb many concurrent compilations. 40 stays well within that envelope while still
// capping the blast radius of a declare flood; retune via the formula above if the
// sierracompiler/gateway instance ratio or per-instance capacity changes.
const DEFAULT_MAX_CONCURRENT_DECLARE_COMPILATIONS: usize = 40;

// Verifying a client-side proof is memory-intensive, and the blocking thread pool it runs on admits
// far more concurrent tasks than the gateway's memory can hold, so a burst of transactions carrying
// proofs can exhaust that memory. Peak verification memory is roughly this limit times the
// footprint of a single verification; keep that product well below the gateway's memory limit.
const DEFAULT_MAX_CONCURRENT_PROOF_VERIFICATIONS: usize = 8;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, Validate)]
pub struct GatewayStaticConfig {
    #[validate(nested)]
    pub stateless_tx_validator_config: StatelessTransactionValidatorConfig,
    #[validate(nested)]
    pub stateful_tx_validator_config: StatefulTransactionValidatorConfig,
    #[validate(nested)]
    pub contract_class_manager_config: ContractClassManagerConfig,
    pub chain_info: ChainInfo,
    pub block_declare: bool,
    pub authorized_declarer_accounts: Option<Vec<ContractAddress>>,
    /// Maximum number of Sierra-to-CASM compilations (triggered by declare transactions) allowed
    /// to run concurrently. Declares that arrive while this limit is reached are rejected
    /// immediately rather than queued.
    #[validate(range(min = 1))]
    pub max_concurrent_declare_compilations: usize,
    /// Maximum number of client-side proof verifications (triggered by invoke transactions that
    /// carry a proof) allowed to run concurrently. Transactions with a proof that arrive while
    /// this limit is reached are rejected immediately rather than queued.
    #[validate(range(min = 1))]
    pub max_concurrent_proof_verifications: usize,
    pub proof_archive_writer_config: ProofArchiveWriterConfig,
    pub behavior_mode: BehaviorMode,
    pub recorder_url: Url,
}

impl Default for GatewayStaticConfig {
    fn default() -> Self {
        Self {
            stateless_tx_validator_config: StatelessTransactionValidatorConfig::default(),
            stateful_tx_validator_config: StatefulTransactionValidatorConfig::default(),
            contract_class_manager_config: ContractClassManagerConfig {
                contract_cache_size: 300,
                ..Default::default()
            },
            chain_info: ChainInfo::default(),
            block_declare: false,
            authorized_declarer_accounts: None,
            max_concurrent_declare_compilations: DEFAULT_MAX_CONCURRENT_DECLARE_COMPILATIONS,
            max_concurrent_proof_verifications: DEFAULT_MAX_CONCURRENT_PROOF_VERIFICATIONS,
            proof_archive_writer_config: ProofArchiveWriterConfig::default(),
            behavior_mode: BehaviorMode::default(),
            recorder_url: "https://recorder_url"
                .parse()
                .expect("recorder_url must be a valid Recorder URL"),
        }
    }
}

<<<<<<< HEAD
||||||| 01e4b43fa6
impl SerializeConfig for GatewayStaticConfig {
    fn dump(&self) -> BTreeMap<ParamPath, SerializedParam> {
        let mut dump = BTreeMap::from_iter([ser_param(
            "block_declare",
            &self.block_declare,
            "If true, the gateway will block declare transactions.",
            ParamPrivacyInput::Public,
        )]);
        dump.extend(prepend_sub_config_name(
            self.stateless_tx_validator_config.dump(),
            "stateless_tx_validator_config",
        ));
        dump.extend(prepend_sub_config_name(
            self.stateful_tx_validator_config.dump(),
            "stateful_tx_validator_config",
        ));
        dump.extend(prepend_sub_config_name(
            self.contract_class_manager_config.dump(),
            "contract_class_manager_config",
        ));
        dump.extend(prepend_sub_config_name(self.chain_info.dump(), "chain_info"));
        dump.extend(ser_optional_param(
            &serialize_optional_comma_separated(&self.authorized_declarer_accounts),
            "".to_string(),
            "authorized_declarer_accounts",
            "Authorized declarer accounts. If set, only these accounts can declare new contracts. \
             Addresses are in hex format and separated by a comma with no space.",
            ParamPrivacyInput::Public,
        ));
        dump.extend([ser_param(
            "max_concurrent_declare_compilations",
            &self.max_concurrent_declare_compilations,
            "Maximum number of Sierra-to-CASM compilations (triggered by declare transactions) \
             allowed to run concurrently. Declares arriving while this limit is reached are \
             rejected immediately.",
            ParamPrivacyInput::Public,
        )]);
        dump.extend(prepend_sub_config_name(
            self.proof_archive_writer_config.dump(),
            "proof_archive_writer_config",
        ));
        dump.extend([
            ser_param(
                "behavior_mode",
                &self.behavior_mode,
                "Behavior mode: 'starknet' for production, 'echonet' for test/replay mode.",
                ParamPrivacyInput::Public,
            ),
            ser_param(
                "recorder_url",
                &self.recorder_url,
                "The URL of the recorder service; used in Echonet mode to fetch the replayed \
                 network's Starknet version at startup.",
                ParamPrivacyInput::Public,
            ),
        ]);
        dump
    }
}

=======
impl SerializeConfig for GatewayStaticConfig {
    fn dump(&self) -> BTreeMap<ParamPath, SerializedParam> {
        let mut dump = BTreeMap::from_iter([ser_param(
            "block_declare",
            &self.block_declare,
            "If true, the gateway will block declare transactions.",
            ParamPrivacyInput::Public,
        )]);
        dump.extend(prepend_sub_config_name(
            self.stateless_tx_validator_config.dump(),
            "stateless_tx_validator_config",
        ));
        dump.extend(prepend_sub_config_name(
            self.stateful_tx_validator_config.dump(),
            "stateful_tx_validator_config",
        ));
        dump.extend(prepend_sub_config_name(
            self.contract_class_manager_config.dump(),
            "contract_class_manager_config",
        ));
        dump.extend(prepend_sub_config_name(self.chain_info.dump(), "chain_info"));
        dump.extend(ser_optional_param(
            &serialize_optional_comma_separated(&self.authorized_declarer_accounts),
            "".to_string(),
            "authorized_declarer_accounts",
            "Authorized declarer accounts. If set, only these accounts can declare new contracts. \
             Addresses are in hex format and separated by a comma with no space.",
            ParamPrivacyInput::Public,
        ));
        dump.extend([ser_param(
            "max_concurrent_declare_compilations",
            &self.max_concurrent_declare_compilations,
            "Maximum number of Sierra-to-CASM compilations (triggered by declare transactions) \
             allowed to run concurrently. Declares arriving while this limit is reached are \
             rejected immediately.",
            ParamPrivacyInput::Public,
        )]);
        dump.extend([ser_param(
            "max_concurrent_proof_verifications",
            &self.max_concurrent_proof_verifications,
            "Maximum number of client-side proof verifications (triggered by invoke transactions \
             that carry a proof) allowed to run concurrently. Transactions with a proof arriving \
             while this limit is reached are rejected immediately.",
            ParamPrivacyInput::Public,
        )]);
        dump.extend(prepend_sub_config_name(
            self.proof_archive_writer_config.dump(),
            "proof_archive_writer_config",
        ));
        dump.extend([
            ser_param(
                "behavior_mode",
                &self.behavior_mode,
                "Behavior mode: 'starknet' for production, 'echonet' for test/replay mode.",
                ParamPrivacyInput::Public,
            ),
            ser_param(
                "recorder_url",
                &self.recorder_url,
                "The URL of the recorder service; used in Echonet mode to fetch the replayed \
                 network's Starknet version at startup.",
                ParamPrivacyInput::Public,
            ),
        ]);
        dump
    }
}

>>>>>>> origin/main-v0.14.4
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize, Validate)]
pub struct GatewayConfig {
    #[validate(nested)]
    pub dynamic_config: GatewayDynamicConfig,
    #[validate(nested)]
    pub static_config: GatewayStaticConfig,
}

impl GatewayConfig {
    pub fn is_authorized_declarer(&self, declarer_address: &ContractAddress) -> bool {
        match &self.static_config.authorized_declarer_accounts {
            Some(allowed_accounts) => allowed_accounts.contains(declarer_address),
            None => true,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, Validate)]
pub struct GatewayDynamicConfig {
    pub native_classes_whitelist: NativeClassesWhitelist,
}

impl Default for GatewayDynamicConfig {
    fn default() -> Self {
        Self { native_classes_whitelist: NativeClassesWhitelist::All }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, Validate)]
pub struct StatelessTransactionValidatorConfig {
    // If true, ensures that at least one resource bound (L1, L2, or L1 data) is greater than zero.
    pub validate_resource_bounds: bool,
    pub min_gas_price: u128,
    pub max_l2_gas_amount: u64,
    pub max_calldata_length: usize,
    pub max_signature_length: usize,
    pub max_proof_size: usize,
    // Minimum size in bytes of a non-empty proof. An empty proof means the transaction carries no
    // proof and is not subject to this bound.
    pub min_proof_size: usize,

    // Declare txs specific config.
    pub max_contract_bytecode_size: usize,
    pub max_contract_class_object_size: usize,
    pub min_sierra_version: VersionId,
    pub max_sierra_version: VersionId,

    // If true, allows transactions with non-empty proof_facts or proof fields.
    pub allow_client_side_proving: bool,
}

impl Default for StatelessTransactionValidatorConfig {
    fn default() -> Self {
        StatelessTransactionValidatorConfig {
            validate_resource_bounds: true,
            min_gas_price: VersionedConstants::latest_constants().min_gas_price.0,
            max_l2_gas_amount: 1_210_000_000,
            max_calldata_length: 5000,
            max_signature_length: 4000,
            max_contract_bytecode_size: 81920,
            max_contract_class_object_size: 4089446,
            min_sierra_version: VersionId::new(1, 1, 0),
            max_sierra_version: VersionId::new(1, 10, usize::MAX),
            allow_client_side_proving: true,
            max_proof_size: 480000,
            min_proof_size: 50000,
        }
    }
}

<<<<<<< HEAD
||||||| 01e4b43fa6
impl SerializeConfig for StatelessTransactionValidatorConfig {
    fn dump(&self) -> BTreeMap<ParamPath, SerializedParam> {
        let members = BTreeMap::from_iter([
            ser_param(
                "validate_resource_bounds",
                &self.validate_resource_bounds,
                "If true, ensures that at least one resource bound (L1, L2, or L1 data) is \
                 greater than zero.",
                ParamPrivacyInput::Public,
            ),
            ser_param(
                "max_signature_length",
                &self.max_signature_length,
                "Limitation of signature length.",
                ParamPrivacyInput::Public,
            ),
            ser_param(
                "max_calldata_length",
                &self.max_calldata_length,
                "Limitation of calldata length.",
                ParamPrivacyInput::Public,
            ),
            ser_param(
                "max_contract_bytecode_size",
                &self.max_contract_bytecode_size,
                "Limitation of contract class bytecode size.",
                ParamPrivacyInput::Public,
            ),
            ser_param(
                "max_contract_class_object_size",
                &self.max_contract_class_object_size,
                "Limitation of contract class object size.",
                ParamPrivacyInput::Public,
            ),
            ser_param(
                "min_gas_price",
                &self.min_gas_price,
                "Minimum gas price for transactions.",
                ParamPrivacyInput::Public,
            ),
            ser_param(
                "max_l2_gas_amount",
                &self.max_l2_gas_amount,
                "Maximum allowed L2 gas amount for transactions.",
                ParamPrivacyInput::Public,
            ),
            ser_param(
                "allow_client_side_proving",
                &self.allow_client_side_proving,
                "If true, allows transactions with non-empty proof_facts or proof fields.",
                ParamPrivacyInput::Public,
            ),
            ser_param(
                "max_proof_size",
                &self.max_proof_size,
                "Limitation of proof size.",
                ParamPrivacyInput::Public,
            ),
            ser_param(
                "allow_proof_version_v1",
                &self.allow_proof_version_v1,
                "If true, allows proofs stamped with proof version V1.",
                ParamPrivacyInput::Public,
            ),
            ser_param(
                "allow_proof_version_v2",
                &self.allow_proof_version_v2,
                "If true, allows proofs stamped with proof version V2.",
                ParamPrivacyInput::Public,
            ),
        ]);
        vec![
            members,
            prepend_sub_config_name(self.min_sierra_version.dump(), "min_sierra_version"),
            prepend_sub_config_name(self.max_sierra_version.dump(), "max_sierra_version"),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

=======
impl SerializeConfig for StatelessTransactionValidatorConfig {
    fn dump(&self) -> BTreeMap<ParamPath, SerializedParam> {
        let members = BTreeMap::from_iter([
            ser_param(
                "validate_resource_bounds",
                &self.validate_resource_bounds,
                "If true, ensures that at least one resource bound (L1, L2, or L1 data) is \
                 greater than zero.",
                ParamPrivacyInput::Public,
            ),
            ser_param(
                "max_signature_length",
                &self.max_signature_length,
                "Limitation of signature length.",
                ParamPrivacyInput::Public,
            ),
            ser_param(
                "max_calldata_length",
                &self.max_calldata_length,
                "Limitation of calldata length.",
                ParamPrivacyInput::Public,
            ),
            ser_param(
                "max_contract_bytecode_size",
                &self.max_contract_bytecode_size,
                "Limitation of contract class bytecode size.",
                ParamPrivacyInput::Public,
            ),
            ser_param(
                "max_contract_class_object_size",
                &self.max_contract_class_object_size,
                "Limitation of contract class object size.",
                ParamPrivacyInput::Public,
            ),
            ser_param(
                "min_gas_price",
                &self.min_gas_price,
                "Minimum gas price for transactions.",
                ParamPrivacyInput::Public,
            ),
            ser_param(
                "max_l2_gas_amount",
                &self.max_l2_gas_amount,
                "Maximum allowed L2 gas amount for transactions.",
                ParamPrivacyInput::Public,
            ),
            ser_param(
                "allow_client_side_proving",
                &self.allow_client_side_proving,
                "If true, allows transactions with non-empty proof_facts or proof fields.",
                ParamPrivacyInput::Public,
            ),
            ser_param(
                "max_proof_size",
                &self.max_proof_size,
                "Limitation of proof size.",
                ParamPrivacyInput::Public,
            ),
            ser_param(
                "min_proof_size",
                &self.min_proof_size,
                "Minimum size in bytes of a non-empty proof.",
                ParamPrivacyInput::Public,
            ),
        ]);
        vec![
            members,
            prepend_sub_config_name(self.min_sierra_version.dump(), "min_sierra_version"),
            prepend_sub_config_name(self.max_sierra_version.dump(), "max_sierra_version"),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

>>>>>>> origin/main-v0.14.4
#[derive(Clone, Debug, Serialize, Deserialize, Validate, PartialEq)]
pub struct StatefulTransactionValidatorConfig {
    // If true, ensures the max L2 gas price exceeds (a configurable percentage of) the base gas
    // price of the previous block.
    pub validate_resource_bounds: bool,
    pub max_allowed_nonce_gap: u32,
    pub reject_future_declare_txs: bool,
    pub max_nonce_for_validation_skip: Nonce,
    pub versioned_constants_overrides: Option<VersionedConstantsOverrides>,
    // Minimum gas price as percentage of threshold to accept transactions.
    pub min_gas_price_percentage: u8, // E.g., 80 to require 80% of threshold.
}

impl Default for StatefulTransactionValidatorConfig {
    fn default() -> Self {
        StatefulTransactionValidatorConfig {
            validate_resource_bounds: true,
            max_allowed_nonce_gap: 200,
            reject_future_declare_txs: true,
            max_nonce_for_validation_skip: Nonce(Felt::ONE),
            min_gas_price_percentage: 100,
            versioned_constants_overrides: None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ProofArchiveWriterConfig {
    pub bucket_name: String,
}

impl Default for ProofArchiveWriterConfig {
    fn default() -> Self {
        Self { bucket_name: DEFAULT_BUCKET_NAME.to_string() }
    }
}

#[cfg(any(feature = "testing", test))]
impl ProofArchiveWriterConfig {
    pub fn create_for_testing() -> Self {
        // Use empty bucket name for tests to trigger mock proof writer.
        Self { bucket_name: String::new() }
    }
}
