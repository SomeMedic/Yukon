# Contributing to Yukon

Yukon is a source distribution with a Rust and GPUI desktop shell, YukonCore and native phone clients. Start with the [documentation map](DOCUMENTATION.md) and the [architecture guide](.agents/guides/architecture.md). The [workflow templates](.github/workflow-templates/) preserve the build and review procedures. This fork has no active release pipeline or nightly channel.

## Scope

Describe the problem, affected platforms and intended behavior before changing code. Check for an existing issue or patch before opening another one. Keep bug fixes reproducible and feature changes focused. Preserve existing commands, profile compatibility, main controls and security prompts. [Project rules](AGENTS.md) cover approval of changed shortcuts, primary buttons and the sidebar.

The [design guide](spec/design-system/README.md) is the visual reference for Lagoon, Carbon and Canoe. Compare a proposed UI change with the same scene in both appearances and keep the corresponding feature available in every layout. The older [feature comparison](spec/dia-parity.md) records past research.

- Keep optional AI integrations in opt-in plugins, outside the base browser.
- Preserve the existing user-controlled sync model. Do not introduce a new Yukon account requirement.
- Keep browsing data out of telemetry and use synthetic profiles for reproductions. Follow the [privacy specification](spec/privacy.md).

## Getting it running

### Preview a Rust desktop view

Run `scripts/ui-preview.mjs --watch` from the checkout with Node 24 and the pinned Rust toolchain.
It opens the real GPUI onboarding view on an in-memory host. It needs the usual native GPUI build
dependencies (Xcode or Command Line Tools on macOS, X11 and Vulkan on Linux). It skips Chromium,
the app bundle and browser profiles.

```sh
scripts/ui-preview.mjs --watch layout fresh
scripts/ui-preview.mjs --watch browser
scripts/ui-preview.mjs --watch components
scripts/ui-preview.mjs settings
scripts/ui-preview.mjs --watch popovers
scripts/ui-preview.mjs --watch ntp ask
```

`ntp` opens the New Tab page with one of its cards showing: `ask` (Help fix Yukon?), `check-in`
or `postcard` (release notes). The ask never shows beside the other two, so each is its own preview.

Open Design System at `yukon://design-system` in Yukon Dev or use the `components` preview above.
Open `yukon://design-system#foundations` for Typography. The old `#tokens` link opens it too.
The nine Foundations sections are Typography, Colors, Spacing & Layout, Shape, Elevation,
Materials, Motion, Iconography and Calibration. Try `#shape`, `#spacing-layout` and `#iconography`.
The previous radius, borders, spacing, layout and glyphs links still work.

See Patterns → Settings for grouped controls. Use `list::group_header`, `list::group` and
`list::Row` together so labels, dividers and headings stay aligned. Routine actions use
the default `PushButton`. Use `.says()` for search-only context and `.explains()` for
consequences or instructions that need to be visible. Route nested groups through
`Preferences::for_row` so navigation and search reveal the same rows.

Use `TextRole::Body.apply(div())` or another role from `primitives::tokens::typography`
to set size, line height and weight together. Use `border::DIVIDER`, `border::FIELD` and
`border::FOCUS` for separators, fields and focus rings. Use the Spacing & Layout width picker to see
columns wrap in smaller containers. Motion plays the shared easing curves once and supports
manual scrubbing with Reduce Motion enabled. Use `p.panel_text.supporting` for secondary
labels on neutral panels. Link and destructive buttons use the corresponding panel text
colors so adjusting their contrast leaves the accent and destructive fills alone. Color pair
ratios include alpha compositing over the preview canvas. Check glass separately against
real backdrops.

Components covers Buttons, Icon Buttons, Inputs, Selection Controls, Menus, Lists, Overlays,
Feedback and Badges & Keycaps. Patterns covers Sidebar, Site Controls, Toolbar, Settings and
Onboarding. Patterns compose the same production renderers with local example data. Use
`#sidebar` to review the selected-tab pill and hover cards, `#toolbar` for floating navigation
and `#site` for the interactive site popover. Expand individual controls there for edge cases.

On macOS, `scripts/ui-preview.mjs popovers` builds only the Swift panel sources and opens Site Controls and Downloads side by side with sample data. Toggle Liquid Glass to compare the system material with the solid fill. The Camera, Pause, Clear and Reset controls change preview data only. Use the browser for end-to-end action and anchor checks.

Keep actions, settings, form rows, onboarding choices and selection tiles on stable surfaces.
Use glass for floating navigation, popovers and transient overlays. Group related navigation
controls in one capsule. Keep tint experiments and merging diagnostics in the separate
`yukon://design-system#glass-playground` development view.

Use `PushButton` for actions, including `ButtonKind::Link` for inline links. Use a 24 pt chip for
compact toolbar actions and a 28 pt prompt for decisions in a popover. Use `Segmented` for
section navigation and `Select` for anchored choices. Use `KeyCap` for a shortcut chord and
`flow_buttons` for the 36 pt navigation actions in a setup flow. Only add a variant when a browser surface needs a distinct interaction
or layout. Keep disabled, selected and mixed states on the same control.

Shape uses five fixed radii (4, 8, 10, 12 and 16 pt), square edges and height-derived pills.
Choose a component role such as `radius::field()` or `radius::tile()` when styling a control.
Derive nested corners with `concentric(outer, inset)` and use `capsule(height)` for a full pill.
Colors starts with 12 semantic swatches and contrast examples. Expand Show all roles to
inspect the complete inventory. The light and dark neutral scales in `yukon-theme` supply
shared default values. Preserve role names that themes or contrast settings override separately.

Use `.loading(true)` on `PushButton`, `PillButton` and `IconButton` while a request is
in flight. The same button keeps its label and geometry, exposes a busy state and blocks
activation. Set `.disabled(...)` separately for any condition that remains after loading.
Use `progress_bar` for determinate progress and `spinner` for indeterminate work.

### Migrating a desktop surface

1. Choose an existing control in `yukon://design-system`. Compose its behavior in the
   feature. A new control belongs in `primitives/controls` with a working gallery example.
   The invariant suite scans public `RenderOnce` primitives, control functions returning
   elements, named variants and theme roles. It also checks indirect examples and excludes
   the nonvisual sheet focus wrapper. Review app-specific compositions in their own context.
2. Run `scripts/lint-patterns.sh --test crates/yukon-ui/src` and
   `node --test scripts/gpui-invariants.test.mjs`. Pattern lint rejects new raw colors,
   corner radii, arbitrary type measurements and styled clickable div chains in feature code.
   Existing findings remain warnings until migrated. Local comparisons use the merge base
   with `origin/main` (or `HEAD` when the remote is absent) and include untracked files.
   The CI template compares against the PR base. Set `YUKON_DESIGN_BASE` to an explicit base for a stack.
3. Record the same interaction before and after migration in a hidden scratch instance.
   Include keyboard focus, disabled and loading states where applicable. Check light and
   dark appearances, contrast and reduced motion. Attach video to the PR before landing.
   Follow the visual evidence rules in `AGENTS.md`. Reviewers verify that the video covers the change.

The gallery uses local example state. Select menus open over their triggers. The two raw
glass experiments are developer diagnostics at `yukon://design-system#glass-playground`.
High contrast and systems without native glass use Classic. Normal release builds exclude the page.

When adding a new control or visual variant, add a live example in
`crates/yukon-ui/src/pages/components/`. Use the production renderer and its own metrics.
The GPUI invariants check references to control variants and color roles. The browser interaction
test exercises each section and checks that the examples leave the real tab and settings alone.

Use `--help` for onboarding steps. An optional source such as `arc` applies the usual preset, which
can skip questions. Use `fresh` to see the full set. Omit `--watch` for one launch.

The first build prepares the cache. Keep the same checkout, `CARGO_TARGET_DIR` and compiler flags.
With `--watch`, saving a Rust file in `crates/yukon-ui` or `crates/yukon-theme` starts an incremental
build. A successful build restarts the preview at the requested step and source. In-window edits
reset on restart. A failed build leaves the previous window running. Ctrl-C stops the watcher.

This preview is for layout and interaction work. Use the full app for page content, plugins,
system integrations, persistence and performance measurements.

### macOS app

Use the pinned Rust toolchain in `rust-toolchain.toml`, Xcode 26 or later and Node.js 24. For shell work, build with the mock engine. This path does not load websites.

```sh
scripts/build-gpui-macos.sh --no-framework --out build
```

For real pages, first provide a compatible YukonCore build. Follow [the engine build guide](spec/engine/build.md) and confirm the local framework matches the checkout before building the full app. The inherited engine tables do not guarantee a downloadable framework. The [Windows](scripts/windows/windows.md) and [Linux](scripts/linux/linux-port.md) notes cover their platform requirements.

Use an isolated directory for each test instance. Keep launches in the background and follow the [verification guide](.agents/guides/verification.md) for scenarios that require foreground interaction.

### Repository map

| Path | What |
| --- | --- |
| `crates/` | The GPUI desktop app |
| `apps/browser` | Repo conventions, security boundary table, and official plugins pin |
| `packages/yukoncore` | Engine manifests, fetch/strip scripts, and engine fixtures |
| `packages/core` | Omnibox parsing and suggestions, pure TypeScript with tests |
| `packages/core-rs`, `packages/sync` | Shared Rust cores, iCloud sync |
| `engine/` | Our patches to Chromium and our Chrome-side code |
| `apps/site` | Static Yukon site (Astro) |
| `infra/<service>` | Deploy setups, one folder per service |

`.agents/guides/architecture.md` explains the architecture in depth. It's written for agents and is just as useful to people.

## What a good change looks like

### Match the approved scene

Use the scene number, theme, color scheme, crop and logical window size from [the reference set](spec/design-system/README.md). Check the full-resolution PNG against the running window. Include the measured spacing, bounds, fonts and colors in the review. Record transitions at a consistent frame rate and inspect intermediate frames. A static frame cannot settle timing, focus, drag targets or keyboard behavior.

Keep these interaction checks in the review.

- Dismissing something never pauses playback, opens a window, or drags you to another tab. Closing the mini player
  must not bring the browser forward.
- Going back to the source ends the temporary view. Open the tab whose video is in picture-in-picture and PiP stops.
- Clicking outside a popover or a focused field closes it.
- Nothing reopens right after you close it.
- Actions follow the active profile and the last active window. A link from another app opens in the profile you were
  just using, and ⌘⇧T reopens this profile's tab, not the other one's.
- Hover never moves anything.
- Motion animates. Sidebars slide, the toolbar eases away, the command bar grows out of the URL field. Nothing snaps
  into place or flickers, traffic lights included.
- Check Yukon shortcuts in every focus context. On a trackpad ⌘-scroll scrolls; with a mouse it zooms. That one
  has regressed twice.
- Check every layout you touched: address bar in the sidebar, address bar on top, horizontal tabs. Several bugs only
  showed up in one of them.

### It lets Chrome do the work

Yukon is real Chromium. Before writing our own version of something, check whether Chrome already does it and we're
getting in the way. "Shouldn't Chrome's default behaviour just work here?" is the first question the owner asks about
a bug, and the answer is often yes. When a fix needs a hook in Chrome's code, keep it the smallest hook that works.

### It's simple

A bug that happens sometimes usually means two pieces of code disagree about who owns the state. Pressing F to leave
full screen once put the video into PiP, flickered PiP, or worked, depending on timing. The fix there was deleting a
layer, not adding a guard. Prefer the change that removes code. Reject complexity out of proportion to the gain: a
900-line change to save 2 ms doesn't go in.

### It's fast, and stays fast

Compare the branch and its base commit on the same quiet machine, alternating runs
(`scripts/benchmarks/perf/README.md`). Every cache, prefetch or cut request ships with a staleness test. Create something, reload,
and it's there. Delete it, and it's gone. Fewer requests isn't a goal by itself, and a metric that hasn't been shown
to follow real wall-clock time doesn't count as proof.

## Code style

- **No comments.** Not in source, scripts or config. Name things so the code says what it does, and put the why in
  the commit message. Tool directives (`@ts-expect-error`, `#pragma`, `swiftlint:`), shebangs and license headers
  stay.
- Read the surrounding code first and match its naming and idioms. New features go in new files where that makes
  sense.
- Repo skills live only in `.agents/skills` (linked as `.claude/skills`) and hold only Yukon-specific maintainer
  workflows (`release`, `stats`). Personal workflow skills and generic design or language skills belong in your own
  agent's user directory, so the repo never overrides them. Deploy setups live only in `infra/<service>`.

## Testing

Reproduce the bug before you fix it, ideally with a check that fails. Then fix it and watch the same check pass.
Tests run the real production code. A copy of the logic inside a test proves nothing about the app.

Run what covers your change, once before and once after, then the checks next to it. You don't need the full suite
for a small fix.

Include the checks you actually ran and any missing platform coverage. Document any missing toolchain or framework. The inactive workflow templates do not run tests for your branch.

```sh
pnpm typecheck
pnpm test                               # every unit test, cached by Turbo
python3 engine/patches/series.py check  # if you touched engine/patches
```

The end-to-end checks (shortcuts, tab dragging, profile swipes, windowing, sync, import, the engine acceptance run)
need a built app and run hidden instances. `.agents/guides/testing.md` lists each one with what it guards. When you fix a
regression, add its case to the matching check so it can't come back quietly.

Never read a real browser profile in a test, Yukon's included. Build fixtures. Screenshots for the site, the README or
a PR use neutral pages, never someone's feed or personal data.

## Engine changes

Chromium builds are incremental. Never run `gn clean` or `gclient sync` on a tree you care about, and don't delete
`out/`: a full rebuild costs about five hours. Patches go in `engine/patches/` in the order `engine/patches/series`
gives, and our Chrome-side code lives in `engine/chromium` and `engine/yukoncore`. `spec/engine/build.md` covers
both. Identify changed engine inputs and any required rebuild in the pull request. Publishing a new engine is a separate operation.

Security-sensitive code gets extra care. Passwords and card numbers stay on their native path and never go through
the generic JS-to-engine call. Anything that weakens a Chrome security UI (the full-screen exit notice, permission
prompts, re-auth) needs a strong reason in the PR.

## Reporting a bug

Use a small example and a temporary profile. Record the checkout commit, OS, hardware, build type, engine, steps, expected result and actual result. For an interface issue add the window size, scaling, layout and appearance. Remove account names, cookies, history, personal URLs and tokens from attachments. For vulnerabilities follow [SECURITY.md](SECURITY.md).

## Pull requests

- Keep each pull request about one problem. Reference a relevant Yukon issue when one exists. Avoid copying issue numbers from archived reports.
- Include tests and update the relevant [help page](apps/docs/README.md) and specification in the same change. Use the [pull request template](.github/pull_request_template.md).
- For user-visible changes provide real before and after video. Follow the human review, owner approval and landing requirements in [AGENTS.md](AGENTS.md) and the [review guide](.agents/guides/git-and-prs.md). Approval of a visual reference does not approve a particular patch.
- Report what passed, what failed and what remains unverified. Address review findings before asking to merge. Where a required automation is unavailable, flag that gap to the maintainer.

## Writing

Use the names and commands shown in the current build. Keep target behavior in the design guide until the implementation is verified. Distinguish local examples, available services and [historical release notes](apps/site/src/content/README.md).

## Working with a coding agent

Read `AGENTS.md` and the relevant area guide first. Preserve user data and work in progress, keep test instances isolated and inspect the final diff. List the model and harness at the end of the pull request description.

## License

Review [NOTICE](NOTICE), the [source license](LICENSE.Apache-2.0), the [distribution license](LICENSE) and the preserved [Contributor License Agreement](CLA.md). Ask the maintainer about any required agreement before contributing. The repository contains no active signing workflow.
