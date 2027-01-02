# MobileMic

Use an Android phone as your PC's microphone, on Linux or Windows, over
Bluetooth, Wi-Fi or a USB cable.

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
Start the PC app and open MobileMic on the phone.

- **Bluetooth:** pick your paired PC and tap **Connect**.
- **Wi-Fi:** choose "Wi-Fi or USB", tap **Find my PC** (or type the address shown
  in the PC window), tap **Connect** and press **Accept** on the PC. The first
  time, check that the PC and the phone show the same six digits.
- **USB cable:** with USB debugging on, run `adb reverse tcp:47601 tcp:47601`,
  use the address `127.0.0.1` and connect as with Wi-Fi.

If you use a firewall and want Wi-Fi, open port 47601 (TCP and UDP).

## Options
**Phone:** recording mode (normal, echo cancelling for calls, unprocessed),
noise suppression, automatic volume, mic volume, noise gate, push to talk,
connect when the app opens, keep the screen on, and **floating controls**: a
bubble over other apps that shows the mic is live, with mute, push to talk and
disconnect.

**PC:** level meter, mute and disconnect, volume up to 300 %, use as the default
microphone (Linux), keep the window on top.

## Safety
The audio is encrypted. A new phone on the network needs **Accept** on the PC;
compare the six digits on both before you accept. After that the two know each
other and connect without asking. **Forget** in the PC window removes a phone.
Bluetooth only lets paired phones in.

## Updating from 1.0
Update both the phone and the PC app: the link is encrypted now, and old and new
do not talk to each other.

## Updating from 0.1
Update both the phone and the PC app: 1.0 uses a new protocol.

## Build
The connection code is shared with MobileScreen and lives in
[PMB](https://github.com/GunSweat/PMB-PcMobileBridge), a submodule here:

```sh
git clone --recursive https://github.com/GunSweat/MobileMic.git
```

- Desktop: `cd app && cargo build --release` (Linux needs `libdbus-1-dev`)
- APK: `cd apk && ./gradlew assembleDebug`
