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
pub(crate) static SHIFT_REJ_GROUP: AtomicU64 = AtomicU64::new(0);
pub(crate) static SHIFT_REJ_CAMERA: AtomicU64 = AtomicU64::new(0);
pub(crate) static SHIFT_REJ_TRACKS: AtomicU64 = AtomicU64::new(0);
pub(crate) static SHIFT_REJ_PLANE: AtomicU64 = AtomicU64::new(0);
pub(crate) static SHIFT_REJ_QUADS: AtomicU64 = AtomicU64::new(0);
pub(crate) static EQUAL_DRAWS: AtomicU64 = AtomicU64::new(0);
pub(crate) static EQUAL_SHIFTS: AtomicU64 = AtomicU64::new(0);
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
    /// Why a layer reuse was refused: the inputs' bindings/sizes changed, the
    /// camera's move or zoom is not shiftable, the A plane lost track of the
    /// camera, the plane's cells changed, or the ground's quads changed.
    pub(crate) rej_group: u64,
    pub(crate) rej_camera: u64,
    pub(crate) rej_tracks: u64,
    pub(crate) rej_plane: u64,
    pub(crate) rej_quads: u64,
    /// Frames whose inputs matched the last drawn layer with no kept copy:
    /// redrawn in full, or restored through the shift path.
    pub(crate) equal_draws: u64,
    pub(crate) equal_shifts: u64,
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
            rej_group: now.rej_group.wrapping_sub(self.rej_group),
            rej_camera: now.rej_camera.wrapping_sub(self.rej_camera),
            rej_tracks: now.rej_tracks.wrapping_sub(self.rej_tracks),
            rej_plane: now.rej_plane.wrapping_sub(self.rej_plane),
            rej_quads: now.rej_quads.wrapping_sub(self.rej_quads),
            equal_draws: now.equal_draws.wrapping_sub(self.equal_draws),
            equal_shifts: now.equal_shifts.wrapping_sub(self.equal_shifts),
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
            rej_group: 0,
            rej_camera: 0,
            rej_tracks: 0,
            rej_plane: 0,
            rej_quads: 0,
            equal_draws: 0,
            equal_shifts: 0,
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
        rej_group: SHIFT_REJ_GROUP.load(Ordering::Relaxed),
        rej_camera: SHIFT_REJ_CAMERA.load(Ordering::Relaxed),
        rej_tracks: SHIFT_REJ_TRACKS.load(Ordering::Relaxed),
        rej_plane: SHIFT_REJ_PLANE.load(Ordering::Relaxed),
        rej_quads: SHIFT_REJ_QUADS.load(Ordering::Relaxed),
        equal_draws: EQUAL_DRAWS.load(Ordering::Relaxed),
        equal_shifts: EQUAL_SHIFTS.load(Ordering::Relaxed),
        zoom: f32::from_bits(LAST_ZOOM_BITS.load(Ordering::Relaxed)),
        tactical: [
            LAST_TACTICAL[0].load(Ordering::Relaxed),
            LAST_TACTICAL[1].load(Ordering::Relaxed),
        ],
        cell_bodies: LAST_CELL_BODIES.load(Ordering::Relaxed),
        ground_quads: LAST_GROUND_QUADS.load(Ordering::Relaxed),
    }
}
