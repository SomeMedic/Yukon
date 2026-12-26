<p align="center">
  <img src="assets/brand/yukon/source/app-icon.png" width="136" alt="Yukon mountain with a river forming the letter Y">
</p>

<h1 align="center">Yukon</h1>

<p align="center">A browser with a native Rust and GPUI interface and a Chromium engine.</p>

Yukon is a development fork. It has its own application identifiers, profile directories, command-line tool and internal addresses such as `yukon://settings`. This repository currently distributes source code. There is no official Yukon installer or update feed.

## Documentation

Start with the [first release checklist](ROADMAP.md), [documentation map](DOCUMENTATION.md), [user guide](apps/docs/docs/index.mdx) or [contributor guide](CONTRIBUTING.md). See [security reporting](SECURITY.md) for private reports.

The [Yukon design guide](spec/design-system/README.md) defines the approved Lagoon, Carbon and Canoe layouts in light and dark. The guide includes 19 desktop scenarios and one phone New Tab scenario. These are implementation targets. For controls you can use today, see [Appearance](apps/docs/docs/appearance.mdx).

## Development

Use the Rust version in [rust-toolchain.toml](rust-toolchain.toml) and Node.js 24. Check the desktop app and run the focused tests from the repository root.

```sh
cargo check --locked -p yukon-app --features bin --bin yukon
cargo test --locked -p yukon-theme --lib
node --test scripts/build-gpui-macos-engine-fallback.test.mjs
node scripts/check-yukon-brand.mjs
```

On macOS, you can build the shell with a mock engine to work on the interface.

```sh
scripts/build-gpui-macos.sh --no-framework --out build
```

Browsing real sites requires a matching YukonCore build. The [engine sources and patches](engine/) use the Yukon identifiers. The inherited automation is stored in [workflow templates](.github/workflow-templates/) pending setup of the fork’s own build and signing infrastructure. Some engineering notes describe the original build environment.

## Artwork

The [Yukon mark](assets/brand/yukon/source/Yukon-08-02.png) combines a mountain ridge with a river in the shape of a Y. See the [asset guide](assets/brand/yukon/) for the platform variants.

## Licensing

The original source and third-party credits are preserved in [NOTICE](NOTICE). See [Apache 2.0](LICENSE.Apache-2.0) for the application source and [GPLv3](LICENSE) for the combined browser distribution.
