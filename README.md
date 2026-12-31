# MobileMic

Use an Android phone as your PC's microphone over Bluetooth, on Linux or Windows.

Downloads are on the [releases page](https://github.com/GunSweat/MobileMic/releases).

## Phone
Install `MobileMic.apk` (Android 10 or newer). Pair the phone with your PC in the
normal Bluetooth settings first.

## Linux
Needs BlueZ and PipeWire (or PulseAudio) with `pactl`.

```sh
chmod +x MobileMic-linux-x86_64
./MobileMic-linux-x86_64
```

In Discord, OBS etc. choose the microphone **MobileMic**. It exists while the app is open.

## Windows
Windows cannot create a microphone without a driver:

1. Install the free [VB-CABLE](https://vb-audio.com/Cable/) driver and reboot.
2. Run `MobileMic-windows-x86_64.exe`. It is unsigned, so SmartScreen may ask
   (More info, Run anyway).
3. In Discord, OBS etc. choose the microphone **CABLE Output**.

## Connect
Start the PC app, open MobileMic on the phone, pick your PC and tap **Connect**.

## Build
- Desktop: `cd app && cargo build --release` (Linux needs `libdbus-1-dev`)
- APK: `cd apk && ./gradlew assembleDebug`
