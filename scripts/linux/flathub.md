# Preparing a Yukon Flatpak for Flathub

The [Linux packaging scripts](linux-port.md#packaging-and-installing) can build a standalone
`Yukon-<version>-linux-x64.flatpak` with the ID `dev.yukon.Yukon`. A local bundle has no update remote.
This fork distributes source. There is no Yukon listing, verified domain or hosted bundle to install.

Treat this as a submission checklist. Before using it, verify the application ID and publisher, prepare
a release tarball and checksum from the same source revision, and capture the actual packaged app.
Issue numbers and release examples below refer to the inherited packaging work.

## The files

`scripts/linux/linux_formats.py` is the one generator for both the release bundle and Flathub, so the two can't drift.
`flathub` writes five files.

| File | What it is |
| --- | --- |
| `dev.yukon.Yukon.json` | The manifest: `org.freedesktop.Platform` and `org.chromium.Chromium.BaseApp` at `FLATPAK_BRANCH`, zypak pinned by tag and commit, and the `yukon` module, whose source is the release tarball as an `archive` with its sha256 |
| `dev.yukon.Yukon.metainfo.xml` | Name, summary, description, screenshots, light and dark brand colours, URLs, keywords, input and display support, the OARS rating and the last five stable releases, each with its Linux lines from `apps/site/src/content/release-notes/<version>.md` |
| `cobalt.ini` | The Chromium BaseApp launcher's settings: starts `/app/lib/yukon/yukon` through zypak |
| `zypak-bus-wait.patch` | Zypak's D-Bus thread locks the event loop while preparing a wait and releases it before polling. This prevents a race with event source changes during startup and shutdown. |
| `flathub.json` | `{"only-arches": ["x86_64"]}`: the tarball is x86_64 only, so Flathub doesn't try aarch64 |

The release download below is an example from the inherited packaging process. Substitute a real
published version and screenshot commit when that infrastructure exists. For local manifest checks,
set `version` and `sha` from your own tarball and run just the generator.

```bash
version=0.2.49
sha=$(gh release download "v$version" -R SomeMedic/Yukon -p "Yukon-$version-linux-x64.tar.xz.sha256" -O - | cut -d' ' -f1)
python3 scripts/linux/linux_formats.py flathub --version "$version" --sha256 "$sha" --out flathub-submission \
  --screenshots-ref <commit>
```

Capture screenshots under `scripts/linux/flathub/screenshots/` from a clean profile in a packaged build.
The original v0.2.49 captures used a 1000 × 700 window at scale 2 under Xvfb and xcompmgr, preserving
the Settings window's transparent corners. Show an ordinary web page. The [design references](../../spec/design-system/README.md)
are targets for development and should stay out of the listing until the UI exists.

The metainfo points at `raw.githubusercontent.com/SomeMedic/Yukon/<ref>/…`. Use a release tag or full
commit containing the images for `--screenshots-ref`. The default is `v<version>`.

## Submitting

Flathub's steps are in [its submission docs](https://docs.flathub.org/docs/for-app-authors/submission). In short:

1. Fork `flathub/flathub` with all branches, branch from `new-pr` (`git checkout -b add-dev-yukon-yukon origin/new-pr`).
2. Copy all five files to the root of that branch, commit and push.
3. Open a pull request against `new-pr` titled `Add dev.yukon.Yukon`, with the body below. Comment `bot, build` for a test
   build; the reviewers ask for changes in the same thread.

Confirm who will maintain the package and obtain the repository owner's approval in the thread.
Before submitting, replace the checklist below with verified details about the actual release.

### Pull request body

```markdown
Yukon is a Chromium-based browser with a native Rust and GPUI interface (https://github.com/SomeMedic/Yukon).
The manifest, metainfo and cobalt.ini come from scripts/linux/linux_formats.py.

### Prebuilt source
The `yukon` module repackages `Yukon-<version>-linux-x64.tar.xz`, pinned by SHA-256.
Include the matching source revision, artifact URL, build log, licence and redistribution details.
Confirm the intended source type and test flatpak-external-data-checker against the published release.

### Permissions
- `--share=network`, `--share=ipc`, `--socket=wayland`, `--socket=x11`, `--socket=pulseaudio`: a browser. `--socket=x11`
  is requested instead of `--socket=fallback-x11` because Yukon's GPUI shell hosts Chromium windows over X11/XWayland
  even on Wayland sessions.
- `--device=all`: GPU acceleration, webcams and microphones for WebRTC calls, FIDO2 security keys over hidraw for
  WebAuthn, and gamepads for the Gamepad API. `--device=dri` covers only the first. Chrome, Chromium, Brave and
  Vivaldi on Flathub hold the same grant.
- `--socket=pcsc`: smart cards and CCID security keys (national ID cards, client certificates).
- `--socket=cups`: Chromium's print dialog lists and prints to CUPS printers.
- `--filesystem=xdg-download`: downloads are saved to the Downloads folder without a dialog each time, as in every
  browser on Flathub.
- `--filesystem=xdg-run/pipewire-0`: camera and screen capture through PipeWire for WebRTC.
- `--persist=.pki`: Chromium's NSS database (`~/.pki/nssdb`) for imported client and CA certificates.
- `--talk-name=org.freedesktop.Notifications`: web notifications.
- `--talk-name=org.freedesktop.secrets`, `org.kde.kwalletd5`, `org.kde.kwalletd6`: Chromium keeps the key that
  encrypts saved passwords and cookies in the desktop keyring.
- `--talk-name=org.freedesktop.FileManager1`: Show in Folder for downloads.
- `--talk-name=org.freedesktop.ScreenSaver`: keep the screen awake during video playback.
- `--system-talk-name=org.freedesktop.UPower`: battery state for Memory Saver and power-aware throttling.
- `--system-talk-name=org.freedesktop.GeoClue2`: the position of a site the user allows to see their location.
- `--own-name=org.mpris.MediaPlayer2.chromium.*`: Chromium registers its media session as
  `org.mpris.MediaPlayer2.chromium.instance<pid>`. The name is fixed in Chromium, not derived from the app id, so the
  default `org.mpris.MediaPlayer2.dev.yukon.Yukon.*` grant doesn't cover it. org.chromium.Chromium holds the same
  grant.
- Read-only `xdg-config/google-chrome`, `xdg-config/chromium`, `xdg-config/BraveSoftware`,
  `xdg-config/microsoft-edge*`, `xdg-config/vivaldi*`, `xdg-config/opera`, `xdg-config/net.imput.helium`,
  `xdg-config/mozilla/firefox`, `xdg-config/zen`, `~/.mozilla/firefox`, `~/.librewolf`, `~/.zen`, and the same
  browsers' `~/.var/app/<id>/…` and `~/snap/…` folders: Import (Settings, or the first-run setup) brings over
  bookmarks, history, passwords, cookies and open tabs from those browsers. It needs a whole profile (Local State,
  Login Data, Cookies, History, Bookmarks, session files), which a file chooser can't hand over, and people don't
  know where their profiles live. Each grant is one browser's own folder, read-only; nothing else of the home folder
  or `~/.config` is visible. Upstream's tests read the engine's import table and fail if a folder it reads isn't
  granted here, and the install test checks that no other config folder is visible.

There is no `home` or `host` access, no `org.freedesktop.Flatpak` (no host commands), and no session or system bus
access beyond the names above.

### Known limits
- Native messaging hosts (password managers' desktop bridges) run outside the sandbox, so extensions can't reach
  them yet (upstream #3642).
- Making Yukon the default browser from its own Settings needs `xdg-settings`; the desktop's settings work
  (upstream #3643).

### Checks
Attach the results of flatpak-builder-lint on the manifest, metainfo and repository. Include the
tested distributions and versions and the result of launching Chromium through zypak.
```

## Domain verification

The application ID in the packaging files is a proposed identity. Confirm that the project controls the
corresponding domain before requesting verification. A placeholder host cannot establish ownership.

If using a verified project domain, place the portal token as the only line of
`apps/site/public/.well-known/org.flathub.VerifiedApps.txt`. Check `infra/site/dist/.well-known/`
after `infra/site/deploy.sh build`. Publishing the file with `pnpm -C apps/site run deploy` requires
the owner's approval. Once the file is served at `/.well-known/org.flathub.VerifiedApps.txt` on that
domain, verify in the portal and keep the file available.

## After it is on Flathub

### Who maintains `flathub/dev.yukon.Yukon`

If the submission is accepted with this ID, add the project owner alongside the submitting maintainer.

### How a release reaches Flathub

1. A stable release is published on GitHub with `Yukon-<version>-linux-x64.tar.xz`. Nightlies are prereleases, so
   `releases/latest` never returns one.
2. flatpak-external-data-checker (Flathub's bot, about hourly) reads `x-checker-data` on the tarball source: the
   `json` checker on `https://api.github.com/repos/SomeMedic/Yukon/releases/latest` takes the version from
   `tag_name`, the asset URL from the `Yukon-<version>-linux-x64.tar.xz` asset and the date from `published_at`.
   Because it is `is-main-source`, its pull request also adds the `<release>` to the metainfo, so one pull request
   carries the whole update. zypak's `git` checker opens its own pull request for a new `v<year>.<month>` tag.
3. Flathub builds the pull request. A maintainer merges it once the test build passes; the build is published a few
   hours later and `flatpak update` and software centres offer it.

The bot's `<release>` entries carry no description. To give one its Linux lines, push only the generated
`dev.yukon.Yukon.metainfo.xml` from `linux_formats.py flathub` onto the bot's branch before merging (or update
`ZYPAK` in `linux_formats.py` first so regenerating the manifest doesn't revert a zypak bot bump). Anything else in the manifest
(finish-args, build commands, the runtime branch) is changed in `linux_formats.py` first, then regenerated and pushed
to `flathub/dev.yukon.Yukon` by hand; a release where the tarball is missing (a Linux build left out) gets no bot pull
request until the tarball is uploaded to that release or the next stable ships with it.

### What changes in Yukon

The GPUI app's update alert reads `/app/lib/yukon/package-manager` to distinguish installs.
The bundle's manifest writes `flatpak`, which selects instructions for replacing the local bundle.
The Flathub manifest (`linux_formats.py flathub`) leaves the marker empty, so the app shows generic steps.
These steps assume a release page. For local testing, rebuild the bundle as described under
[packaging](linux-port.md#packaging-and-installing).

The origin is hidden from the sandbox. Both the bundle's disabled `yukon-origin` remote and
Flathub's `flathub` remote are absent from `/.flatpak-info`. If the package is accepted, add a
`flathub` marker and direct stable builds to `flatpak update` or the software centre. Allow for
the delay between a release and the Flathub build.

Once the listing is live, test moving from a local bundle to Flathub using a disposable profile.
Both installs use `~/.var/app/dev.yukon.Yukon` if they share the same application ID.

```bash
flatpak uninstall dev.yukon.Yukon
flatpak install flathub dev.yukon.Yukon
```

Once it is live, `scripts/linux/linux-port.md` › Installing on Linux and the README lead with `flatpak install flathub
dev.yukon.Yukon`, and the release page keeps the bundle for offline installs.

## Known Flatpak bugs and review

Neither open Flatpak bug should block review: Flathub reviews permissions, metainfo, licensing and the build, not
feature completeness.

- **#3642, native messaging.** A fix that starts host programs needs `--talk-name=org.freedesktop.Flatpak`, which
  reviewers question for any app, so it should stay out of the submission. It is not quick: it needs a wrapper per
  host or the WebExtensions portal, which isn't in xdg-desktop-portal yet.
- **#3643, default browser.** Not a blocker. The quick, isolated part is UI only: inside a Flatpak (the desktop app
  already reads `FLATPAK_ID` in `crates/yukon-app/src/system_setup/linux.rs` to resolve its desktop ID), Settings could
  replace Set Yukon as Default with a line pointing at the desktop's default-apps settings instead of calling
  `xdg-settings` from inside the sandbox. Reporting whether Yukon is the default from inside the sandbox needs a
  host-side mechanism or portal.

## Checking it locally

The checks Flathub runs, without installing flatpak on the host (Docker, privileged for bubblewrap):

```bash
lint=ghcr.io/flathub/flatpak-builder-lint:latest
docker run --rm -v "$PWD/flathub-submission:/m:ro" $lint manifest /m/dev.yukon.Yukon.json
docker run --rm -v "$PWD/flathub-submission:/m:ro" $lint appstream /m/dev.yukon.Yukon.metainfo.xml
```

The linter image also carries flatpak-builder. Build as Flathub does (`--sandbox`, screenshots mirrored), as root
into the container's system installation: a user installation refuses root, and as an ordinary user the build
sandbox fails (`bwrap: loopback: Failed RTM_NEWADDR`) on a host whose AppArmor restricts unprivileged user
namespaces (Ubuntu 24.04 and later):

```bash
docker run --rm --privileged -v "$PWD/flathub-submission:/work" --entrypoint bash $lint -c '
  cd /work
  flatpak remote-add --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
  flatpak-builder --sandbox --force-clean --install-deps-from=flathub --default-branch=stable --disable-rofiles-fuse \
    --mirror-screenshots-url=https://dl.flathub.org/media --compose-url-policy=full --repo=repo builddir dev.yukon.Yukon.json
  mkdir -p builddir/files/share/app-info/media
  ostree commit --repo=repo --canonical-permissions --branch=screenshots/x86_64 builddir/files/share/app-info/media
  flatpak build-bundle --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo repo yukon.flatpak dev.yukon.Yukon stable
  flatpak-builder-lint repo repo'
scripts/linux/flatpak-install-test.sh flathub-submission/yukon.flatpak
```

The only remaining note is appstream's pedantic `cid-contains-uppercase-letter`: the id is `dev.yukon.Yukon`, as
Flathub's own naming rules allow, and Flathub ignores pedantic notes. The Linux workflow's `gpui-install` and `release-packages-x64` jobs lint the
manifest with the same image (pinned by digest) and validate the metainfo offline on every full run.
