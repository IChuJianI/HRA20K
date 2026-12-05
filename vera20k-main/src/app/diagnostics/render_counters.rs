//! Per-step counts of the render's reusable layers, read by the performance
//! panel's diagnostic row: how often the ground redrew in full, shifted and
//! restored, how often it was copied out, how often the shroud plane
//! recomposed, and the camera zoom and composition size of the last frame.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

pub(crate) static TERRAIN_DRAWS: AtomicU64 = AtomicU64::new(0);
pub(crate) static TERRAIN_SHIFTS: AtomicU64 = AtomicU64::new(0);
pub(crate) static TERRAIN_RESTORES: AtomicU64 = AtomicU64::new(0);
pub(crate) static GROUND_KEEPS: AtomicU64 = AtomicU64::new(0);
pub(crate) static SHROUD_REBUILDS: AtomicU64 = AtomicU64::new(0);
pub(crate) static LAST_ZOOM_BITS: AtomicU32 = AtomicU32::new(0);
pub(crate) static LAST_TACTICAL: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
pub(crate) static LAST_CELL_BODIES: AtomicU32 = AtomicU32::new(0);
pub(crate) static LAST_GROUND_QUADS: AtomicU32 = AtomicU32::new(0);

/// A reading of the counters, and the gauges of the last frame.
#[derive(Clone, Copy, Default)]
pub(crate) struct Snapshot {
    pub(crate) draws: u64,
    pub(crate) shifts: u64,
    pub(crate) restores: u64,
    pub(crate) keeps: u64,
    pub(crate) fog: u64,
    /// The camera's zoom (wheel zoom times the Options scale).
    pub(crate) zoom: f32,
    /// The tactical rect's width and height: the picture's resolution.
    pub(crate) tactical: [u32; 2],
    pub(crate) cell_bodies: u32,
    pub(crate) ground_quads: u32,
}

impl Snapshot {
    /// The counts that happened after `self` was taken; the gauges of `now`.
    pub(crate) fn since(self, now: Self) -> Self {
        Self {
            draws: now.draws.wrapping_sub(self.draws),
            shifts: now.shifts.wrapping_sub(self.shifts),
            restores: now.restores.wrapping_sub(self.restores),
            keeps: now.keeps.wrapping_sub(self.keeps),
            fog: now.fog.wrapping_sub(self.fog),
            ..now
        }
    }

    /// No counts yet, with `now`'s gauges.
    pub(crate) fn gauges(now: Self) -> Self {
        Self {
            draws: 0,
            shifts: 0,
            restores: 0,
            keeps: 0,
            fog: 0,
            ..now
        }
    }
}

pub(crate) fn bump(counter: &AtomicU64) {
    counter.fetch_add(1, Ordering::Relaxed);
}

pub(crate) fn store_u32(counter: &AtomicU32, value: u32) {
    counter.store(value, Ordering::Relaxed);
}

pub(crate) fn store_f32(counter: &AtomicU32, value: f32) {
    counter.store(value.to_bits(), Ordering::Relaxed);
}

pub(crate) fn snapshot() -> Snapshot {
    Snapshot {
        draws: TERRAIN_DRAWS.load(Ordering::Relaxed),
        shifts: TERRAIN_SHIFTS.load(Ordering::Relaxed),
        restores: TERRAIN_RESTORES.load(Ordering::Relaxed),
        keeps: GROUND_KEEPS.load(Ordering::Relaxed),
        fog: SHROUD_REBUILDS.load(Ordering::Relaxed),
        zoom: f32::from_bits(LAST_ZOOM_BITS.load(Ordering::Relaxed)),
        tactical: [
            LAST_TACTICAL[0].load(Ordering::Relaxed),
            LAST_TACTICAL[1].load(Ordering::Relaxed),
        ],
        cell_bodies: LAST_CELL_BODIES.load(Ordering::Relaxed),
        ground_quads: LAST_GROUND_QUADS.load(Ordering::Relaxed),
    }
}
