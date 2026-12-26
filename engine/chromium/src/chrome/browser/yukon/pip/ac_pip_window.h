// Copyright 2026 Yukon. Apache-2.0.

#ifndef CHROME_BROWSER_YUKON_PIP_AC_PIP_WINDOW_H_
#define CHROME_BROWSER_YUKON_PIP_AC_PIP_WINDOW_H_

#include <memory>
#include <optional>

#include "base/memory/raw_ptr.h"
#include "base/time/time.h"
#include "base/timer/timer.h"
#include "build/build_config.h"
#include "chrome/browser/ui/views/overlay/video_overlay_window_views.h"

#if BUILDFLAG(IS_MAC)
#include "chrome/browser/yukon/pip/ac_pip_glass_layout.h"
#endif

extern bool g_yukon_pip_close_pauses_video;

class YukonProgressBar;
#if BUILDFLAG(IS_MAC)
class YukonPipGlass;
#endif

namespace content {
class VideoPictureInPictureWindowController;
}

class YukonVideoOverlayWindow : public VideoOverlayWindowViews {
 public:
  explicit YukonVideoOverlayWindow(
      content::VideoPictureInPictureWindowController* controller);
  YukonVideoOverlayWindow(const YukonVideoOverlayWindow&) = delete;
  YukonVideoOverlayWindow& operator=(const YukonVideoOverlayWindow&) =
      delete;
  ~YukonVideoOverlayWindow() override;

  void ShowInactive() override;
  void SetForcedTucking(bool tuck) override;
  void Hide() override;
  bool CanHandleInput() const override;
  void OnKeyEvent(ui::KeyEvent* event) override;
  void OnMouseEvent(ui::MouseEvent* event) override;
  void OnGestureEvent(ui::GestureEvent* event) override;
  void OnScrollEvent(ui::ScrollEvent* event) override;
  void SetMediaPosition(const media_session::MediaPosition& position) override;
  void SetPlaybackState(PlaybackState playback_state) override;
  void UpdateNaturalSize(const gfx::Size& natural_size) override;
  void OnNativeWidgetMove() override;
  void OnNativeWidgetDestroyed() override;
  void OnNativeWidgetSizeChanged(const gfx::Size& new_size) override;
  void OnUpdateControlsBounds() override;
  void UpdateControlsVisibility(bool is_visible, bool should_animate) override;
  gfx::Rect GetProgressViewBounds() override;
  void FitVideo();

 private:
  gfx::Rect GetWorkAreaForWindow() const override;
  gfx::Rect CalculateAndUpdateWindowBounds() override;
  void SetUpViews() override;

  void OnCloseButtonPressed();
  void HideIdleControlsUnlessPointerOnControl();
  void MaybeSaveBounds();
  void SavePendingBounds();
  void FinishHide();
  void PushGlassState();

  raw_ptr<YukonProgressBar> ac_progress_bar_ = nullptr;
  base::TimeDelta ac_hide_fade_;
  base::OneShotTimer ac_hide_timer_;
  std::optional<gfx::Rect> ac_pending_bounds_;
  std::optional<gfx::Rect> ac_opening_work_area_;
  base::OneShotTimer ac_save_bounds_timer_;
#if BUILDFLAG(IS_MAC)
  std::unique_ptr<YukonPipGlass> ac_glass_;
  yukon_pip_glass::Layout ac_glass_layout_;
  bool ac_controls_shown_ = false;
  bool ac_controls_animate_ = false;
#endif
};

std::unique_ptr<VideoOverlayWindowViews> NewYukonVideoOverlayWindow(
    content::VideoPictureInPictureWindowController* controller);

#endif
