# FreeMDM for language models

Context for an AI assistant that works on this repository or helps someone run it.
People should start with [README.md](README.md).

## What it is

Self-hosted APK distribution for Android devices. An administrator uploads APKs to a server and
sends a version to chosen devices; an agent app on each device downloads and installs it.
It is not a full MDM: there are no policies, no remote wipe, no kiosk mode and no location.
Agents for Windows, Linux and macOS are planned; **only the Android agent exists today**.

## Layout

| Path | Content |
|---|---|
| `server/src/main.rs` | Command line, start and stop |
| `server/src/service.rs` | Windows service: install, uninstall, run |
| `server/src/web.rs` | Routes, static files, `/enroll`, `/agent.apk`, list of languages |
| `server/src/admin.rs` | API of the panel, under `/api/admin` |
| `server/src/device.rs` | API of the agent, under `/api/device` |
| `server/src/apk.rs` | Reads package, version and signer from an APK |
| `server/src/db.rs` | SQLite schema as a list of migrations |
| `server/src/state.rs` | Configuration, settings, passwords, tokens, wakers |
| `server/src/tests.rs` | Tests against the real router and a temporary database |
| `server/web/` | Panel and enrollment page: plain JS and CSS, embedded in the binary |
| `server/web/lang/*.json` | Texts of the panel and the enrollment page |
| `agent/app/src/main/java/com/freemdm/agent/` | Android agent: plain Java, no AndroidX |
| `agent/app/src/main/res/values*/strings.xml` | Texts of the agent |

In the agent, `AgentService` runs the poll loop and the jobs, `Installer` hands APKs to Android,
`InstallReceiver` receives the result, `Api` talks HTTP, `Store` keeps settings, `Language` applies
the chosen language, and `MainActivity` and `ScanActivity` are the screens.

## How a send works

1. `POST /api/admin/deploy` creates one job per device and wakes that device's long poll.
2. The agent holds `GET /api/device/jobs?wait=50` open, receives the job and downloads
   `/api/device/files/{versionId}` with `Range` support, then checks the SHA-256.
3. It installs the APK and reports to `/api/device/jobs/{id}/status`.

Job states: `pending` → `downloading` → `awaiting_user` and/or `installing` → `installed` or
`failed`. The panel can set an open job to `cancelled`.

## Rules to keep

- **The server is the only place that remembers jobs.** The agent asks again with `resume=1` after
  a restart and compares `versionCode` with what is installed. This is how a job survives the agent
  updating itself.
- **A new version is never sent on its own.** Someone has to press "Send to devices".
- An APK must have the same signer as the earlier versions of its package.
- The QR code contains `http(s)://server/enroll?t=TOKEN`. A camera opens it as a page; the agent
  reads the server and the token from the same address. Changing it breaks printed codes.
- Never edit a released entry in `MIGRATIONS`; append a new one.
- `/api/admin` needs the session cookie and the header `X-FreeMDM: 1` (CSRF protection).
  `/api/device` needs `Authorization: Bearer <device token>`, except `/enroll`.
- API errors are `{"error": code, "message": text}`. The panel translates `e_<code>` when that text
  exists and shows `message` otherwise.
- In the panel, build elements with `h()`, never with `innerHTML`: device and app names are
  untrusted. The content security policy forbids inline scripts.
- `enroll.js` must stay ES5 and the agent must run on API 19: both are used on Android 4.4.
  Guard newer Android APIs with `Build.VERSION.SDK_INT`.
- ZXing stays at 3.3.3, the last release for Android versions before 7.
- Keep signing keys and `keystore.properties` out of the repository. A new key cannot update
  installed agents.

## How the agent installs

| Case | Method |
|---|---|
| Device owner, Android 6+ | `PackageInstaller` session, silent |
| Android 12+ | Session; updates of apps that FreeMDM installed are normally silent |
| Android 7 to 11 | Android's installer screen through `ApkProvider` |
| Android 5 and 6 | Session, the user confirms |
| Android 4.4 | Installer screen with a `file://` address |

Android 7 to 11 avoid sessions because of `Session relinquished` failures seen on a real device.

## Languages

Turkish, English, German, French, Italian, Bulgarian, Azerbaijani, Armenian, Georgian, Arabic and
Urdu: `tr en de fr it bg az hy ka ar ur`. Arabic and Urdu are written from right to left.

To add a text to the panel, add the key to **every** file in `server/web/lang/`, in the same
position. To add a language:

1. Copy `server/web/lang/en.json` and translate it. Keep the `{placeholders}`. A text with a number
   may be an object with the plural forms of `Intl.PluralRules`; `other` is required.
2. Add the code to `languages!` in `server/src/web.rs` and to `LANGUAGES` in `server/web/app.js`.
3. For a right-to-left language, extend `RTL` in `app.js` and the check in `enroll.js`.
4. Copy `agent/app/src/main/res/values/strings.xml` to `values-<code>/`, without `app_name`, and
   add the language to `Language.java`.

The test `every_language_is_complete` checks the server part, Android lint checks the agent.
In CSS use `start` and `end` instead of `left` and `right`.

## Commands

```sh
cd server && cargo test
cd server && cargo run -- --port 8080 --data ./data
cd agent && ./gradlew assembleRelease lintRelease   # JDK 17+, Android SDK
docker compose up -d --build
```

Options and environment variables are listed by `freemdm --help`. The first password is
`FREEMDM_ADMIN_PASSWORD`, or a random one in `<data>/initial-password.txt`.

For a release, raise `version` in `server/Cargo.toml` and both default versions in
`agent/app/build.gradle`. `versionCode` must grow, or devices will not take the update.

## Not verified

Making the agent device owner by QR code during the setup of a factory-reset device has not been
tested on a real device. Do not describe it as working.
