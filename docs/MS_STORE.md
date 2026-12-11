# Publishing Escova 15 on the Microsoft Store

The Windows release is an MSIX package of the native client (`escova15.exe`, a full-trust
Win32 app). Everything the game needs at run time is embedded in the exe (cards, fonts,
sounds); the package only adds the manifest, the tile/icon PNGs and `resources.pri`.

## Files

| Path | What |
| --- | --- |
| `packaging/windows/AppxManifest.xml` | Manifest template with identity placeholders. |
| `packaging/windows/build-msix.ps1` | Build, stage, `makepri`, `makeappx pack`, optional `signtool`. |
| `packaging/windows/Assets/` | Tile, icon, Store logo and splash PNGs (generated). |
| `packaging/windows/escova15.ico` | Exe icon, 16-256 px (generated). |
| `crates/game/build.rs` | On Windows targets, embeds the `.ico` and the version info into the exe. |

The PNGs and the `.ico` are rendered from the vector art (`escova_art::app_icon()` and
`escova_art::logo()`) by an example that adds no artwork of its own. After changing the art
(or the tile color, below), regenerate and commit them:

```bash
cargo run -p escova-art --example store_assets --release
```

## Prerequisites (Windows 10 1809+ or Windows 11, x64)

* Rust with the MSVC toolchain: `rustup target add x86_64-pc-windows-msvc`.
* Visual Studio 2022 or its Build Tools with *Desktop development with C++* and a
  *Windows 10/11 SDK*: they provide the linker, `rc.exe`, `makepri.exe`, `makeappx.exe`,
  `signtool.exe` and the Windows App Certification Kit. The script finds the SDK tools
  through `PATH` or the newest `Windows Kits\10\bin\<version>\x64`; pass `-SdkBinDir` if
  they live elsewhere.
* A Partner Center developer account (Microsoft Store, individual or company).

## 1. Reserve the name

Partner Center > *Apps and games* > *New product* > *MSIX or PWA app*, reserve
**Escova 15**. (It is a game: pick the *Games* category later, in *Properties*.)

## 2. Fill in the package identity

Open the product > *Product management* > *Product identity* and copy:

| Partner Center | Manifest placeholder | Script parameter |
| --- | --- | --- |
| Package/Identity/Name | `__IDENTITY_NAME__` | `-IdentityName` |
| Package/Identity/Publisher (`CN=...`) | `__PUBLISHER__` | `-Publisher` |
| Package/Properties/PublisherDisplayName | `__PUBLISHER_DISPLAY_NAME__` | `-PublisherDisplayName` |

The script writes them into the staged manifest; the template in the repo keeps the
placeholders, so nothing account-specific is committed. `-PublisherDisplayName` also
becomes the exe's *CompanyName* / *LegalCopyright* (via `ESCOVA_COMPANY_NAME`).

`__VERSION__` defaults to the workspace version (`Cargo.toml`, `[workspace.package]`) plus
`.0`, e.g. `0.1.0.0`. The Store reserves the fourth number (keep it `0`) and every new
submission needs a higher version: bump the workspace version before each release.

Releasing a version is raising `version` in `Cargo.toml` and getting it onto `main`: the
Release workflow (`.github/workflows/release.yml`) then creates the tag `v<version>` and its
GitHub release (notes from `docs/releases/<version>.md` if present, otherwise written from the
commits), and builds the MSIX on the tag, which is attached to the release.

Without identity parameters the script uses a development identity (`Escova15.Dev`,
`CN=Escova15 Dev`): fine for local tests, rejected by Partner Center.

## 3. Build the package

### On GitHub (no local tools needed)

The [MSIX workflow](../.github/workflows/msix.yml) builds the package on a Windows runner.
Save the three identity values once as repository variables (*Settings* > *Secrets and
variables* > *Actions* > *Variables*; they are not secret):

| Variable | Value |
| --- | --- |
| `MSIX_IDENTITY_NAME` | Package/Identity/Name |
| `MSIX_PUBLISHER` | Package/Identity/Publisher (`CN=...`) |
| `MSIX_PUBLISHER_DISPLAY_NAME` | Package/Properties/PublisherDisplayName |

Then *Actions* > *MSIX* > *Run workflow*. It also runs on every push to `main` that changes
the game, and on `v*` tags. The run's *Artifacts* section has `Escova15-msix`, a zip with the
`.msix` to upload. Without the variables the package gets the development identity, and the
run's summary says so.

### On a Windows PC

```powershell
.\packaging\windows\build-msix.ps1 `
    -IdentityName "12345YourName.Escova15" `
    -Publisher "CN=01234567-89AB-CDEF-0123-456789ABCDEF" `
    -PublisherDisplayName "Your Name"
```

Output: `packaging\windows\out\Escova15_<version>_x64.msix` and the `staging` folder it was
packed from (`out\` is git-ignored). Other options: `-Version 1.2.0.0`, `-SkipBuild`,
`-OutDir`, `-SdkBinDir`. The package for the Store is uploaded **unsigned**; the Store signs
it.

## 4. Test locally

Quick check of the loose files (Settings > *For developers* > *Developer Mode* on):

```powershell
Add-AppxPackage -Register .\packaging\windows\out\staging\AppxManifest.xml
```

Real install of a signed package (the certificate subject must equal the manifest's
`Publisher`; the script uses `-Publisher` for both):

```powershell
# dev identity; creates (or reuses) out\escova15-dev.pfx (password "escova15") and .cer
.\packaging\windows\build-msix.ps1 -CreateDevCert
# once, in an elevated PowerShell:
Import-Certificate -FilePath .\packaging\windows\out\escova15-dev.cer -CertStoreLocation Cert:\LocalMachine\TrustedPeople
Add-AppxPackage -Path .\packaging\windows\out\Escova15_0.2.4.0_x64.msix
```

Check: Start menu entry and tiles, taskbar / Alt+Tab icon, the game starts and online play
connects (the `internetClient` capability covers the WebSocket). Inside the package, writes
to `%APPDATA%\Escova15` are redirected to
`%LOCALAPPDATA%\Packages\<PackageFamilyName>\LocalCache\Roaming\Escova15` and are removed on
uninstall. Uninstall with `Get-AppxPackage *Escova15* | Remove-AppxPackage`.

## 5. Windows App Certification Kit (WACK)

Run it on every release candidate; the Store runs the same tests. It installs the package,
so test a signed build with the **real** identity values plus
`-CreateDevCert -CertPath .\packaging\windows\out\store-test.pfx` (a test certificate for the Partner
Center publisher; trust its `.cer` as above), then, from an elevated prompt:

```powershell
$appcert = "${env:ProgramFiles(x86)}\Windows Kits\10\App Certification Kit\appcert.exe"
& $appcert reset
& $appcert test -appxpackagepath .\packaging\windows\out\Escova15_0.2.4.0_x64.msix -reportoutputpath .\packaging\windows\out\wack.xml
```

(or the *Windows App Cert Kit* app > *Validate Store App*). Fix every failure before
submitting, then upload the unsigned build.

## 6. Submission

* **Packages**: upload the `.msix`; device family *Windows 10/11 Desktop*.
* **Restricted capability**: Partner Center asks why `runFullTrust` is needed. Answer: "Escova 15
  is a native Win32 desktop game packaged as MSIX; the full-trust entry point is required to
  run its executable."
* **Pricing and availability**: free, markets of your choice.
* **Properties**: category *Games*, subcategory *Card & board*; system requirements: x64,
  a GPU with OpenGL support (the game renders with OpenGL), internet only for online play.
  Privacy policy URL: see below.
* **Age ratings (IARC questionnaire)**: answer truthfully. For the current game: no violence,
  sexual content, bad language or drugs; no real gambling and no real-money purchases;
  online multiplayer where other players see your nickname, country, cosmetics,
  predefined quick-chat phrases and emoji reactions (every player can be muted). Typed
  chat existed from 0.1.3 to 0.2.2 and was removed in 0.2.3: from then on answer **no** to
  users exchanging free-text messages; no location sharing (the country is chosen by the
  player); no ads. Expect a "Users Interact" notice.
* **Privacy policy**: required, because the game connects to the internet and the server
  stores a player nickname, an optional country, cosmetics and match statistics, plus a
  random account token kept on the device and, for players who create a login, a user name
  and a hash of their password. No ads, no analytics, no real-money purchases,
  no e-mail or real name. The game server already publishes the policy (English,
  Portuguese, Spanish; not yet in Italian or French) at `https://<server>/privacy`
  (production: `https://escova15.onrender.com/privacy`); set `CONTACT_EMAIL` on the server first (see
  [SERVER.md](SERVER.md)). In the data-collection question, declare that the product
  transmits this information.
* **Store listing**: one per language the manifest declares (`en-US`, `pt-BR`, `es-ES`,
  `it-IT`, `fr-FR`): description, short description, features, keywords.
  * Screenshots: 1-10, PNG, 16:9 landscape, **1920×1080 recommended** (minimum
    1366×768; 3840×2160 at most).
  * Store logos (recommended for games, used in Store tiles and search): 1:1 box art
    1080×1080 or 2160×2160, 2:3 poster art 720×1080 or 1440×2160. Optional 16:9 *Super hero
    art* 1920×1080 or 3840×2160 for featuring. No text other than the logo, nothing
    important near the edges.
* **Notes for certification**: online play needs no account or credentials (a user name
  and a password are optional, to carry the progress to another device); offline modes
  work without internet.

## Generated assets

`cargo run -p escova-art --example store_assets --release` writes the files below. Icons are
the app icon as drawn (transparent around its shape); tiles are the icon (small and medium)
or the logo (wide and large) centered on a flat fill of the `BackgroundColor` of
`<uap:VisualElements>` in `AppxManifest.xml`, which the example reads (`transparent` gives
transparent tiles); the splash image is the logo on a transparent canvas, which Windows
centers on the same color. Every font in `assets/fonts` is available to SVG text, and the
example stops if the art names a font that is not there.

| Asset (manifest name) | Base size | Variants |
| --- | --- | --- |
| `Square44x44Logo` (app list, taskbar) | 44×44 | scale-100/125/150/200/400; targetsize-16/24/32/48/256, each also `_altform-unplated` |
| `Square71x71Logo` (small tile) | 71×71 | scale-100/125/150/200/400 |
| `Square150x150Logo` (medium tile, shows the name) | 150×150 | scale-100/125/150/200/400 |
| `Wide310x150Logo` (wide tile, logo) | 310×150 | scale-100/125/150/200/400 |
| `Square310x310Logo` (large tile, logo) | 310×310 | scale-100/125/150/200/400 |
| `StoreLogo` (package logo) | 50×50 | scale-100/125/150/200/400 |
| `SplashScreen` | 620×300 | scale-100/125/150/200/400 |
| `escova15.ico` | 16, 24, 32, 48, 64, 128, 256 | BMP entries up to 64 px, PNG above |

Sizes at 125 % round half up (e.g. 71 → 89, 150 → 188), as Visual Studio names them.
