# Yukon documentation

Start with the [source checkout](README.md) or the [user guide](apps/docs/docs/index.mdx). Yukon is in development. The repository provides source code. It has no official installers, automatic update feed or hosted help service. A local shell built with `--no-framework` displays the interface. Browsing real sites requires a matching YukonCore build.

## Choose the right reference

| Question | Start here |
| --- | --- |
| What comes next? | [Roadmap in Russian](ROADMAP.md) · [Personal release 0.4.0](spec/releases/0.4.0/README.md) · [0.4.0 guide in Russian](spec/releases/0.4.0/guide.md) · [0.3.0 and rollback](spec/releases/0.3.0/README.md) |
| What can I use today? | [Build and update](apps/docs/docs/install.mdx) · [Current appearance settings](apps/docs/docs/appearance.mdx) · [Troubleshooting](apps/docs/docs/troubleshooting.mdx) |
| What should the new interface look like? | [Yukon design guide 1.0 in Russian](spec/design-system/README.md) · [All 120 frame records](spec/design-system/reference.json) · [Verify the originals](spec/design-system/VERIFY.md) |
| How do I contribute? | [Contributing](CONTRIBUTING.md) · [Architecture](.agents/guides/architecture.md) · [Verification](.agents/guides/verification.md) |
| How do I report a problem? | [Reproduction steps](CONTRIBUTING.md#reporting-a-bug) · [Private security reporting](SECURITY.md) · [Feedback transport](spec/feedback.md) |

The approved design targets three different layouts. Lagoon uses a full sidebar, Carbon a narrow icon rail, and Canoe a bottom tab bar with the address in the active tab. Each has light and dark variants. The 114 desktop frames and six phone New Tab frames define the target. The current app and the developer component gallery still use the existing controls. The design guide tracks open decisions separately, including the first-run default and migration of existing profiles.

## User guide

The following links open the sources directly. To follow internal routes such as `/command-bar`, [run the help site locally](apps/docs/README.md).

| Topic | Pages |
| --- | --- |
| Getting started | [Welcome](apps/docs/docs/index.mdx) · [Building](apps/docs/docs/install.mdx) · [Import](apps/docs/docs/import.mdx) · [Linux](apps/docs/docs/linux.mdx) · [Windows](apps/docs/docs/windows-blocked.mdx) · [Phone](apps/docs/docs/phone.mdx) |
| Browsing | [Tabs and sidebar](apps/docs/docs/sidebar-and-tabs.mdx) · [Command bar](apps/docs/docs/command-bar.mdx) · [Split view](apps/docs/docs/split-view.mdx) · [Site controls](apps/docs/docs/site-controls.mdx) · [Shortcuts](apps/docs/docs/shortcuts.mdx) |
| Personalization | [Appearance](apps/docs/docs/appearance.mdx) · [Profiles and spaces](apps/docs/docs/spaces-and-profiles.mdx) · [Settings](apps/docs/docs/settings.mdx) · [Configuration](apps/docs/docs/config.mdx) · [Plugins](apps/docs/docs/plugins.mdx) |
| Data and support | [Privacy](apps/docs/docs/privacy.mdx) · [Sync](apps/docs/docs/sync.mdx) · [Automation](apps/docs/docs/automation.mdx) · [Troubleshooting](apps/docs/docs/troubleshooting.mdx) |
| Command line | [Start](apps/docs/docs/cli/index.mdx) · [Browsing](apps/docs/docs/cli/browse.mdx) · [Tabs](apps/docs/docs/cli/tabs.mdx) · [Data](apps/docs/docs/cli/data.mdx) · [Events](apps/docs/docs/cli/events.mdx) · [Calls](apps/docs/docs/cli/call.mdx) · [Scripting](apps/docs/docs/cli/scripting.mdx) · [Reference](apps/docs/docs/cli/reference.mdx) |

## Development

| Area | Source and operating notes |
| --- | --- |
| Native interface | [GPUI](.agents/guides/gpui.md) · [Current shared tokens](spec/design-tokens/README.md) · [Yukon artwork](assets/brand/yukon/README.md) · [Motion](crates/yukon-motion/README.md) |
| Desktop | [macOS](README.md#development) · [Linux](scripts/linux/linux-port.md) · [Wayland](spec/engine/linux-wayland-embedding.md) · [Nix](nix/README.md) · [Windows](scripts/windows/windows.md) |
| Phone | [iPhone](apps/iphone/AGENTS.md) · [Android](apps/android/README.md) · [Swift bridge](packages/mobile-core/README.md) · [Gradle bridge](packages/mobile-core/android/README.md) · [Shared Rust ABI](packages/core-rs/ABI.md) |
| Engine | [YukonCore API](spec/engine/api.md) · [macOS build and patches](spec/engine/build.md) · [Windows engine](spec/engine/build-windows.md) · [Process architecture](spec/engine/out-of-process-architecture.md) |
| Profiles and data | [Configuration](spec/config.md) · [Settings coverage](spec/feature-matrix.json) · [Privacy](spec/privacy.md) · [Sync](packages/sync/sync.md) · [Cloud vault](spec/cloud-vault.md) |
| Automation | [CLI](spec/cli.md) · [Control socket](spec/control-socket.md) · [Automation](spec/automation.md) · [Diagnostics](spec/doctor.md) |
| Plugins | [Plugin API](spec/plugins-v3.md) · [Plugin pages](spec/plugin-pages.md) · [Tokens](spec/plugin-tokens.md) · [Examples](extras/plugins/) |
| Verification | [Tests](.agents/guides/testing.md) · [GPUI checks](.agents/guides/gpui-checks.md) · [Performance](scripts/benchmarks/perf/README.md) · [Security testing](scripts/security/security-testing.md) · [Formal verification](.agents/guides/formal-verification.md) |
| Project surfaces | [Static site](apps/site/README.md) · [Help site](apps/docs/README.md) · [Telemetry](telemetry/README.md) · [Videos](apps/videos/README.md) |

## Reading the inherited material

- The [automation templates](.github/workflow-templates/) document possible checks and publishing steps. They are inactive in this checkout. A template, package recipe or runbook does not establish that a build, runner or hosted service exists. Addresses under `.invalid` are placeholders.
- The [release archive](apps/site/src/content/README.md), past benchmark results, upstream pull request numbers and [comparative UI research](spec/dia-parity.md) describe the source project's history. Use a Yukon commit and a reproducible test to describe the fork today.
- Keep original attribution in [NOTICE](NOTICE). See the [Yukon license overview](README.md#licensing) and the [archive of the original contributor agreement](CLA.md#historical-agreement).

When a feature changes, update the relevant help page, its technical specification and the verification instructions together. For a new visual state, record its theme, color scheme, viewport and reference before changing the comparison set.
