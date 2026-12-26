# FreeMDM

Self-hosted app distribution for Android devices. Upload your APKs to a small server, connect
devices by scanning a QR code, and press **Send to devices**. No Google Play, no Google account,
no cloud.

*[Türkçe](#türkçe)*

![The devices page of the panel](docs/images/devices.png)

- **Server:** one Rust program with the web panel and SQLite built in. Runs as a Windows service,
  in Docker, or in a terminal.
- **Agent:** an Android app of about 90 KB for Android 4.4 to 14. It connects by QR code (camera
  or the barcode reader of a handheld terminal) and updates itself through the same server.
- **Panel:** APK versions, devices, and the progress of every send.
- **11 languages** in the panel and in the app: Turkish, English, German, French, Italian,
  Bulgarian, Azerbaijani, Armenian, Georgian, Arabic and Urdu.

**Coming soon:** agents for Windows, Linux and macOS. Today FreeMDM manages Android devices only.

## Screenshots

| Connect devices with a QR code | Send a version to devices |
|---|---|
| ![QR code dialog](docs/images/qr.png) | ![Choosing devices for a version](docs/images/send.png) |
| **Follow every send** | **Right-to-left languages** |
| ![List of sends with their status](docs/images/sends.png) | ![The devices page in Arabic](docs/images/devices-arabic.png) |

The agent in English, Turkish and Arabic:

![The agent app in three languages](docs/images/agent.png)

## Quick start

Get `freemdm.exe` and `freemdm-agent.apk` from the
[releases](https://github.com/AbdusselamKosecik/FreeMDM/releases), or [build them](#building).

### Windows service

Put `freemdm.exe` in its final place, then run as administrator:

```powershell
.\freemdm.exe service install --port 8080
```

This creates and starts the service, stores data in `C:\ProgramData\FreeMDM`, and opens the port
in Windows Firewall. The service runs under the restricted `LocalService` account.
The first password is in `C:\ProgramData\FreeMDM\initial-password.txt`.
`freemdm.exe service uninstall` removes the service and keeps the data.

### Docker

```sh
FREEMDM_PUBLIC_URL=http://192.168.1.50:8080 FREEMDM_ADMIN_PASSWORD=choose-one docker compose up -d
```

`FREEMDM_PUBLIC_URL` is the address the devices use; a container cannot detect it reliably.

### Then

1. Open `http://<server>:8080` and sign in.
2. Under **Apps**, upload `freemdm-agent.apk`, then your own APKs.
3. Under **Devices**, press **Add device** and create a QR code.
4. Scan it with the device's camera to download the agent, then scan it again in the agent.
5. Press **Send to devices** next to a version.

## Silent installs

| Device | What happens |
|---|---|
| Android 6+, agent is device owner | Installs and updates silently |
| Android 12+, not device owner | The first install asks; updates of apps that FreeMDM installed are normally silent |
| Everything else | The APK is downloaded and the user confirms the install |

There are two ways to make the agent device owner:

- **adb**, on a device without accounts, after installing the agent:
  `adb shell dpm set-device-owner com.freemdm.agent/.AdminReceiver`
- **QR code during setup**, on a factory-reset device with Android 7+: open "Factory-reset device"
  under the QR code in the panel. This depends on the device's setup wizard and is
  **not tested yet**; reports are welcome.

## Good to know

- An update must be signed with the same key as the installed app. The server refuses an APK whose
  key differs from the versions it already has.
- Android does not install an older version over a newer one.
- Split APKs and bundles (XAPK, APKS, AAB) are not supported.
- **Security:** plain HTTP is meant for a trusted local network. For anything else, put a reverse
  proxy with HTTPS in front and set the server address in **Settings**. Whoever has the panel
  password can install software on your devices.
- **Backup:** the data directory holds everything (`freemdm.db` and `apks/`).
- Forgotten password: `freemdm set-password --data <data directory>`, as administrator.

## Languages

The panel starts in the language of the browser and the agent in the language of Android. Both have
a menu to choose another one, which helps on terminals whose Android lacks your language.
The translations have not been reviewed by native speakers yet; corrections are welcome. The texts
are in `server/web/lang/` and `agent/app/src/main/res/values-*/`.

## Building

```sh
cd server && cargo build --release    # needs Rust and a C compiler
cd agent && ./gradlew assembleRelease # needs JDK 17+ and the Android SDK
```

Without a key, the agent is signed with your debug key. For a real rollout create your own
keystore, describe it in `agent/keystore.properties` (`storeFile`, `storePassword`, `keyAlias`,
`keyPassword`), and **keep a backup**: without that key you cannot update installed agents.
Raise the version with `-PagentVersionCode=2 -PagentVersionName=0.2.0`.

## Türkçe

Android cihazlara kendi sunucunuzdan uygulama dağıtın: APK'yı yükleyin, cihazı QR kodla bağlayın,
**Cihaza gönder** deyin. Google Play ve Google hesabı gerekmez.

Panel ve uygulama 11 dilde: Türkçe, İngilizce, Almanca, Fransızca, İtalyanca, Bulgarca, Azerbaycanca,
Ermenice, Gürcüce, Arapça ve Urduca. Dil otomatik seçilir, menüden değiştirilebilir.

**Yakında:** Windows, Linux ve macOS agent'ları. Şu an yalnızca Android cihazlar destekleniyor.

**Windows servisi** (yönetici olarak):

```powershell
.\freemdm.exe service install --port 8080
```

İlk şifre `C:\ProgramData\FreeMDM\initial-password.txt` dosyasındadır. Servis, `freemdm.exe`
dosyasını bulunduğu yerden çalıştırır; kurduktan sonra taşımayın.

**Docker:**

```sh
FREEMDM_PUBLIC_URL=http://192.168.1.50:8080 FREEMDM_ADMIN_PASSWORD=bir-sifre docker compose up -d
```

**Kullanım:** `http://<sunucu>:8080` adresini açın, **Uygulamalar** bölümünden önce
`freemdm-agent.apk` dosyasını, sonra kendi APK'larınızı yükleyin. **Cihaz ekle** ile QR kod
oluşturun. Cihazın kamerasıyla okutup uygulamayı indirin, sonra aynı kodu uygulamanın içinden okutun.

**Sessiz kurulum** Android 6 ve üstünde, hesap eklenmemiş cihazda bir kez şu komutla açılır:

```sh
adb shell dpm set-device-owner com.freemdm.agent/.AdminReceiver
```

Bu yetki yoksa APK iner ve kurulumu kullanıcı onaylar.

## For AI assistants

[llm.md](llm.md) describes the architecture, the rules to keep and how to add a language.

## License

[MIT](LICENSE)
