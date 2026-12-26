// Copyright 2026 Yukon. Apache-2.0.

#ifndef CHROME_BROWSER_YUKON_PIP_AC_PIP_CONTROLS_H_
#define CHROME_BROWSER_YUKON_PIP_AC_PIP_CONTROLS_H_

#include <optional>
#include <utility>
#include <vector>

#include "base/functional/callback.h"
#include "base/memory/raw_ptr.h"
#include "base/timer/timer.h"
#include "build/build_config.h"
#include "chrome/browser/ui/views/overlay/back_to_tab_button.h"
#include "chrome/browser/ui/views/overlay/close_image_button.h"
#include "chrome/browser/ui/views/overlay/overlay_controls_fade_animation.h"
#include "chrome/browser/ui/views/overlay/playback_image_button.h"
#include "chrome/browser/ui/views/overlay/video_overlay_window_views.h"
#include "services/media_session/public/cpp/media_position.h"
#include "ui/base/metadata/metadata_header_macros.h"
#include "ui/views/view.h"

#if BUILDFLAG(IS_MAC)
#include "chrome/browser/ui/views/overlay/simple_overlay_window_image_button.h"
#endif

namespace gfx {
class Canvas;
}

inline constexpr int kYukonPipButtonMargin = 12;
inline constexpr int kYukonPipButtonSize = 28;

class YukonBackToTabButton : public OverlayWindowBackToTabButton {
  METADATA_HEADER(YukonBackToTabButton, OverlayWindowBackToTabButton)

 public:
  explicit YukonBackToTabButton(PressedCallback callback);
  YukonBackToTabButton(const YukonBackToTabButton&) = delete;
  YukonBackToTabButton& operator=(const YukonBackToTabButton&) = delete;
  ~YukonBackToTabButton() override;

  void Place(const gfx::Size& window_size);

 protected:
  void OnPaintBackground(gfx::Canvas* canvas) override;
  void PaintButtonContents(gfx::Canvas* canvas) override;
};

class YukonCloseButton : public CloseImageButton {
  METADATA_HEADER(YukonCloseButton, CloseImageButton)

 public:
  static constexpr int kWidth = 29;

  explicit YukonCloseButton(PressedCallback callback);
  YukonCloseButton(const YukonCloseButton&) = delete;
  YukonCloseButton& operator=(const YukonCloseButton&) = delete;
  ~YukonCloseButton() override;

  void Place(const gfx::Size& window_size);

 protected:
  void OnPaintBackground(gfx::Canvas* canvas) override;
  void PaintButtonContents(gfx::Canvas* canvas) override;
};

class YukonPlaybackButton : public PlaybackImageButton {
  METADATA_HEADER(YukonPlaybackButton, PlaybackImageButton)

 public:
  explicit YukonPlaybackButton(PressedCallback callback);
  YukonPlaybackButton(const YukonPlaybackButton&) = delete;
  YukonPlaybackButton& operator=(const YukonPlaybackButton&) = delete;
  ~YukonPlaybackButton() override;

  VideoOverlayWindowViews::PlaybackState playback_state() const {
    return playback_state_;
  }

 protected:
  void OnPaintBackground(gfx::Canvas* canvas) override;
  void PaintButtonContents(gfx::Canvas* canvas) override;
};

#if BUILDFLAG(IS_MAC)
class YukonSeekButton : public SimpleOverlayWindowImageButton {
  METADATA_HEADER(YukonSeekButton, SimpleOverlayWindowImageButton)

 public:
  using SimpleOverlayWindowImageButton::SimpleOverlayWindowImageButton;

  bool HandleAccessibleAction(const ui::AXActionData& action_data) override;
};
#endif

class YukonProgressBar : public views::View {
  METADATA_HEADER(YukonProgressBar, views::View)

 public:
  static constexpr int kSlopX = 4;
  static constexpr int kSlopY = 6;
  static constexpr float kBarHeight = 5;

  explicit YukonProgressBar(base::RepeatingCallback<void(double)> seek);
  YukonProgressBar(const YukonProgressBar&) = delete;
  YukonProgressBar& operator=(const YukonProgressBar&) = delete;
  ~YukonProgressBar() override;

  void SetMediaPosition(const media_session::MediaPosition& position);
  void SetChangedCallback(base::RepeatingClosure changed);
  void SetTrack(float left, float right);
  bool dragging() const { return dragging_; }
  std::optional<double> drag_fraction() const { return drag_fraction_; }

  void Place(const gfx::Size& window_size);

  void OnPaint(gfx::Canvas* canvas) override;
  bool OnMousePressed(const ui::MouseEvent& event) override;
  bool OnMouseDragged(const ui::MouseEvent& event) override;
  void OnMouseReleased(const ui::MouseEvent& event) override;
  void OnMouseCaptureLost() override;
  ui::Cursor GetCursor(const ui::MouseEvent& event) override;

 private:
  double FractionAt(int x) const;
  void RepaintIfDrawn();
  void Changed();

  base::RepeatingCallback<void(double)> seek_;
  base::RepeatingClosure changed_;
  std::optional<std::pair<float, float>> track_;
  media_session::MediaPosition position_;
  std::optional<double> drag_fraction_;
  bool dragging_ = false;
  base::RepeatingTimer timer_;
};

class YukonControlsFadeAnimation : public OverlayControlsFadeAnimation {
 public:
  YukonControlsFadeAnimation(
      const std::vector<raw_ptr<views::View>>& controls,
      Type type);
  YukonControlsFadeAnimation(const YukonControlsFadeAnimation&) =
      delete;
  YukonControlsFadeAnimation& operator=(
      const YukonControlsFadeAnimation&) = delete;
  ~YukonControlsFadeAnimation() override;

  void AnimateToState(double state) override;
};

#endif
