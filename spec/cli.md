# The `yukon` command

A compatible `yukon` command drives the running browser through the [control socket](control-socket.md).
See [automation](automation.md) for commands, subscriptions and hooks.

This repository contains the browser side of the protocol and the packaging scripts. The CLI implementation
is separate. Yukon currently publishes no installer, plugin binaries or standalone CLI releases.
The steps below apply to builds that include compatible CLI artifacts.

## Packaging the command

- **The pin.** `apps/browser/official-plugins.json` names each official plugin Yukon bundles: its version, the GitHub
  release it comes from and the SHA-256 of each artifact (`macos-arm64`, `linux-x64`, `linux-arm64`, `windows-x64` and
  `windows-arm64`, the plugin folders; `<platform>-standalone`, the command's tarballs; `installer`, `install.sh`). A `null` SHA-256 means not published yet, and every release step that needs it
  refuses. `scripts/release/official-plugins.py pin cli <version>` writes the hashes of a published release, and
  `check` (in the tests) holds the file well formed and `apps/cli/install.sh` equal to the pinned installer. The app's
  official catalogue (`state/plugins/official.ts`) is held equal to it by a test.
- **macOS.** The [release workflow template](../.github/workflow-templates/) uses a `build` job without secrets.
  It fetches the pinned folder, checks its SHA-256 and
  unpacks it (`official-plugins.py bundle`: files and folders only, its `plugin.json` must be the pinned name and
  version). The `sign` job signs its Mach-Os inside out with the app's Developer ID and hardened runtime, writes each
  plugin's payload digest into `Info.plist` (`YukonBuiltInPlugins`) and the program registry its manifests' `claim`s and
  the pin's `legacyInstall` make (`YukonProgramRegistry`, `spec/plugins-v3.md`), then signs the app; `verify.sh`
  recomputes both on the signed app and checks every Mach-O's signature and runtime flag. The plugins repo never needs the
  signing identity. The macOS template omits the standalone `yukon-cli-*.tar.gz`.
- **Linux** has no plugins yet, so the package carries the command for its installer: `official-plugins.py linux-cli
  <app version>` fetches the pinned linux-x64 tarball, checks it, and renames it `yukon-cli-<app version>-linux-x64.tar.gz`
  with that top folder, the name the Linux engine's installer (`ac_linux_cli.cc`) expects; `scripts/linux/package.py`
  puts it in `lib/yukon/cli/` with `apps/cli/install.sh` and its digest. The smoke's `cli-install` checks that the
  installed `yukon --version` prints a version (the command's own, not the app's).
- **Windows** installs the same way as macOS and Linux, from the `windows-x64` or `windows-arm64` plugin folder (its
  manifest runs `bin/yukon.exe`; `fetch` refuses a Windows folder whose programs don't end in `.exe`, `.com`, `.cmd` or
  `.bat` or aren't in the archive). The app lists Command Line on Windows only once the pin has that folder, so it
  ships in two steps: the plugins repo's `cli-release.yml` publishes `cli-plugin-<version>-windows-{x64,arm64}.tar.gz`
  and `yukon-cli-<version>-windows-{x64,arm64}.tar.gz` (tag `cli-v<version>`), then `official-plugins.py pin cli
  <version>` here pins all four alongside the macOS and Linux ones. After a release pins them, every later
  `pin cli` requires them.
- **`apps/cli/install.sh`** is the one file of the command kept here: `scripts/linux/package.py` puts it in the Linux
  packages. It is a copy of the pinned release's `install.sh`, and `scripts/release/official-plugins.py check` fails
  when it isn't.

## Installing it in a prepared build

On macOS it's the **Command Line** plugin (`spec/plugins-v3.md`): a
fresh profile is offered it in Settings › Plugins and onboarding; Install downloads the pinned archive, and turning **Enabled** on in Settings › Plugins activates it.
Once installed, Command Line's page in Settings › Plugins shows whether `yukon` is on
PATH, or why it isn't, with Try Again, and holds Show the control pill and Programs you let in. Once installed it stays: Yukon keeps `~/.local/bin/yukon` linked to its copy in
`~/Library/Application Support/Yukon/Programs/cli/`, makes a new copy when the app brings a new version (checked against
the signed digest), and runs its after-update actions once per version (`yukon skills install --auto`,
`yukon skills refresh`, `yukon computer refresh`).

**Program control starts off on a new installation.** To opt in, use Settings › Advanced › Let programs
control Yukon, or approve Command Line in Settings › Plugins. Saved settings are preserved. Allowing programs to open
private windows requires a separate choice. Turning it off there or choosing Stop on the
control pill keeps it off across launches, installs and updates. Closing the pill only hides it.
Older versions saved Off as the default. When a verified, approved Command Line starts with that old default
and no recorded choice, Yukon saves On. A legacy approval without control does not restore it.
If the engine fails to start or stops listening, control goes off for the rest of that run and Yukon records its own Off
separately; only a missed start deadline is tried again at once, three times. The next launch restores that automatic
Off when the approved Command Line starts, and so do installing it, updating an approved copy (automatically or in
Settings) and migrating a legacy approval that included control. At launch and after an update Yukon asks the engine
first, with control still off. Where the administrator's policy refuses it, control stays closed. When the engine has
answered, Yukon checks again that the installed plugin still matches the approval, and only then saves On. When such a
restore ends without control, for example because the engine gave no answer, refused it or gave its server away, that is
final for the run: a plugin restart, Safe Mode or an update doesn't ask again, only the next launch does. The person can
still turn control on at any time. Yukon skips the restore when it can see that remote debugging is on in
`chrome://inspect`, which shares the engine's one debugging server. It can't see that for some Linux profiles from the
old web version, whose engine files are elsewhere.
Browser updates preserve the enabled state of Command Line and never override a decision to turn control off.
Yukon counts the cause in `usage_counts.cli_control_self_stop_<cause>` (`policy`, `listen`, `deadline`, `stopped`, `other`).

An install you approved moves to the version this Yukon pins by itself when the new version asks
for nothing you hadn't approved (`spec/plugins-v3.md`, #3868), and Command Line's page in Settings ›
Plugins then says "Updated by itself" and lists what's new. Python 0.4.0 to Bun 0.6.0 is such a move, and so is any later
pin with the same surface: the same control and `yukon` with the same after-update steps, plus a sandboxed, offline
`main` that first starts from the Show Status command. Its note says it added that code. The 0.4.0 daemon keeps running
beside the new one until Yukon quits (#3472). An `yukon` installed the old way (`~/Library/Application Support/Yukon/CLI/current`) that was never approved
in Yukon isn't adopted by itself: there's no approval to compare with. It stays on PATH, untouched, and Command Line
shows as available, its row in Settings › Plugins saying "An older yukon is installed. Install Command Line to update
it." Installing it moves the link to the new copy and points `CLI/current` into the store, so paths saved through it
keep working (`usage_counts.plugin_adoptions_waiting` counts these). There's no uninstall from
Settings; removing the link brings it back at the next launch.

On Linux, installing Command Line keeps the browser and CLI available under the same name. When Yukon finds
its packaged launcher in a system folder or under its own install prefix, it links `~/.local/bin/yukon` to the
runtime's `lib/yukon/yukon-launch` through `ProgramsV3/cli/.browser-launcher`. Moving the install updates that
managed link. An isolated `cliBinDir` links directly to its own CLI. Both PATH orders and shells that cached the old path reach the same launcher.
A different system program named `yukon` still blocks linking. Systems without Yukon's launcher keep a direct CLI link.

Bare launches, URLs, files, `--incognito` and `--new-window` open the browser. The command answers its own flags
`yukon --help`, `yukon -h` and `yukon --version`, alone or after shared options, as on macOS. A command such as `yukon tabs`
checks `$YUKON_CLI_HOME/current/bin/yukon` first when `YUKON_CLI_HOME` is set, then
`$YUKON_DATA_DIR/ProgramsV3/cli/current/bin/yukon` when `YUKON_DATA_DIR` is set, then the legacy
`${XDG_DATA_HOME:-$HOME/.local/share}/yukon/cli/current/bin/yukon` (when `YUKON_CLI_HOME` is unset), and finally
the Command Line plugin's default store at
`${XDG_DATA_HOME:-$HOME/.local/share}/yukon-gpui/ProgramsV3/cli/current/bin/yukon`. Adoption points the old install
at the plugin, and disabling or withdrawing the plugin clears `current` so the launcher never runs a disabled copy.
`usage_counts.plugin_programs_left_to_yukon_launcher` counts links written to the browser launcher.

While `cliControl` is on, `yukon` reaches Yukon two ways (`spec/automation.md`, `spec/control-socket.md`):
- **The control socket** (`YukonControl.sock`, mode 0600) carries the owner's methods. It has no token: the server
  checks that the peer runs as the same user (`getpeereid`) and who the program is: on macOS a hardened program
  signed with Yukon's Team ID (the bundled `yukon` and anything else Yukon ships) gets in at once, and any other
  program waits for you to allow it in the doorbell Yukon shows (`spec/automation.md` › Who the program is). On Linux the doorbell keys a program by its path and a SHA-256 of the file it runs (› Who the program is (Linux)). Test instances admit every process of the user.
- **The engine's token connection** carries `yukon browse`. It listens on loopback with a token written to
  `YukonControl.json`, which the user's own processes can read. It is a full DevTools client of the browser, the same
  as a `--remote-debugging-port` client (the owner's decision, #2807): every CDP domain and method, every target
  (`chrome://` and WebUI pages, extension pages, service workers, the browser target), every URL and browser context,
  and local files, so `yukon browse upload` (`DOM.setFileInputFiles`), `download` and `wait --download`
  (`Browser.setDownloadBehavior`), emulation on any tab, cookies, storage, request interception, screencasts and the
  debugger all work. Events and replies pass through unchanged.

  The control socket's `control.devtoolsEndpoint` hands out the port and token, only to programs the socket admitted
  (the doorbell's rule, `spec/control-socket.md` › The DevTools token). The command doesn't use it yet. Next it will,
  falling back to `YukonControl.json` only on an `unknown_method` reply to that request; after that the engine stops
  writing the token into the file, so the file no longer lets a program skip the doorbell.

  What still guards it is what keeps other users and web pages off the connection, not what a process running as
  you may do: the token (32 random bytes per start, compared in constant time, kept in the 0600 `YukonControl.json` and handed by
  the control socket's `control.devtoolsEndpoint` to programs it admitted, which keep it until the token connection
  restarts),
  loopback only, and nothing a browser sends: a request with an `Origin`, `Sec-Fetch-Site` or `Sec-Fetch-Dest` header, or
  a `Host` other than `127.0.0.1:<port>` or `localhost:<port>`, is refused before the token is read. So no web page,
  extension page, service worker or DNS-rebound name in a browser that sends Fetch Metadata (Chromium, Firefox 90 and
  later, Safari 16.4 and later) can open the socket or ask `/yukon/active`, even holding the token; a top-level GET from
  an older Safari still needs the token and can't read the answer. Then the `RemoteDebuggingAllowed` policy, and a data
  folder only you can write to: the engine opens the folder once, checks it belongs to you, that no one else can write
  to it, that no macOS access list lets anyone else in, that its disk doesn't ignore ownership, and on Linux that it isn't a mount that skips permission checks for other users (FUSE `allow_other` without `default_permissions`, SMB `noperm`), and creates, checks
  (0600, owned by you, any inherited macOS ACL removed) and renames the file through that same open folder, so a folder
  swapped meanwhile is never written to. The
  engine also keeps its bookkeeping: a command must be a JSON object with an integer `id` and a string `method`
  (`params`, if present, an object; `sessionId` naming a session this connection attached), one command per
  (session, id) until its reply, and at most 4096 waiting replies before the connection is closed. Showing a saved
  password still asks for your Mac's login, as it does in the Passwords page, since that check runs in the browser,
  not in DevTools. Plugins v3 subprocesses (when granted the Subprocesses capability) run with the user account's
  normal OS access and are not sandboxed from `YukonControl.json` or the app's data folder; grant Subprocesses only to
  trusted plugins (`spec/plugins-v3.md`).

  The engine records which tabs the command opened (`Target.createTarget`) for `yukon browse set viewport`'s
  off-screen move and marks off-screen targets `yukonOffscreen: true` in `Target.getTargets` and
  `Target.getTargetInfo`. It never closes a tab on its own: off-screen tabs are closed by the app, through YukonCore's
  normal close, 5 s after the last connection ends (`state/automation/offscreen.ts`). `ac_cli_control`'s status
  counts commands by domain (`tokenCommands`), sent as `usage_counts.cli_cdp_commands_<domain>`.

  Five methods on the token connection are answered by the engine and never reach a page's DevTools agent
  (`ac_cli_page_signals.cc`). Each is taken only on a session attached to a tab (a `page` or `tab` target), so it
  goes through the same inspection checks as that attach: the browser session, an iframe's session and a `targetId`
  parameter are refused, and each answer checks Chrome's DevTools availability policy for the tab again
  (`IsInspectionAllowed`):
  - `Yukon.consoleDelta {after?, generation?, limit?}` → `{entries, generation, reset, next, last, dropped, withheld,
    errors, more}`: the tab's console warnings, errors and uncaught exceptions, from a ring of the last 200 the engine
    keeps from the moment the tab joins a tab strip (`ac_cli_console_ring.cc`), so an action's receipt can show what
    the page logged during it without having turned on `Runtime` or `Log` first. Pass the reply's `next` as `after`
    and its `generation` as `generation`: when the tab's contents were replaced (a new ring) or the watermark is past
    the ring's end, the read starts over with `reset: true` instead of skipping entries. `withheld` counts entries
    from frames the policy says DevTools may not inspect, which are never returned. A page's process sends
    at most 5,000 warnings and errors in one second, and the ring takes at most 10,000 from the whole tab, which only
    a page with frames in several processes can reach. The rest of that second is left out, and one warning entry says
    how many.
  - `Yukon.focusedFrameOrigin {expectedOrigin?}` → `{focused, origin, opaque, secure, frameId, documentId, mainFrame,
    precursorOrigin?, matches?}`: the focused frame's committed origin as the browser process knows it, never what the
    page says, with `matches` against `expectedOrigin`, which must be a bare http or https origin (an opaque origin never matches). It is a check at one moment,
    not a binding: focus can move or the frame can navigate before the next input arrives. Reading it again after
    typing and comparing `frameId` and `documentId` (a new document in the same frame gets a new id) detects a change:
    a mismatch means focus or the document moved. Matching samples don't prove nothing happened in between, since focus
    can leave and come back while the keys are delivered. A frame the policy won't let DevTools inspect is refused.
  - `Yukon.pageScriptId {documentId?}` → `{scriptId, documentId}`: the V8 `scriptId` (as a string, or `null` when none
    is installed) of Yukon's internal main-world `page_script.js` on the tab's primary main frame, reported by the
    renderer over `ACPageHost::NotePageScript` after commit and post-prerender activation (and cleared when the
    main-world context is released), and `documentId`, the browser's own id for the main frame's current document
    (`null` when the frame isn't live). Every note names the document it was reported for, and the browser drops a
    note for any document other than the frame's current, active one, so a note still in flight from the previous page
    never lands on the next. To pin a script id and a listener lookup to one document, read `pageScriptId`, run
    `DOMDebugger.getEventListeners`, then call `pageScriptId` again with the `documentId` from the first reply: the
    call fails with "the page's document changed since documentId was read" when the main frame moved to another
    document in between, and a `documentId` that isn't a string is refused. The CLI uses it to ignore Yukon's own
    injected listeners during `DOMDebugger.getEventListeners` checks without leaking anything into page JS. A main
    frame the policy won't let DevTools inspect is refused. macOS only for now: other platforms return
    method-not-found until their renderer reports the id.
  - `Yukon.setLeanMode {enabled}` → `{enabled}`: toggles per-tab lean mode (macOS; returns method-not-found on other
    platforms so clients fall back) via a session-scoped RAII lease on the tab's `WebContents` (released automatically
    when the session detaches, the token connection closes or its approval ends). While active,
    `LeanURLLoaderFactory` blocks only `http`/`https` document image, font, audio, video and track subresources
    (`kDocumentSubResource`, refreshed live on existing frames via `YukonUpdateSubresourceLoaderFactories`) before
    they hit the network while leaving documents, scripts, stylesheets, fetch/XHR and `data:`/`blob:`/`file:` images
    untouched. Service Worker subresource fetches (`kServiceWorkerSubResource`) bypass the document factory. Enabling
    checks Chrome's DevTools policy on the tab and main frame, every blocked request checks the tab's and the
    requesting frame's policy again (an iframe the administrator keeps from DevTools loads as usual), and a policy
    change that refuses the tab ends every lease on it at once; releasing a session's lease (`enabled: false`) is allowed
    even after navigating to a non-inspectable URL, and the reply reports the tab's effective lean state across active
    session leases.
  - `Yukon.hitTest {x, y, backendNodeId?}` → `{hit, occluded?, blockedBy?, targetInOtherFrame?, hasClickListener,
    listener?, delegated, delegatedTo?, ancestorsChecked}`: hit-tests a point in CSS pixels from the viewport's top left
    in paint order (the node a real click there reaches), says whether `backendNodeId` is that node or holds it (first checking Chrome's DevTools policy for every frame the
    tab's session could reach, then comparing the node's document with the hit frame's in an isolated world, so a node
    of a same-origin iframe counts as another frame: `targetInOtherFrame`; a node that resolves nowhere is an error), and
    walks up at most 32 elements for the nearest click, pointer or touch listener from Blink's own listener registry
    (`ac_cli_hit_probe.cc`); a listener only on `html` or `body` counts as delegated, not as the element's own. A point
    over a cross-site iframe in its own process answers `{hit, remoteFrame: {frameId}, unsupported: "remote-frame"}`
    instead of calling the iframe a blocker: the hit test can't look inside a frame in another process yet, and iframe
    sessions don't take page signals. Before touching anything, the hit test checks that the policy lets DevTools
    inspect the frame at the point. It reads the scroll position before and after hit-testing and starts again (at most
    3 times) when the page scrolled in between. That is a consistency check, not a lock: a page that scrolls away
    and back between the two reads goes unnoticed, so on a page that is scrolling the answer is best effort. The walk up to
    listeners follows the flat tree (a slotted element's slot, then a shadow root's host). At most 4 hit tests run at
    once (more are refused), each has 3 s, one stops with an error if the page or the frame at the point navigates
    meanwhile, and one still running when its session detaches or its connection closes is called off.

  A background tab lays out at its window's page area, the size it has when the person opens it, so a screenshot or
  layout read from it matches what they'll see. On macOS the app keeps every tab bound to a window and not shown
  (opened by the app, by `Target.createTarget` or in another profile's space) on a hidden shelf that follows the shown
  page's slot as the window, sidebar or split changes (`hidden_pages/macos.rs`, #12388). Linux and Windows size a
  hosted page only when it's shown (#10841, #12393).

  Background tabs the command attaches to keep drawing while its session is attached (`ac_cli_visible_tabs.cc`), and
  every engine-side state of a connection (sessions, visible holds, running hit tests, pending `Yukon.*` replies)
  goes the moment the connection closes, so a command that crashes or is killed leaves nothing behind. The control socket's
  `tabs.hold {untilDisconnect: true, live: true}` gives a tab the same lifetime from a control connection, owned by that
  connection, so another connection using the same session name can't replace or release it
  (`spec/control-socket.md`).

  That hold doesn't change a page's own full screen: a video player's full-screen button in an attached tab still puts
  the window in full screen and hides the sidebar. The engine counts its own holds (`yukon::KeepTabVisible`) and
  treats a tab as shared (fullscreen-within-tab) only for a capturer that isn't one of them, as a real tab share is
  (`chromium-fullscreen-ignores-own-capture.patch`).

- **The control socket drives tabs too** (macOS and Linux, #4055). `devtools.attach`, `send`, `batch` and `detach`
  give a control connection a full DevTools session on a tab with its events pushed back, and `tabs.snapshot`,
  `tabs.waitSettled`, `tabs.hitTest`, `tabs.click` and `tabs.screenshot` are answered by the engine in the browser
  process (`spec/control-socket.md` › Driving a tab from the engine), so `yukon browse` can work against a normal running
  Yukon without the token connection or `--remote-debugging-port`, and with no approval prompt per tab.
  `tabs.handoff` hands a tab to the person for a step only they can do (a CAPTCHA, a passkey, a one-time code, a
  site's sign-in approval) and answers when they press Done or Cancel, so an agent that refuses CAPTCHAs waits for
  the person instead of failing (`spec/control-socket.md` › Handing a tab to the person). `tabs.challenge` names a
  bot challenge on a tab without touching it, so the agent knows when to hand over (`spec/control-socket.md` › Seeing a
  bot challenge). `tabs.clone` forks the person's tab into a background copy the agent owns, with its history,
  session storage and scroll, so `yukon browse tab clone --background` can try a form or page through results while
  the person keeps reading, and `tabs.closeClone` closes only that copy (`spec/control-socket.md` › Forking a tab into
  a background clone).

## The contract

- **Control protocol.** `hello` carries a protocol number both ways. Yukon answers with `protocol` (today 4) and
  `minClientProtocol`, and refuses a `hello` that names an older `protocol` with `unsupported_protocol` ("… update the
  command"); a `hello` with no `protocol` is taken as the current one, as every command before this change sent none.
  The command sends its `protocol` and refuses a Yukon whose `protocol` is under its `MIN_APP_PROTOCOL` ("… update
  Yukon"), before it sends anything else. A side raises its minimum only when it needs the other's newer behaviour, so a
  newer command against an older Yukon, or the reverse, either works or says which one to update. `yukon --version`
  reports the command's own version.
- **Methods.** `methods` lists every method the socket answers: `name`, `area`, `mutates`, `description`, `params` (a
  JSON Schema subset the socket checks before it runs anything) and `result`. The command's `yukon methods` prints it
  and `yukon call <method> [params]` calls any method, so a method Yukon adds is usable from the shell without a new
  command release. Adding methods doesn't change the protocol: a command that calls one an older Yukon lacks gets
  `unknown_method`. Every area, what it reads and changes, and what stays out of reach (passwords, card numbers,
  cookie values) is in `spec/control-socket.md`. Tile folders (`pins.*`), page icons (`favicons.get`), shared
  and live folders (`sharedFolders.*`, `live.*`), setup codes (`presets.*`) and Air Traffic Control rules
  (`airTraffic.*`) are there too.
- **One line is at most 1 MiB.** Every line Yukon writes on the socket (a reply, an event, a decide request) is at most
  1 MiB (1,048,576 bytes, newline included), the limit every shipped command reads (`MAX_LINE` in `control.py` and
  `control.rs`); a longer line makes the command drop the connection. Old commands can't change, so Yukon keeps to it:
  pages stop early, a read whose reply wouldn't fit answers `failed` saying what to narrow, a write whose result wouldn't
  fit answers a compact `{ok, oversized, …counts}` so it's never unclear whether the write happened, an event that
  wouldn't fit goes out summarized with `truncated: true`, and a decide request that wouldn't fit isn't sent (Yukon uses
  its default). A reader that falls behind loses its oldest events, never a reply or a decide message and never its connection
  in the middle of a line; the next event it gets carries `dropped: <n>`. Details in `spec/control-socket.md` › The 1 MiB line.
- **Launching, containers and private windows (#10520).** Yukon needs no handshake of its own for `--launch`: the
  command starts it (macOS `open -g -a Yukon`, so it never takes focus; Linux the installed launcher) and retries
  `hello` on `YukonControl.sock` until it answers or its deadline passes, then says which of Yukon not starting,
  `cliControl` being off (`failed` "control is off") or a protocol mismatch stopped it, as every other connection error
  does. `--container <id or name>` maps to `container` on `windows.create` and `apply`'s `open` op, and `profiles.containers`
  lists them; an older Yukon refuses the unknown field with `bad_request` naming it. `--private` maps to
  `windows.create {private: true}`, which Yukon refuses until the person turns on Let it open private windows (Command
  Line's page in Settings › Plugins, or Settings › Advanced › Let programs open private windows where Command Line isn't
  installed; `settings.set` and `config.json` can't). The private window belongs to the connection that opened it (the
  session's daemon keeps that connection), every other connection still sees no such window or tab, only that
  connection can close it, and it closes when that connection ends. Driving a private page (`yukon browse snapshot`,
  `click`) still needs the engine's token connection to let that one session into its own private target, which it
  refuses today (`spec/control-socket.md` › Private stays private on the token connection too); until then a private
  window is for pages the person finishes. The flags themselves live in the command (`plugins/cli`).
- **Release smoke.** `scripts/release/cli-bootstrap-smoke.sh` checks that a fresh profile gets no `yukon` until it installs
  Command Line, and that an installed one gets `yukon` from the signed copy at the pinned version with `yukon tabs`
  answering. Run `scripts/release/token-smoke.sh <scratch Yukon.app> <pinned cli/bin/yukon>` on macOS to check the
  real token connection. It snapshots a local page with 1,000 buttons, clicks one and closes the tab with
  `yukon repl --close`. After three seconds to settle, the session daemon must average under 3% CPU for six seconds
  with no commands running (#10923). The same session then handles the `yukon browse` checks.
  The React Native release smoke (`smoke.sh`, now on `release/legacy-desktop`) ran both. The GPUI release
  smoke (`gpui-smoke.sh`) doesn't run them yet, so run them by hand on a candidate until it does.
- **Telemetry.** The command's events go to the same service under `source = 'yukon-cli'` (the dashboard's CLI health
  page reads them); the What's Sent copy in the app lists them, since the consent is the app's. A new CLI event needs
  that copy changed here.
