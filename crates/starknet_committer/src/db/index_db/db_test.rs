use std::collections::HashMap;

use starknet_patricia_storage::map_storage::MapStorage;
use starknet_patricia_storage::storage_trait::DbValue;

use crate::db::forest_trait::{
    tree_hash_function_metadata,
    ForestMetadata,
    ForestMetadataType,
    ForestWriterWithMetadata,
    StorageInitializer,
};
use crate::db::index_db::IndexDb;
use crate::hash_function::hash::Blake2sTreeHashFunction;

#[tokio::test]
async fn test_tree_hash_function_metadata() {
    let mut db = IndexDb::<MapStorage, Blake2sTreeHashFunction>::new(MapStorage::default());
    assert_eq!(db.read_metadata(ForestMetadataType::TreeHashFunction).await.unwrap(), None);

    db.try_write_metadata(HashMap::from(
        [tree_hash_function_metadata::<Blake2sTreeHashFunction>()],
    ))
    .await
    .unwrap();
    assert_eq!(
        db.read_metadata(ForestMetadataType::TreeHashFunction).await.unwrap(),
        Some(DbValue(b"blake2s".to_vec()))
    );
}
