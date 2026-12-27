# Yukon new tab artwork

These seven original PNGs come from the `assets/` directory of the approved
`Yukon-Themes-Source.zip` archive. Each file keeps its source name and SHA-256
digest from the [Yukon 1.0 design manifest](../../../../spec/design-system/reference.json).

| Theme | Light | Dark |
| --- | --- | --- |
| Lagoon | `tide.png` | `twilight.png` |
| Carbon | `silk.png` | `ink.png` |
| Canoe | `paddle.png` | `nocturne.png` |

`mark.png` is the approved Yukon 08.2 mark. The application draws controls and
text at runtime and uses the active profile for bookmark and history entries.

## Motion

The six GIFs are full-frame loops derived from the PNGs above. The PNGs remain
the initial stills and the reduced-motion artwork. Each GIF repeats indefinitely
and uses a constant display time per frame. Keep the seam within the range of
normal adjacent-frame changes. Leave UI, labels, search and links out of the art.

| Theme | Light | Dark | Frames | Interval | Loop |
| --- | --- | --- | ---: | ---: | ---: |
| Lagoon | [tide](tide.gif) | [twilight](twilight.gif) | 64 | 80 ms | 5.12 s |
| Carbon | [silk](silk.gif) | [ink](ink.gif) | 96 | 60 ms | 5.76 s |
| Canoe | [paddle](paddle.gif) | [nocturne](nocturne.gif) | 108 | 60 ms | 6.48 s |

The desktop UI decodes one frame at a time. Local overrides live in the
application data directory under `Wallpapers/<name>.media`. The importer
checks the size and content, writes a private staging file, validates playback
and replaces only the selected scene. macOS decodes local MP4 video through
AVFoundation with audio and external media references excluded. Run
`cargo test -p yukon-ui --lib wallpaper::` to check the importer and playback.
