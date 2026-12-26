# Yukon artwork

Use mark 08.2 across Lagoon, Carbon and Canoe. The [design guide](../../../spec/design-system/README.md) shows placement on desktop and phone in both appearances. The application tile and the in-window mark serve different roles.

[Design 08.2](source/Yukon-08-02.png) is the original transparent mountain and river mark. [App icon](source/app-icon.png) is the raster application tile. The [vector](source/app-icon.svg) provides the matching simplified silhouette for scalable artwork.

- Desktop icons and theme variants live in [the application resources](../../../crates/yukon-app/resources/).
- The [GPUI vector drawing](../../../crates/yukon-theme/src/winter_icon.rs) uses separate shapes for the snow, ridge and foreground.
- [iPhone](../../../apps/iphone/) and [Android](../../../apps/android/) have their own launch assets and native drawing paths.
- [Windows](../../../scripts/windows/engine/inputs/Yukon.ico) uses a multi-resolution icon.

Keep the central white channel open in small icons. Check the favicon, both theme backgrounds, the new tab page and the native launch screens together after a change.
