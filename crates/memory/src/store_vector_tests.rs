//! More tests for `store_tests.rs`.

use super::*;

/// A deterministic pseudo-random unit vector.
fn unit_vector(seed: u64, dim: usize) -> Vec<f32> {
    let mut x = seed.wrapping_mul(0x9E3779B97F4A7C15) | 1;
    let v: Vec<f32> = (0..dim)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x % 2001) as f32 / 1000.0 - 1.0
        })
        .collect();
    let n = v.iter().map(|a| a * a).sum::<f32>().sqrt();
    v.into_iter().map(|a| a / n).collect()
}

/// The sqlite-vec index returns exactly what the scan does — same facts,
/// same order, same scores — and follows edits: a closed fact drops out,
/// a replaced vector moves, another model's vectors never mix in.
#[tokio::test]
async fn vector_index_matches_the_scan() {
    let dir = std::env::temp_dir().join(format!("vivianne_memstore_vec_{}", uuid::Uuid::new_v4()));
    let root = dir.to_string_lossy().to_string();
    let model = "test-model";
    let dim = 16;
    for i in 0..60u64 {
        let id = format!("v{i}");
        insert_entry(&root, &test_entry(&id, "fact", i))
            .await
            .unwrap();
        update_embedding(&root, &id, &unit_vector(i, dim), model)
            .await
            .unwrap();
    }
    // Another model's vectors (of another size) don't touch this index.
    insert_entry(&root, &test_entry("other", "fact", 99))
        .await
        .unwrap();
    update_embedding(&root, "other", &unit_vector(7, 8), "other-model")
        .await
        .unwrap();
    // Edits after the index exists: one closed, one re-embedded, one
    // replaced wholesale (INSERT OR REPLACE keeps the vector).
    invalidate_entry(&root, "v3", 1).await.unwrap();
    update_embedding(&root, "v5", &unit_vector(1000, dim), model)
        .await
        .unwrap();
    insert_entry(&root, &test_entry("v9", "fact", 9))
        .await
        .unwrap();

    let r = root.clone();
    let (indexed, scanned) = tokio::task::spawn_blocking(move || {
        with_conn(&r, |conn| {
            let mut out = Vec::new();
            for q in [
                unit_vector(3, dim),
                unit_vector(1000, dim),
                unit_vector(42, dim),
            ] {
                let knn_hits =
                    knn(conn, model, &q, 10, &valid_clause("m", None), 0).expect("index answers");
                let mut scan: Vec<(String, f32)> = Vec::new();
                let mut stmt = conn
                    .prepare(&format!(
                        "SELECT id, embedding FROM memories WHERE embedding_model = ?1 AND {LIVE}"
                    ))
                    .unwrap();
                for row in stmt
                    .query_map(params![model], |r| {
                        Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?))
                    })
                    .unwrap()
                {
                    let (id, blob) = row.unwrap();
                    scan.push((id, cosine(&q, &decode_embedding(&blob))));
                }
                scan.sort_by(|a, b| b.1.total_cmp(&a.1));
                scan.truncate(10);
                out.push((
                    knn_hits
                        .into_iter()
                        .map(|(e, s)| (e.id, s))
                        .collect::<Vec<_>>(),
                    scan,
                ));
            }
            Ok(out.into_iter().unzip::<_, _, Vec<_>, Vec<_>>())
        })
    })
    .await
    .unwrap()
    .unwrap();
    for (a, b) in indexed.iter().zip(&scanned) {
        assert_eq!(
            a.iter().map(|x| &x.0).collect::<Vec<_>>(),
            b.iter().map(|x| &x.0).collect::<Vec<_>>()
        );
        for (x, y) in a.iter().zip(b) {
            assert!((x.1 - y.1).abs() < 1e-4, "{x:?} vs {y:?}");
        }
    }
    assert!(
        !indexed[0].iter().any(|(id, _)| id == "v3"),
        "a closed fact is not recalled"
    );
    assert_eq!(
        indexed[1][0].0, "v5",
        "a re-embedded fact is found by its new vector"
    );
    assert!(
        indexed.iter().flatten().any(|(id, _)| id == "v9"),
        "a replaced row keeps its vector"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// Archived facts leave recall but stay answerable "as of" earlier.
#[tokio::test]
async fn an_archived_fact_is_out_of_recall_but_on_record() {
    let dir = std::env::temp_dir().join(format!(
        "vivianne_memstore_archive_{}",
        uuid::Uuid::new_v4()
    ));
    let root = dir.to_string_lossy().to_string();
    let mut e = test_entry("a", "fact", 1_000);
    e.text = "The staging server is called pluto".into();
    insert_entry(&root, &e).await.unwrap();
    archive_entry(&root, "a", 2_000).await.unwrap();
    assert!(search_fts(&root, "pluto", 5).await.unwrap().is_empty());
    assert_eq!(
        search_fts_at(&root, "pluto", 5, Some(1_500))
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(entry_count(&root).await.unwrap(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The user's own store lives apart from any project's.
#[test]
fn the_user_store_is_not_a_project_store() {
    let user = memory_dir(USER_ROOT);
    assert!(user.ends_with("user-memory"), "{user:?}");
    assert!(!memory_dir("/some/project").starts_with(&user));
}
