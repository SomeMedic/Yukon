// Copyright 2026 Yukon. Apache-2.0.

#ifndef CHROME_BROWSER_YUKON_PIP_AC_PIP_GLASS_MAC_H_
#define CHROME_BROWSER_YUKON_PIP_AC_PIP_GLASS_MAC_H_

#include <memory>
#include <optional>

#include "ui/gfx/native_ui_types.h"

extern bool g_yukon_pip_glass;

struct YukonPipGlassState {
  enum class Playback { kPlaying, kPaused, kEnded };

  float width = 0;
  float height = 0;
  bool shown = false;
  bool animate = true;
  bool centre_controls = true;
  bool play_pause = true;
  bool replay = true;
  bool forward = true;
  bool timeline = true;
  bool show_details = false;
  bool expand_track = false;
  bool live = false;
  Playback playback = Playback::kPaused;
  double position = 0;
  double duration = 0;
  double rate = 0;
  std::optional<double> scrub_fraction;
};

class YukonPipGlass {
 public:
  static std::unique_ptr<YukonPipGlass> Create(gfx::NativeWindow window);

  virtual ~YukonPipGlass() = default;

  virtual void Update(const YukonPipGlassState& state) = 0;
};

#endif
