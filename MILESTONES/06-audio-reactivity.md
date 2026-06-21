# Milestone 6: Audio Reactivity — The PNGTuber Feature

**Status:** ⬜ Pending

## Goal

Capture microphone input, compute RMS amplitude, and trigger animation state transitions (idle ↔ speaking) based on voice detection with hysteresis. This is the defining PNGTuber feature — the avatar reacts to the user's voice in real time.

## Why last

This depends on the animation state machine being integrated (Milestone 4). It is the capstone feature that makes Kyoshi a PNGTuber rather than just a generic avatar editor.

## Files to modify

- `crates/kyoshi/Cargo.toml` — add `cpal` dependency for audio capture
- `crates/kyoshi/src/audio.rs` — new module: `AudioCapture` struct with cpal stream on background thread
- `crates/kyoshi-core/src/audio.rs` — new module: `AudioAnalysis` with RMS and hysteresis gate
- `crates/kyoshi-core/src/lib.rs` — add `pub mod audio;`
- `crates/kyoshi-core/tests/audio_analysis.rs` — new test: silence → not speaking; loud → speaking; quiet after loud → hysteresis release
- `crates/kyoshi/src/ui/avatar_document.rs` — add `push_audio_samples` and audio tick; trigger state transitions
- `crates/kyoshi/src/ui/bottom_panel.rs` — add audio level meter visualization
- `crates/kyoshi/src/ui/mod.rs` — add pre-read audio data (is_speaking, rms_level)
- `crates/kyoshi/src/main.rs` — initialize AudioCapture at startup, hook samples into document

## Key implementation decisions

- **Thread safety**: cpal stream callback runs on a separate OS thread and cannot hold mutexes or call gpui directly. Use `ringbuf` or `crossbeam::channel` to pass PCM samples to the main thread. Main thread drains accumulated samples each frame.
- **Speaking detection**: Classic noise gate with hysteresis. `threshold_high = 0.02` (RMS), `threshold_low = 0.01`, `hold_frames = 5`. RMS > threshold_high → immediately speaking=true, trigger "speaking" state. RMS < threshold_low for `hold_frames` consecutive frames → speaking=false, trigger "idle" state.
- **State transitions**: When speaking starts → `play_transition("speaking", 0.1, Easing::Smoothstep)`. When speaking ends → `play_transition("idle", 0.3, Easing::Smoothstep)`. Fast attack, slower release.
- **Audio level meter**: Horizontal bar in bottom panel showing current RMS level, with threshold line. Green below threshold_low, yellow between thresholds, red above threshold_high.
- **Graceful degradation**: If no microphone available (or permission denied), log a warning and avatar stays in idle. No crash, no panic. Audio system is optional.
- **cpal setup**: Open default input device, mono channel, common sample rate (e.g., 44100 Hz). Stream config matches device capabilities.

## Verification

- [ ] Launch app, speak into microphone → avatar mouth opens in sync with voice
- [ ] Stop speaking → after brief hold (~5 frames), mouth closes with smooth transition
- [ ] Audio level meter in bottom panel shows real-time RMS amplitude
- [ ] Hysteresis prevents flicker between speaking/idle during quiet pauses in speech
- [ ] Hair physics continues to sway during speaking state
- [ ] Unplug/disconnect microphone → no crash, avatar stays in idle, warning logged
- [ ] `cargo test` passes including new audio analysis tests
