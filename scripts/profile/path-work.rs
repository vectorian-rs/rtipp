//! Standalone Darwin diagnostic. CPU and allocator counters use separate executables.
use std::collections::HashMap;
use std::hint::black_box;
use std::ops::Range;

type Id = (u32, u64);
type Input = [(Id, String)];

#[cfg(count)]
mod heap {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;
    struct Meter;
    #[global_allocator]
    static ALLOC: Meter = Meter;
    thread_local! { pub static TOTAL: Cell<[usize; 6]> = const { Cell::new([0; 6]) }; }
    fn record(i: usize, old: usize, new: usize) {
        let mut v = TOTAL.get();
        v[i] += 1;
        v[3] += new;
        v[4] = v[4].wrapping_add(new).wrapping_sub(old);
        v[5] = v[5].max(v[4]);
        TOTAL.set(v);
    }
    // SAFETY: forward the original layout, pointer and sizes to System unchanged.
    unsafe impl GlobalAlloc for Meter {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 {
            record(0, 0, l.size());
            unsafe { System.alloc(l) }
        }
        unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
            record(2, l.size(), 0);
            unsafe { System.dealloc(p, l) }
        }
        unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
            record(1, l.size(), n);
            unsafe { System.realloc(p, l, n) }
        }
    }
}

trait Store: Sized {
    fn build(rows: &Input) -> Self;
    fn get<'a>(&'a self, id: &Id, scratch: &'a mut String) -> Option<&'a str>;
}

type Baseline = HashMap<Id, String>;
impl Store for Baseline {
    fn build(rows: &Input) -> Self {
        let mut map = Self::new();
        for (id, path) in rows {
            map.insert(*id, path.clone());
        }
        map
    }
    fn get(&self, id: &Id, _: &mut String) -> Option<&str> {
        self.get(id).map(String::as_str)
    }
}

#[derive(Default)]
struct Arena {
    bytes: String,
    // Each edge references its parent and a UTF-8 slice. Node zero is the root.
    nodes: Vec<(u32, Range<u32>)>,
    ids: HashMap<Id, u32>,
}
impl Arena {
    fn append(&mut self, parent: u32, text: &str) -> u32 {
        let start = self.bytes.len() as u32;
        self.bytes.push_str(text);
        self.nodes
            .push((parent, start..u32::try_from(self.bytes.len()).unwrap()));
        u32::try_from(self.nodes.len()).unwrap()
    }
    fn expand(&self, node: u32, out: &mut String) {
        if node == 0 {
            return;
        }
        let (parent, range) = &self.nodes[node as usize - 1];
        self.expand(*parent, out);
        out.push_str(&self.bytes[range.start as usize..range.end as usize]);
    }
}
struct Packed<const INTERN: bool, const TRIE: bool, const SIZED: bool = false>(Arena);
impl<const INTERN: bool, const TRIE: bool, const SIZED: bool> Store
    for Packed<INTERN, TRIE, SIZED>
{
    fn build(rows: &Input) -> Self {
        let mut store = Arena::default();
        if SIZED {
            // Only already-verified paths. Keep map growth identical to the packed arm.
            store.nodes.reserve_exact(rows.len());
            store
                .bytes
                .reserve_exact(rows.iter().map(|(_, p)| p.len()).sum());
        }
        let mut edges = HashMap::new();
        for (id, path) in rows {
            let mut add = |parent, text| {
                if INTERN {
                    *edges
                        .entry((parent, text))
                        .or_insert_with(|| store.append(parent, text))
                } else {
                    store.append(parent, text)
                }
            };
            let node = if TRIE {
                path.split_inclusive('/').fold(0, add)
            } else {
                add(0, path.as_str())
            };
            store.ids.insert(*id, node);
        }
        Self(store)
    }
    fn get<'a>(&'a self, id: &Id, scratch: &'a mut String) -> Option<&'a str> {
        let node = *self.0.ids.get(id)?;
        if TRIE {
            scratch.clear();
            self.0.expand(node, scratch);
            Some(scratch)
        } else {
            let range = &self.0.nodes[node as usize - 1].1;
            Some(&self.0.bytes[range.start as usize..range.end as usize])
        }
    }
}

fn cycle<S: Store>(rows: &Input, check: bool) -> usize {
    let store = S::build(black_box(rows));
    #[cfg(count)]
    let retained = heap::TOTAL.get()[4];
    #[cfg(not(count))]
    let retained = 0;
    let mut scratch = String::new();
    for (id, path) in rows {
        let value = black_box(store.get(id, &mut scratch));
        if check {
            assert_eq!(value, Some(path.as_str()));
        }
    }
    if check {
        assert!(store.get(&(0, 0), &mut scratch).is_none());
    }
    retained
}

#[cfg(not(count))]
fn clock() -> u64 {
    unsafe extern "C" {
        fn clock_gettime_nsec_np(id: u32) -> u64;
    }
    // SAFETY: Darwin CLOCK_THREAD_CPUTIME_ID takes no pointer arguments.
    unsafe { clock_gettime_nsec_np(16) }
}

fn measure<S: Store>() {
    for (name, n, unique) in [
        ("empty", 0, 1),
        ("one", 1, 1),
        ("sparse", 7, 7),
        ("shared", 700, 35),
        ("distinct", 700, 700),
        ("large", 2000, 250),
    ] {
        let rows: Vec<_> = (0..n)
            .map(|i| {
                let k = i % unique;
                (
                    (i / 2, u64::from(i) + 1),
                    format!(
                        "/Applications/Invented-{}.app/Contents/Frameworks/Café/Helper-{k:04}",
                        k % 12
                    ),
                )
            })
            .collect();
        cycle::<S>(&rows, true);
        #[cfg(count)]
        {
            heap::TOTAL.set([0; 6]);
            let retained = cycle::<S>(&rows, false);
            let [alloc, realloc, free, bytes, live, peak] = heap::TOTAL.get();
            assert_eq!((alloc, live), (free, 0));
            println!("{name},{n},{alloc},{realloc},{free},{bytes},{retained},{peak}");
        }
        #[cfg(not(count))]
        {
            let laps = 24000 / n.max(1);
            let start = clock();
            for _ in 0..laps {
                black_box(cycle::<S>(&rows, false));
            }
            let ns = clock() - start;
            assert!(ns > 0);
            println!("{name},{n},{}", ns as f64 / f64::from(laps));
        }
    }
}
fn main() {
    match std::env::args().nth(1).unwrap().as_str() {
        "map" => measure::<Baseline>(),
        "sized" => measure::<Packed<false, false, true>>(),
        "packed" => measure::<Packed<false, false>>(),
        "interned" => measure::<Packed<true, false>>(),
        "trie" => measure::<Packed<true, true>>(),
        _ => panic!("unknown storage"),
    }
}
