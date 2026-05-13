use std::{fs, path::PathBuf};

use startools_lib::system::storage_usage::{
    calculate_storage_usage, calculate_storage_usage_async,
};
use uuid::Uuid;

fn unique_temp_path(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!("startools-task4-{label}-{}", Uuid::new_v4()))
}

#[test]
fn calculate_storage_usage_sums_sqlite_file_and_vector_directory_bytes() {
    let sqlite_path = unique_temp_path("sqlite");
    let vector_path = unique_temp_path("vector");
    let nested_path = vector_path.join("nested");

    fs::create_dir_all(&nested_path).unwrap();
    fs::write(&sqlite_path, vec![1_u8; 3]).unwrap();
    fs::write(vector_path.join("root.bin"), vec![2_u8; 5]).unwrap();
    fs::write(nested_path.join("segment.bin"), vec![3_u8; 7]).unwrap();

    let usage = calculate_storage_usage(&sqlite_path, &vector_path).unwrap();

    assert_eq!(usage.sqlite_bytes, 3);
    assert_eq!(usage.vector_bytes, 12);
    assert_eq!(usage.total_bytes, 15);
    assert!(usage.calculated_at > 0);

    fs::remove_file(sqlite_path).unwrap();
    fs::remove_dir_all(vector_path).unwrap();
}

#[tokio::test]
async fn calculate_storage_usage_async_sums_sqlite_file_and_vector_directory_bytes() {
    let sqlite_path = unique_temp_path("async-sqlite");
    let vector_path = unique_temp_path("async-vector");
    let nested_path = vector_path.join("nested");

    fs::create_dir_all(&nested_path).unwrap();
    fs::write(&sqlite_path, vec![1_u8; 11]).unwrap();
    fs::write(vector_path.join("root.bin"), vec![2_u8; 13]).unwrap();
    fs::write(nested_path.join("segment.bin"), vec![3_u8; 17]).unwrap();

    let usage = calculate_storage_usage_async(&sqlite_path, &vector_path)
        .await
        .unwrap();

    assert_eq!(usage.sqlite_bytes, 11);
    assert_eq!(usage.vector_bytes, 30);
    assert_eq!(usage.total_bytes, 41);
    assert!(usage.calculated_at > 0);

    fs::remove_file(sqlite_path).unwrap();
    fs::remove_dir_all(vector_path).unwrap();
}

#[test]
fn calculate_storage_usage_treats_missing_paths_as_zero_bytes() {
    let sqlite_path = unique_temp_path("missing-sqlite");
    let vector_path = unique_temp_path("missing-vector");

    let usage = calculate_storage_usage(&sqlite_path, &vector_path).unwrap();

    assert_eq!(usage.sqlite_bytes, 0);
    assert_eq!(usage.vector_bytes, 0);
    assert_eq!(usage.total_bytes, 0);
    assert!(usage.calculated_at > 0);
}

#[test]
fn calculate_storage_usage_preserves_sqlite_bytes_when_vector_path_fails() {
    let sqlite_path = unique_temp_path("sqlite-invalid-vector");
    fs::write(&sqlite_path, vec![1_u8; 3]).unwrap();

    let usage = calculate_storage_usage(&sqlite_path, "invalid\0vector-path").unwrap();

    assert_eq!(usage.sqlite_bytes, 3);
    assert_eq!(usage.vector_bytes, 0);
    assert_eq!(usage.total_bytes, 3);
    assert!(usage.calculated_at > 0);

    fs::remove_file(sqlite_path).unwrap();
}
