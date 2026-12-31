# MobileMic Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:executing-plans.

**Goal:** Android phone as a PC microphone over Bluetooth.
**Architecture:** Phone streams PCM over RFCOMM to a Rust app, which feeds a PipeWire pipe-source.
**Tech Stack:** Rust (bluer, tokio, eframe), Kotlin (platform APIs only).
**Spec:** ../specs/2026-12-31-mobilemic-design.md

## Global Constraints
- Audio: mono, 48 kHz, uncompressed 16-bit PCM, little-endian.
- Service UUID: `7f3a9c2e-5b1d-4e8a-9f60-2c4d8b1a6e35`
- Wire: client sends `b"MMIC\x01"` once, then raw PCM. Muted = silence (zeros) is sent, so a lost link is noticed.
- Virtual mic name: `MobileMic`. Linux only; OS code only in `bt/` and `mic/`.
- Android: compileSdk 36, minSdk 29, package `dev.mobilemic`.
- Not a git repository: no commit steps.

## Review Focus
- Read splits a sample in half: samples stay aligned (Task 1).
- Nobody records from the mic: writing never blocks, no growing delay (Task 2).
- Wrong or short header: connection dropped, app keeps waiting (Task 1).
- Phone walks out of range: both sides show disconnected, reconnect works (Task 4).
- App crashed earlier: stale module/FIFO is cleaned up on start (Task 2).

### Task 1: Protocol and level (app/src/protocol.rs, level.rs)
**Produces:** `check_header(&[u8]) -> bool`;
`Aligner::push(&mut self, &[u8]) -> Vec<u8>` (even length only);
`level(&[u8]) -> f32` (peak, 0.0..=1.0).
- [ ] Tests: `header_accepts_only_v1`, `aligner_carries_odd_byte` (push [1,2,3] -> [1,2]; push [4] -> [3,4]), `level_silence_is_0_full_scale_is_1`
- [ ] `cargo test` fails, implement, `cargo test` passes

### Task 2: Virtual mic (app/src/mic/linux.rs)
**Produces:** `VirtualMic::create() -> io::Result<VirtualMic>`; `write(&mut self, &[u8])` (never blocks, drops on full); Drop unloads the module.
- [ ] `pactl load-module module-pipe-source source_name=MobileMic` with a FIFO in `$XDG_RUNTIME_DIR`, s16le/48000/1; unload stale `MobileMic` modules first; small FIFO buffer to bound delay
- [ ] Ignored test `creates_source_and_write_never_blocks`: source listed by `pactl list short sources`; 1000 writes finish under 1 s; gone after drop
- [ ] `cargo test -- --include-ignored` passes

### Task 3: Bluetooth server and window (app/src/bt/linux.rs, ui.rs, main.rs)
**Consumes:** Tasks 1, 2.
**Produces:** `enum Status { Waiting, Connected(String), Error(String) }`; `bt::serve(shared state, VirtualMic)` registers the UUID via bluer and serves one phone at a time.
- [ ] eframe window: status text, level meter
- [ ] Ctrl-C / window close drops the mic
- [ ] `cargo build` without warnings; run it; `sdptool`/D-Bus shows no registration error, MobileMic listed

### Task 4: Android app (apk/)
Files: Gradle project, `MainActivity.kt`, `MicService.kt`, `Protocol.kt`, manifest.
- [ ] Permissions: RECORD_AUDIO, BLUETOOTH_CONNECT (31+), POST_NOTIFICATIONS, foreground service type microphone, wake lock
- [ ] Activity: paired-device list, Connect/Disconnect, Mute, state text
- [ ] Service: AudioRecord + `createRfcommSocketToServiceRecord`; write failure -> stop, show "Disconnected"
- [ ] `./gradlew assembleDebug lintDebug` passes (cached Gradle 9.x)

### Task 5: End to end
- [ ] README with run/install steps
- [ ] With the user's phone: pair, connect, hear audio in a recorder. Needs the phone; report as untested if not available.
