//! Shared test helpers: the fixtures still live in packages/core/fixtures.
#![allow(dead_code)]

pub fn fixture(name: &str) -> String {
    let path = format!("{}/../../packages/core/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("fixture {path}: {e}"))
}

pub fn sorted<T: Ord + Clone>(xs: &[T]) -> Vec<T> {
    let mut v = xs.to_vec();
    v.sort();
    v
}
