//! Sound and music playback via rodio.
//!
//! Handles game audio: sound effects (weapon fire, unit responses, explosions)
//! and background music (theme.mix tracks). Audio files use Westwood's custom
//! IMA ADPCM format (.aud) and are stored in .mix archives.
//!
//! ## Dependency rules
//! - audio/ depends on: assets/ (decodes .aud files), sim/ (triggers on game events)
//! - audio/ does NOT depend on: render/, ui/, net/

pub mod arbiter;
pub mod custom_music;
pub mod events;
pub mod movie_stream;
pub mod music;
#[cfg(target_env = "ohos")]
pub mod ohos_output;
#[cfg(all(
    not(target_env = "ohos"),
    not(all(feature = "wasm", target_arch = "wasm32", target_os = "unknown"))
))]
pub mod output_health;
pub mod sfx;
/// Whether the player hears the match: the window and the dashboard decide.
pub mod speaker_gate;
/// Native output that both players share and the dashboard taps.
///
/// OpenHarmony has no cpal backend (rodio is built without `playback` there
/// and OHAudio plays the mix), so the port keeps its own `ohos_output` sinks.
#[cfg(all(
    not(target_env = "ohos"),
    not(all(feature = "wasm", target_arch = "wasm32", target_os = "unknown"))
))]
pub mod tap_output;
pub mod theme;
pub mod voice_queue;
pub mod vox;
#[cfg(all(feature = "wasm", target_arch = "wasm32", target_os = "unknown"))]
pub mod web_output;
