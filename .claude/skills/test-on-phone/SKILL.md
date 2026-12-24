---
name: test-on-phone
description: Build the death-dice Flutter app in WSL and install it on Nick's Pixel over wireless debugging or on the Windows Android emulator, then drive and smoke-test it. Use when asked to try, test or check the app on the phone, device or emulator, to play as a logged-in test account, or to confirm a Flutter change works for real.
---

# Testing the death-dice app on the phone

The real surface is Nick's **Pixel 10a**, connected to the **Windows** adb over wireless
debugging. Builds happen in WSL; installs go through Windows `adb.exe`.

## Build (WSL)

```
cd ~/wslprojects/death-dice
/home/nick/.local/bin/mise exec -- sh -c 'cd flutter && flutter build apk --debug'
# -> flutter/build/app/outputs/flutter-apk/app-debug.apk
```

- mise supplies Flutter 3.32.8 and Java 17 (`.mise/config.toml`). The Android SDK is the
  **Linux** one at `~/Android/Sdk` (`flutter config --android-sdk`). Never point it at the
  Windows SDK (`/mnt/c/.../Android/Sdk`): Linux Gradle can't run its `.exe` build tools and
  reports them as "corrupted".
- A first build takes ~2.5 min; later ones are faster.
- `URISyntaxException ... C:\Users\...` = stale Windows build cache: `flutter clean` then
  `flutter pub get`, and build again.

## Which backend it talks to

Every build can play on production or stage. It starts on production. Accounts in the production
pool's `developers` group get a **Server** choice in the lobby; stage has its own accounts and login
screen, which has **Back to production**. The app reads each server's settings from
`<site>js/app-config.json`, so stage must be applied (`mise run tf:apply stage`) to switch to it.
`--local` builds load the local server's game, but login and stats still use the chosen server.

Rigged nicknames (`DUAL`, `POOL`, `MR_ELEVEN`, ...) only rig dice against **stage**
(`RIGGED_DICE_ENABLED`); on production they're ordinary names.

## Install (Windows adb, wireless)

```
ADB=/mnt/c/Users/nickd/AppData/Local/Android/Sdk/platform-tools/adb.exe
"$ADB" devices -l | tr -d '\r'      # the Pixel shows twice (IP:port and an mDNS name); use the IP:port serial
"$ADB" -s <ip:port> install -r "$(wslpath -w flutter/build/app/outputs/flutter-apk/app-debug.apk)"
```

- adb.exe is a Windows program: pass APK paths through `wslpath -w`, and strip `\r` from its
  output.
- If no device is listed, ask Nick to re-enable wireless debugging (the port changes each
  time). Don't try to pair yourself.
- **Debug and Play builds are signed with different keys.** Installing one over the other fails
  with `INSTALL_FAILED_UPDATE_INCOMPATIBLE`. The fix is `"$ADB" -s <serial> uninstall
  com.death_dice`, which **wipes the saved login** — ask Nick before uninstalling.
- Package id: `com.death_dice` (never change it; Play treats a new id as a new app).

## Drive & observe

- It's Nick's own phone, in use. Tell him before driving the UI, and don't change his
  settings, accounts or other apps.
- Foreground check before tapping:
  `"$ADB" -s <serial> shell dumpsys activity activities | grep -m1 topResumedActivity`
- Screenshot: `"$ADB" -s <serial> exec-out screencap -p > shot.png` (write it to the
  scratchpad, then Read it to look).
- Tap: `"$ADB" -s <serial> shell input tap X Y`; check the resolution first with
  `"$ADB" -s <serial> shell wm size`.
- Launch: `"$ADB" -s <serial> shell monkey -p com.death_dice -c android.intent.category.LAUNCHER 1`
- Logs: `"$ADB" -s <serial> logcat --pid=$("$ADB" -s <serial> shell pidof com.death_dice | tr -d '\r') -d | tail`
- `adb shell input text` goes through the device shell: `<`, `>`, `|`, `(`, quotes and spaces
  get interpreted; type plain words, or `%s` for a space.

## Emulator (no phone needed)

Use the Windows emulator for unattended runs, and to play as a logged-in test player
(`death-dice-review@example.com`; its passwords are in Nick's notes, or ask him) against
whichever server is chosen in the app (production, or stage for developers).

```
cd /mnt/c/Users/nickd && (nohup /mnt/c/Users/nickd/AppData/Local/Android/Sdk/emulator/emulator.exe \
  -avd Pixel_3a_API_34_extension_level_7_x86_64 -no-snapshot-save -no-boot-anim > <scratch>/emulator.log 2>&1 &)
for i in $(seq 1 40); do s=$("$ADB" -s emulator-5554 shell getprop sys.boot_completed 2>/dev/null | tr -d '\r'); [ "$s" = 1 ] && break; sleep 5; done
"$ADB" -s emulator-5554 install -r "$(wslpath -w flutter/build/app/outputs/flutter-apk/app-debug.apk)"
"$ADB" -s emulator-5554 shell monkey -p com.death_dice -c android.intent.category.LAUNCHER 1
...
"$ADB" -s emulator-5554 emu kill        # when done
```

- **If it exits at once (code 21) with nothing useful in the log,** run it in the foreground
  with `-verbose` and read the `USER_ERROR` line. So far that has been
  `Not enough disk space`: the Windows C: drive was full (`df -h /mnt/c`). Don't free space
  yourself. Tell Nick: WSL's own disk image lives on C: too.
- `multiinstance.lock` in the AVD folder stays there even after a clean `emu kill`. It's normal
  and doesn't stop the next start.
- The emulator is Windows software. Run it from a Windows directory (`/mnt/c/...`), and remember
  that `tasklist.exe` isn't on the WSL PATH.
- **Driving the UI:** `SP=<scratch> . .claude/skills/test-on-phone/scripts/ui.sh`, then `dump`
  to list what's on screen, `tap "New round"`, and `shot name`. For example, play rounds until
  the Roll button is gone:
  `dump >/dev/null; tap "New round"; sleep 2; dump | grep -q "'Roll dice' Button.*clickable" && tap "Roll dice"`.
- **Logging in:** tap the email field, `input text 'address'`, tap the password field,
  `input text 'password'`, then `input keyevent 111` to close the keyboard so `Log in` can be
  seen, then `dump` and `tap "Log in"`.

## Smoke test after a change

Log in → the lobby says who's logged in → Stats → host a game → roll → back button opens the
menu → leave → log out. For server-switching changes, as a `developers` account: Server → Stage
(stage's login screen, or straight in) → Server → Production.

## Release builds

Pushing to `main` (with changes under `flutter/`) ships to the Play internal track via
`.github/workflows/flutter-release.yml`. To test that build instead of a debug one, uninstall
the debug app (ask first) and install from the internal testing link.
