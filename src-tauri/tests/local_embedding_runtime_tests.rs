use startools_lib::search::local_embedding_runtime::{
    local_embedding_cache_dir_from_data_dir, local_embedding_catalog_path_from_data_dir,
    local_embedding_data_dir_from_root,
};
use std::path::PathBuf;

#[test]
fn local_embedding_paths_live_under_startools_data() {
    let root = PathBuf::from("C:/Example/Startools");
    let data_dir = local_embedding_data_dir_from_root(&root);

    assert_eq!(data_dir, root.join("startools-data"));
    assert_eq!(
        local_embedding_catalog_path_from_data_dir(&data_dir),
        root.join("startools-data")
            .join("local-embedding-models.json")
    );
    assert_eq!(
        local_embedding_cache_dir_from_data_dir(&data_dir),
        root.join("startools-data").join("fastembed-cache")
    );
}
