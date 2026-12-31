# MobileMic design (approved 2026-12-31)

## Intent
Use an Android phone as the PC's microphone over Bluetooth
(assumed use: calls, Discord, games without buying a mic).

## Goals
- `apk/`: Kotlin Android app. Pick a paired PC, Connect, Mute. Keeps sending with the screen off.
- `app/`: Rust desktop app for Linux (PipeWire). Connection status, level meter,
  virtual microphone "MobileMic" selectable in Discord, OBS and others.
- Pairing happens once in the normal Bluetooth settings.
- Audio: mono, 48 kHz, uncompressed 16-bit PCM.

## Windows (added 2026-12-31)
Same app and phone protocol. Windows cannot create a microphone without a driver, so audio is
played into VB-CABLE ("CABLE Input") and apps record from "CABLE Output".

## Not in the first version
Wi-Fi/USB, noise removal, PC-to-phone audio, compression
(add only if audio stutters).

## Constraint for later
Keep Bluetooth and virtual-mic code behind their own modules so a Windows
backend can be added without touching protocol, UI or level meter.

## Approaches
- Custom app on both sides over Bluetooth RFCOMM (chosen).
- Phone posing as a Bluetooth headset mic: Android does not offer this.

## Constraints
No Gradle installed: the APK build downloads it. Android SDK platform 36, JDK 25.

## Left to the builder
Wire protocol, UI toolkit, libraries, app layout.
