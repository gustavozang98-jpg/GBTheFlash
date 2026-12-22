//! Bounded cache for the pure console texture-layout calculation.
//!
//! Entries are keyed by every field consumed by `Texture::new`. Construction
//! happens outside the shard lock. A collision only causes eviction.
//! Inspired by VODKA's GPL-3.0-or-later adaptation of PengVIn's layout cache.

use std::collections::VecDeque;
use std::sync::{Arc, LazyLock, RwLock};

use gbtheflash_formats::texture::{Texture, TextureDesc};

const SHARDS: usize = 1024;
const PER_SHARD: usize = 8;
type Key = [u32; 8];
type Entry = (Key, Option<Arc<Texture>>);

fn key(d: &TextureDesc) -> Key {
    [
        d.dimension as u32,
        d.width,
        d.height,
        d.depth_or_array,
        d.mips,
        d.format,
        d.samples,
        d.swizzle.0,
    ]
}

// Mix all fields before selecting a shard. Full keys are always compared.
fn shard(key: &Key) -> usize {
    let mut h = 0x9e37_79b9u32;
    for &word in key {
        h = (h ^ word).wrapping_mul(0x85eb_ca6b).rotate_left(13);
    }
    ((h ^ (h >> 16)) as usize) & (SHARDS - 1)
}

struct Cache([RwLock<VecDeque<Entry>>; SHARDS]);

impl Cache {
    fn new() -> Self {
        Self(std::array::from_fn(|_| RwLock::new(VecDeque::new())))
    }

    fn get(&self, desc: &TextureDesc) -> Option<Arc<Texture>> {
        let key = key(desc);
        let bin = &self.0[shard(&key)];
        if let Ok(entries) = bin.read() {
            if let Some((_, value)) = entries.iter().find(|(k, _)| *k == key) {
                return value.clone();
            }
        }
        let value = Texture::new(desc).ok().map(Arc::new);
        if let Ok(mut entries) = bin.write() {
            // Another thread may have calculated the same layout concurrently.
            if let Some((_, existing)) = entries.iter().find(|(k, _)| *k == key) {
                return existing.clone();
            }
            let evicted = if entries.len() == PER_SHARD {
                entries.pop_front()
            } else {
                None
            };
            entries.push_back((key, value.clone()));
            drop(entries);
            drop(evicted);
        }
        value
    }
}

pub(super) fn get(desc: &TextureDesc) -> Option<Arc<Texture>> {
    static CACHE: LazyLock<Cache> = LazyLock::new(Cache::new);
    CACHE.get(desc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gbtheflash_formats::texture::{Dimension, Swizzle};

    fn desc() -> TextureDesc {
        TextureDesc {
            dimension: Dimension::Tex2d,
            width: 1024,
            height: 1024,
            depth_or_array: 1,
            mips: 0,
            format: 71,
            samples: 1,
            swizzle: Swizzle::SW_4KB_S,
        }
    }

    #[test]
    fn cached_layouts_match_uncached_and_invalid_descriptions() {
        let cache = Cache::new();
        for width in [0, 1, 7, 64, 1024, 2048, 16384, u32::MAX] {
            for format in [0, 28, 71, 77, 98, 999] {
                let d = TextureDesc {
                    width,
                    format,
                    ..desc()
                };
                let expected = Texture::new(&d).ok();
                assert_eq!(cache.get(&d).as_deref(), expected.as_ref());
                assert_eq!(cache.get(&d).as_deref(), expected.as_ref());
            }
        }
    }

    #[test]
    fn key_distinguishes_every_input() {
        let d = desc();
        let alternatives = [
            TextureDesc {
                dimension: Dimension::Tex3d,
                ..d
            },
            TextureDesc { width: 512, ..d },
            TextureDesc { height: 512, ..d },
            TextureDesc {
                depth_or_array: 2,
                ..d
            },
            TextureDesc { mips: 1, ..d },
            TextureDesc { format: 77, ..d },
            TextureDesc { samples: 2, ..d },
            TextureDesc {
                swizzle: Swizzle::LINEAR,
                ..d
            },
        ];
        for other in alternatives {
            assert_ne!(key(&d), key(&other));
        }
    }

    #[test]
    fn bounded_shards_preserve_results_under_concurrency() {
        let cache = Cache::new();
        std::thread::scope(|scope| {
            for lane in 0..8 {
                let cache = &cache;
                scope.spawn(move || {
                    for n in 1..=256 {
                        let d = TextureDesc {
                            width: 16 * (n + lane),
                            ..desc()
                        };
                        assert_eq!(cache.get(&d).as_deref(), Texture::new(&d).ok().as_ref());
                    }
                });
            }
        });
        for bin in &cache.0 {
            assert!(bin.read().unwrap().len() <= PER_SHARD);
        }
    }

    #[test]
    #[ignore = "CPU microbenchmark; run in release"]
    fn benchmark_layout_cache() {
        use std::{hint::black_box, time::Instant};
        let descriptions: Vec<_> = (1..=64)
            .map(|n| TextureDesc {
                width: 64 * n,
                ..desc()
            })
            .collect();
        let cache = Cache::new();
        for d in &descriptions {
            black_box(cache.get(d));
        }
        let start = Instant::now();
        for i in 0..100_000 {
            black_box(Texture::new(black_box(&descriptions[i % 64])).unwrap());
        }
        let baseline = start.elapsed();
        let start = Instant::now();
        for i in 0..100_000 {
            black_box(cache.get(black_box(&descriptions[i % 64])).unwrap());
        }
        eprintln!(
            "layout 100000: original {baseline:?}, cache {:?}",
            start.elapsed()
        );
    }
}
