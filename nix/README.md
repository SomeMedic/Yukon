# Yukon on NixOS

This flake repackages prebuilt Linux tarballs. It cannot compile Yukon or Chromium from source.
The [Yukon development fork](../README.md#development) does not publish these tarballs.
Start with the [Linux guide](../apps/docs/docs/linux.mdx) for source builds.

## Testing packaged builds

The commands below require an x86_64 or ARM64 (`aarch64`) Linux host with flakes enabled and a release
whose tarball and checksum match the pin for your architecture. Once those artifacts are available, test
the stable package with the following commands.

```sh
nix run github:SomeMedic/Yukon
nix build github:SomeMedic/Yukon#yukon
./result/bin/yukon-cli --version
```

To try Nightly, quit Yukon first. Both channels use the same profile by default.

```sh
nix run github:SomeMedic/Yukon#nightly
nix build github:SomeMedic/Yukon#nightly
```

From a checkout, use `nix run .` or `nix run .#nightly`. Each package expects a matching
Linux tarball, including the GPUI host, Chromium, uBlock Origin and CLI.
Building it does not compile Chromium or require a checkout of the engine.

## Install with a flake

Add this input alongside your existing nixpkgs input:

```nix
inputs.yukon = {
  url = "github:SomeMedic/Yukon";
  inputs.nixpkgs.follows = "nixpkgs";
};
```

Bind `yukon` in your outputs function, e.g. `outputs = { nixpkgs, yukon, ... }: ...`.
Add one of these inline modules to the corresponding `modules` list there.

For NixOS:

```nix
({ pkgs, ... }: {
  environment.systemPackages = [ yukon.packages.${pkgs.stdenv.hostPlatform.system}.default ];
})
```

For Home Manager:

```nix
({ pkgs, ... }: {
  home.packages = [ yukon.packages.${pkgs.stdenv.hostPlatform.system}.default ];
})
```

For Nightly, replace `.default` with `.nightly` in either example.
Install one channel at a time because both provide the same commands and desktop files.
Rebuild your configuration. Yukon registers as a handler for HTML and HTTP(S).
It leaves your default browser unchanged.

## Runtime

- Run `yukon` to open the browser. The launcher selects Wayland in a Wayland
  session. Use `yukon --ozone-platform=x11` for X11 or XWayland after quitting Yukon.
- Chromium uses the unprivileged user namespace sandbox. The launcher refuses
  to start when it cannot set up a sandbox. No setuid helper is installed.
- GPUI requires a Vulkan driver. On NixOS enable `hardware.graphics.enable`
  and install the appropriate drivers for your GPU. VA-API support depends
  on the driver, codec and Chromium. Check the driver with `vainfo`.
- Run a Secret Service provider such as GNOME Keyring in your desktop session
  and unlock it before using the browser.
- Use `yukon-cli --help` or `yukon tabs`. Commands that control the browser
  require a running instance with CLI control enabled. Use `yukon plugins list`
  to inspect plugins. Plugins that ship their own native binaries may need
  separate Nix packaging.

## Updates and checks

Nix installs the browser and CLI together. The default and `#yukon` outputs
use the [stable pin](stable.json). The `#nightly` output uses the
[nightly pin](nightly.json). The channel in Settings controls update notifications
when an update feed is configured. To change the installed
channel, change the Nix output and restart Yukon after rebuilding.

- For NixOS or Home Manager, run `nix flake update yukon` in your configuration
  directory, using your input name if it differs. Rebuild your configuration.
  To roll back, revert the lock change and rebuild.
- If you use `nix run`, quit Yukon and run `nix run --refresh github:SomeMedic/Yukon`
  for Stable or `nix run --refresh github:SomeMedic/Yukon#nightly` for Nightly.

For maintainers of a configured release pipeline, the post-publish command
`.agents/skills/release/scripts/site-version.mjs <version>` updates
the matching channel's pin from the SHA-256 of the published Linux x64 and ARM64
tarballs. A release without the x64 tarball leaves the pin unchanged, and one without
the ARM64 tarball leaves ARM64 on the version it had. Commit the pin with
the site update. Run `nix flake check` to build both channels for the machine it runs on, then launch with
a fresh profile to check the native UI:

```sh
profile=$(mktemp -d)
YUKON_DATA_DIR="$profile" nix run . -- --user-data-dir="$profile/Chromium"
```
