use std::collections::BTreeSet;

use serde_json::json;
use starknet_api::state::StorageKey;
use validator::Validate;

use crate::config::{
    FirstBlockWithPartialBlockHash,
    PreconfirmedCendeConfig,
    StorageAccessFilterConfig,
};

fn deserialize(
    blocked_storage_keys: &[&str],
) -> Result<StorageAccessFilterConfig, serde_json::Error> {
    serde_json::from_value(json!({
        "blocked_storage_keys": blocked_storage_keys,
    }))
}

#[test]
fn test_blocked_storage_keys_serialization() {
    let config = deserialize(&["0x10", "0x1"]).unwrap();
    assert_eq!(
        config.blocked_storage_keys,
        BTreeSet::from([StorageKey::from(0x1_u8), StorageKey::from(0x10_u8)])
    );
    assert_eq!(serde_json::from_value::<StorageAccessFilterConfig>(json!(config)).unwrap(), config);

    assert!(deserialize(&[]).unwrap().blocked_storage_keys.is_empty());
    assert!(deserialize(&["0x1", "not_a_key"]).is_err());
}

#[test]
fn zero_pre_confirmed_write_timeout_is_invalid() {
    assert!(PreconfirmedCendeConfig::default().validate().is_ok());
    let config = PreconfirmedCendeConfig { write_timeout_millis: 0, ..Default::default() };
    assert!(config.validate().is_err());
}

#[test]
fn first_block_with_partial_block_hash_requires_the_block_hash_key() {
    let mut config = json!({ "block_number": 5, "parent_block_hash": "0x1" });
    serde_json::from_value::<FirstBlockWithPartialBlockHash>(config.clone()).unwrap_err();
    config["block_hash"] = json!(null);
    let config: FirstBlockWithPartialBlockHash = serde_json::from_value(config).unwrap();
    assert_eq!(config.block_hash, None);
}
