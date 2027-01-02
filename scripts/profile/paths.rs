//! Temporary diagnostic crate only. Never print identities, paths or path fragments.
#![allow(dead_code)]
mod sample;

use sample::{Identity, Paths};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::atomic::{AtomicUsize, Ordering};

// Written immediately before identity verification in the diagnostic sampler copy.
static LOOKUPS: AtomicUsize = AtomicUsize::new(0);

#[derive(Default)]
struct Packed {
    bytes: String,
    ranges: Vec<Range<usize>>,
    ids: HashMap<Identity, u32>,
}

impl Packed {
    fn new(paths: &Paths) -> Self {
        let mut store = Self::default();
        let mut intern = HashMap::new();
        for (&identity, path) in paths {
            let id = intern.entry(path.as_str()).or_insert_with(|| {
                let index = u32::try_from(store.ranges.len()).expect("too many distinct paths");
                let start = store.bytes.len();
                store.bytes.push_str(path);
                store.ranges.push(start..store.bytes.len());
                index
            });
            store.ids.insert(identity, *id);
        }
        store
    }

    fn get(&self, identity: &Identity) -> Option<&str> {
        self.bytes
            .get(self.ranges[*self.ids.get(identity)? as usize].clone())
    }

    fn radix_bytes(&self) -> usize {
        let mut keys: Vec<_> = self.ranges.iter().map(|r| &self.bytes[r.clone()]).collect();
        keys.sort_unstable();
        // Sorted neighbors have the longest prefix shared with any earlier key.
        // Count bytes only: a common prefix need not end on a UTF-8 boundary.
        let shared: usize = keys
            .windows(2)
            .map(|pair| {
                pair[0]
                    .bytes()
                    .zip(pair[1].bytes())
                    .take_while(|(a, b)| a == b)
                    .count()
            })
            .sum();
        self.bytes.len() - shared
    }
}

fn analyze(paths: Paths, requested: usize, successful: usize) {
    let packed = Packed::new(&paths);
    assert!(paths.iter().all(|(k, v)| packed.get(k) == Some(v.as_str())));
    let directories: HashSet<_> = paths
        .values()
        .filter_map(|p| p.rsplit_once('/').map(|(d, _)| d))
        .collect();
    let mut lengths: Vec<_> = paths.values().map(String::len).collect();
    lengths.sort_unstable();
    let percentile = |p: usize| {
        let rank = (p * lengths.len()).div_ceil(100);
        rank.checked_sub(1)
            .map_or_else(|| "null".to_owned(), |i| lengths[i].to_string())
    };
    println!(
        concat!(
            "{{\"requested\":{},\"successful\":{},\"verified\":{},",
            "\"uniquePaths\":{},\"uniqueDirectories\":{},",
            "\"totalBytes\":{},\"uniqueBytes\":{},\"radixBytes\":{},",
            "\"p50Bytes\":{},\"p95Bytes\":{},\"maxBytes\":{}}}"
        ),
        requested,
        successful,
        paths.len(),
        packed.ranges.len(),
        directories.len(),
        lengths.iter().sum::<usize>(),
        packed.bytes.len(),
        packed.radix_bytes(),
        percentile(50),
        percentile(95),
        percentile(100)
    );
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--live") {
        let (capture, paths) = sample::Sampler::new()
            .capture(true, &[])
            .expect("capture failed");
        analyze(
            paths,
            sample::identities(&capture).len(),
            LOOKUPS.load(Ordering::Relaxed),
        );
        return;
    }
    analyze(Paths::new(), 4, 0);
    // Duplicate executable, exact prefix, UTF-8 split and same PID with different starts.
    let paths = Paths::from([
        ((1, 1), "/a/x".into()),
        ((1, 2), "/a/xy".into()),
        ((2, 1), "/a/x".into()),
        ((3, 1), "/b/é".into()),
        ((4, 1), "/b/ê".into()),
    ]);
    analyze(paths, 7, 6);
}
