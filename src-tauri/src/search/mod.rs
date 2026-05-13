pub mod ai_finder;
pub mod embedding_index_job;
pub mod embedding_index_readiness;
pub mod fastembed_store;
pub mod lancedb_store;
pub mod local_embedding_runtime;
pub mod local_model_catalog;
pub mod local_model_manager;
pub mod models;
pub mod path_segments;
pub mod repository_indexer;
pub mod vector_store_factory;

pub use lancedb_store::{
    LanceDbVectorStore, VectorSearchHit, VectorStore, VectorStoreConfig, VectorUpsert,
};
pub use models::{VectorDocumentInput, VectorDocumentKind, VectorDocumentRow};
pub use vector_store_factory::{
    build_vector_store_from_embedding_model_with_local_embedding_data_dir,
    build_vector_store_from_settings,
};
