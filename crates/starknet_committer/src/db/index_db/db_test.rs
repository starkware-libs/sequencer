use std::collections::HashMap;

use starknet_api::core::GLOBAL_STATE_VERSION_V1;
use starknet_patricia_storage::map_storage::MapStorage;
use starknet_patricia_storage::storage_trait::DbValue;

use crate::db::forest_trait::{
    global_state_version_metadata,
    ForestMetadata,
    ForestMetadataType,
    ForestWriterWithMetadata,
    StorageInitializer,
};
use crate::db::index_db::IndexDb;

#[tokio::test]
async fn test_global_state_version_metadata() {
    let mut db = IndexDb::<MapStorage>::new(MapStorage::default());
    assert_eq!(db.read_metadata(ForestMetadataType::GlobalStateVersion).await.unwrap(), None);

    db.try_write_metadata(HashMap::from([global_state_version_metadata(GLOBAL_STATE_VERSION_V1)]))
        .await
        .unwrap();
    assert_eq!(
        db.read_metadata(ForestMetadataType::GlobalStateVersion).await.unwrap(),
        Some(DbValue(b"STARKNET_STATE_V1".to_vec()))
    );
}
