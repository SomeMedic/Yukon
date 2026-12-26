{
  release,
  lib,
  stdenvNoCC,
  stdenv,
  fetchurl,
  writeShellScript,
  autoPatchelfHook,
  wrapGAppsHook3,
  desktop-file-utils,
  alsa-lib,
  at-spi2-core,
  cairo,
  coreutils,
  cups,
  dbus,
  expat,
  fontconfig,
  glib,
  gnugrep,
  gsettings-desktop-schemas,
  gtk3,
  gtk4,
  libdrm,
  libgbm,
  libglvnd,
  libpulseaudio,
  libsecret,
  libva,
  libx11,
  libxcb,
  libxcomposite,
  libxdamage,
  libxext,
  libxfixes,
  libxkbcommon,
  libxrandr,
  nspr,
  nss,
  pango,
  pipewire,
  qt6,
  systemdLibs,
  vulkan-loader,
  xdg-utils,
}:
let
  cpu = if stdenvNoCC.hostPlatform.isAarch64 then "arm64" else "x64";
in
stdenvNoCC.mkDerivation (finalAttrs: {
  pname = "yukon";
  inherit (release) version;

  src = fetchurl {
    url = "https://github.com/SomeMedic/Yukon/releases/download/v${finalAttrs.version}/Yukon-${finalAttrs.version}-linux-${cpu}.tar.xz";
    inherit (release) hash;
  };

  nativeBuildInputs = [
    autoPatchelfHook
    wrapGAppsHook3
    qt6.wrapQtAppsHook
    desktop-file-utils
  ];

  buildInputs = [
    alsa-lib
    at-spi2-core
    cairo
    cups
    dbus
    expat
    glib
    gsettings-desktop-schemas
    gtk3
    libgbm
    libx11
    libxcb
    libxcomposite
    libxdamage
    libxext
    libxfixes
    libxkbcommon
    libxrandr
    nspr
    nss
    pango
    qt6.qtbase
    qt6.qtwayland
    stdenv.cc.cc.lib
    systemdLibs
  ];

  runtimeDependencies = map lib.getLib [
    fontconfig
    gtk3
    gtk4
    libdrm
    libglvnd
    libpulseaudio
    libsecret
    libva
    pipewire
  ];

  appendRunpaths = [ "${lib.getLib vulkan-loader}/lib" ];

  dontStrip = true;
  dontAutoPatchelf = true;
  dontWrapGApps = true;
  dontWrapQtApps = true;

  installPhase = ''
    runHook preInstall
    mkdir -p "$out/bin" "$out/share" "$out/lib/yukon-cli/current"
    cp -r share/{applications,icons} "$out/share/"
    cp -r lib/yukon "$out/lib/"
    cd "$out/lib/yukon"
    tar -xzf cli/yukon-cli-${finalAttrs.version}-linux-${cpu}.tar.gz \
      --strip-components=1 -C "$out/lib/yukon-cli/current"
    ln -s "$out/lib/yukon-cli/current/bin/yukon" "$out/bin/yukon-cli"
    rm -r cli chrome-sandbox libqt5_shim.so yukon-update-verify
    ln -sf ${writeShellScript "yukon-update" ''
      [ "$#" -eq 1 ] && [ "$1" = kind ] || exit 1
      echo managed
    ''} yukon-update
    echo nix > package-manager
    ln -sfn ${lib.getLib vulkan-loader}/lib/libvulkan.so.1 libvulkan.so.1
    substituteInPlace "$out"/share/applications/*.desktop \
      --replace-fail "Exec=yukon " "Exec=$out/bin/yukon "
    runHook postInstall
  '';

  postFixup = ''
    (
      unset runtimeDependencies appendRunpaths
      autoPatchelf "$out/lib/yukon-cli"
    )
    autoPatchelf "$out/lib/yukon"
    makeQtWrapper "$out/lib/yukon/yukon-launch" "$out/bin/yukon" \
      "''${gappsWrapperArgs[@]}" \
      --set-default YUKON_CLI_HOME "$out/lib/yukon-cli" \
      --prefix PATH : "${
        lib.makeBinPath [
          coreutils
          gnugrep
          xdg-utils
        ]
      }"
  '';

  doInstallCheck = true;
  installCheckPhase = ''
    runHook preInstallCheck
    "$out/lib/yukon/yukon" --version
    "$out/bin/yukon" --json --version
    "$out/bin/yukon-cli" --version
    desktop-file-validate "$out"/share/applications/*.desktop
    test "$(cat "$out/lib/yukon/VERSION")" = "${finalAttrs.version}"
    test "$(env -i "$out/lib/yukon/yukon-update" kind)" = managed
    test "$(cat "$out/lib/yukon/package-manager")" = nix
    if "$out/lib/yukon/yukon-update" install "$TMPDIR"; then exit 1; fi
    test -s "$out/lib/yukon/Resources/Extensions/ublock/manifest.json"
    test -s "$out/share/icons/hicolor/256x256/apps/yukon.png"
    runHook postInstallCheck
  '';

  meta = {
    description = "Chromium browser with a native sidebar, spaces and command line tools";
    homepage = "https://yukon.invalid";
    license = lib.licenses.gpl3Only;
    mainProgram = "yukon";
    platforms = [
      "x86_64-linux"
      "aarch64-linux"
    ];
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
  };
})
