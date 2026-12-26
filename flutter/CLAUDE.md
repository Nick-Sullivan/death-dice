# death_dice (Flutter app)

The Android app for Death Dice: website2, logged in. After the Cognito screens it shows the hosted
website2 of the chosen server in a WebView, so the game itself lives in `website2/`, not here. The app
hands the page an ID token, stats, the wake lock and logging out over the `DeathDiceApp`
JavaScript channel (`game/app_bridge.dart` here, `website2/js/app.js` there). A change to that
bridge needs both sides, and old app builds stay installed, so keep it backward compatible.

## Layout
Organised by feature, like the other apps:
- `main.dart`: opens shared_preferences and runs `ServerHost`.
- `app/server_host.dart`: `ServerHost` loads the chosen server's `AppConfig`, builds that server's clients and `LocalStore`, and runs the app inside `ServicesScope`. `switchServer` (from the scope) rebuilds it all for another server.
- `app/`: `ServicesScope` (the app-wide services; screens read them with `ServicesScope.of(context)`, never a global), `MyApp`, and `theme.dart` (website2's colours and fonts, and the `AccountForm` card the account screens use).
- `app/loading_cover.dart`: the one loading screen, over the whole app from launch until the login screen or the game page is ready (`ServicesScope.loading`). It matches Android's launch screen (`splash_icon.xml`) in size, place and colour, so change both together. The pictures come from `tool/icon.mjs`.
- `config/`: `Server` (production and stage: label and site URL) and `AppConfig`, read from the server's `js/app-config.json` (cached for when it's down).
- `storage/`: `LocalStore` (shared_preferences, per server: `LocalStore.forServer`) and its keys.
- `account/`: `CognitoClient`, `Account`, and the log-in, sign-up and forgot-password screens.
- `analytics/`: `AnalyticsClient` (injected `http.Client`), which returns `/statistics` as-is for website2's stats panel.
- `game/`: `GamePage` (the WebView) and `AppBridge` (the page's requests, testable without a WebView).

Tests mirror this under `test/`, using fakes: `MockClient` for analytics, and a fake `AppHost` for the bridge.

## UI design
Design a control before writing it. Words, placement and appearance are the
feature, not polish.
- **Name it with the app's existing words.** Grep the UI strings before
  introducing a term.
- **Name the setting after what's being chosen,** never after one of its
  values.
- **Pick the control by meaning.** A switch turns one thing on or off. A
  choice between named alternatives is a `SegmentedButton`. Several of one
  kind are chips.
- **Place it deliberately.** A distinct setting gets its own section, next to
  related ones and in an order that reads naturally.
- **Look at it before calling it done.** Screenshot it on the phone
  (`/test-on-phone`), check the wording, alignment and visual weight against
  neighbouring elements, and show the user the screenshot.

### Copy
Show, don't tell. No subtitles, helper lines or descriptions that restate what
the UI already makes evident. Default to a bare title/control; add text only
when the user can't otherwise know something they need. When asked to trim
copy, delete it — don't reword it into another explanation.

## Editing
- Run `dart format` on every Dart file you touch (`mise run flutter:fmt`).
- Use the Edit tool for Dart changes. Shell/JS patch scripts mangle Dart's `$`
  and `${}` interpolation and quote characters.
- Never `git stash` (or `checkout`) a file to try an alternate version — it
  swaps out *all* uncommitted work in that file. Copy the file aside and back.
- Tests: `mise run flutter:test`. Try a change on the real device with `/test-on-phone`.

## Releases
- Every push to `main` that touches `flutter/` deploys to the Play internal track
  (the `app` and `play` jobs of `.github/workflows/deploy-production.yml`), and CI runs `flutter test` first — keep
  tests green on `main`. Versions are automatic; never bump `pubspec.yaml`.
- Never change the Android `applicationId` (`com.death_dice`). Debug builds add `.dev`
  ("Death Dice (dev)") and only play on stage (`Server.forBuild`).
- Play production is a promotion in the Play Console, never CI.
- Nothing environment-specific is bundled: one build reads each server's settings from its site at
  runtime, so the release workflow needs no AWS.
