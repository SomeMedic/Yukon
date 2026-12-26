// Copyright 2026 Yukon. Apache-2.0.

#include "chrome/browser/yukon/pip/ac_pip_controls.h"

#include <algorithm>
#include <utility>

#include "base/functional/bind.h"
#include "cc/paint/paint_flags.h"
#include "chrome/browser/ui/views/overlay/video_overlay_window_views.h"
#include "third_party/skia/include/core/SkPath.h"
#include "third_party/skia/include/core/SkPathBuilder.h"
#include "ui/base/cursor/cursor.h"
#include "ui/base/cursor/mojom/cursor_type.mojom-shared.h"
#include "ui/base/metadata/metadata_impl_macros.h"
#include "ui/base/models/image_model.h"
#include "ui/events/event.h"
#include "ui/gfx/animation/tween.h"
#include "ui/gfx/canvas.h"
#include "ui/gfx/geometry/point_f.h"
#include "ui/gfx/geometry/rect_f.h"
#include "ui/views/animation/ink_drop.h"

#if BUILDFLAG(IS_MAC)
#include "ui/accessibility/ax_action_data.h"
#include "ui/accessibility/ax_enums.mojom.h"
#include "ui/views/controls/button/button_controller.h"
#endif

namespace {

void PaintCornerButtonBackground(const views::Button& button,
                                 gfx::Canvas* canvas) {
  const bool active = button.GetState() == views::Button::STATE_HOVERED ||
                      button.GetState() == views::Button::STATE_PRESSED;
  cc::PaintFlags flags;
  flags.setAntiAlias(true);
  flags.setColor(SkColorSetA(SK_ColorWHITE, active ? 0x21 : 0x17));
  canvas->DrawRoundRect(gfx::RectF(button.GetLocalBounds()), 6, flags);
}

cc::PaintFlags GlyphFlags() {
  cc::PaintFlags flags;
  flags.setAntiAlias(true);
  flags.setColor(SK_ColorWHITE);
  flags.setStyle(cc::PaintFlags::kStroke_Style);
  flags.setStrokeWidth(1);
  return flags;
}

void TurnOffInkDrop(views::Button* button) {
  views::InkDrop::Get(button)->SetMode(views::InkDropHost::InkDropMode::OFF);
}

}

YukonBackToTabButton::YukonBackToTabButton(PressedCallback callback)
    : OverlayWindowBackToTabButton(std::move(callback)) {
  SetSize(gfx::Size(kYukonPipButtonSize, kYukonPipButtonSize));
  TurnOffInkDrop(this);
}

YukonBackToTabButton::~YukonBackToTabButton() = default;

void YukonBackToTabButton::Place(const gfx::Size& window_size) {
  views::View::SetPosition(
      gfx::Point(kYukonPipButtonMargin, kYukonPipButtonMargin));
}

void YukonBackToTabButton::OnPaintBackground(gfx::Canvas* canvas) {
  PaintCornerButtonBackground(*this, canvas);
}

void YukonBackToTabButton::PaintButtonContents(gfx::Canvas* canvas) {
  const cc::PaintFlags flags = GlyphFlags();
  const gfx::PointF corner(11, 11);
  canvas->DrawLine(gfx::PointF(10.5f, 11), gfx::PointF(18.3f, 11), flags);
  canvas->DrawLine(gfx::PointF(11, 10.5f), gfx::PointF(11, 18.3f), flags);
  canvas->DrawLine(corner, gfx::PointF(18.3f, 18.3f), flags);
}

BEGIN_METADATA(YukonBackToTabButton)
END_METADATA

YukonCloseButton::YukonCloseButton(PressedCallback callback)
    : CloseImageButton(std::move(callback)) {
  SetSize(gfx::Size(kWidth, kYukonPipButtonSize));
  TurnOffInkDrop(this);
}

YukonCloseButton::~YukonCloseButton() = default;

void YukonCloseButton::Place(const gfx::Size& window_size) {
  views::View::SetPosition(
      gfx::Point(window_size.width() - kWidth - kYukonPipButtonMargin,
                 kYukonPipButtonMargin));
}

void YukonCloseButton::OnPaintBackground(gfx::Canvas* canvas) {
  PaintCornerButtonBackground(*this, canvas);
}

void YukonCloseButton::PaintButtonContents(gfx::Canvas* canvas) {
  const cc::PaintFlags flags = GlyphFlags();
  canvas->DrawLine(gfx::PointF(9.85f, 9.85f), gfx::PointF(18.65f, 18.65f),
                   flags);
  canvas->DrawLine(gfx::PointF(18.65f, 9.85f), gfx::PointF(9.85f, 18.65f),
                   flags);
}

BEGIN_METADATA(YukonCloseButton)
END_METADATA

YukonPlaybackButton::YukonPlaybackButton(PressedCallback callback)
    : PlaybackImageButton(std::move(callback)) {
  TurnOffInkDrop(this);
  const ui::VectorIconModel replay = replay_image_.GetVectorIcon();
  replay_image_ = ui::ImageModel::FromVectorIcon(*replay.vector_icon(),
                                                 replay.color(), 36);
  UpdateImageAndText();
}

YukonPlaybackButton::~YukonPlaybackButton() = default;

void YukonPlaybackButton::OnPaintBackground(gfx::Canvas* canvas) {}

void YukonPlaybackButton::PaintButtonContents(gfx::Canvas* canvas) {
  if (playback_state_ == VideoOverlayWindowViews::kEndOfVideo) {
    views::ImageButton::PaintButtonContents(canvas);
    return;
  }
  cc::PaintFlags flags;
  flags.setAntiAlias(true);
  flags.setColor(SK_ColorWHITE);
  const gfx::PointF center = gfx::RectF(GetLocalBounds()).CenterPoint();
  if (playback_state_ == VideoOverlayWindowViews::kPlaying) {
    for (float x : {center.x() - 12, center.x() + 5}) {
      canvas->DrawRoundRect(gfx::RectF(x, center.y() - 21, 7, 42), 3.5f,
                            flags);
    }
    return;
  }
  const float left = center.x() - 12, top = center.y() - 18.5f;
  const SkPath triangle = SkPathBuilder()
                              .moveTo(left, top)
                              .lineTo(left + 31, center.y())
                              .lineTo(left, top + 37)
                              .close()
                              .detach();
  canvas->DrawPath(triangle, flags);
  flags.setStyle(cc::PaintFlags::kStroke_Style);
  flags.setStrokeWidth(5);
  flags.setStrokeJoin(cc::PaintFlags::kRound_Join);
  canvas->DrawPath(triangle, flags);
}

BEGIN_METADATA(YukonPlaybackButton)
END_METADATA

#if BUILDFLAG(IS_MAC)
bool YukonSeekButton::HandleAccessibleAction(
    const ui::AXActionData& action_data) {
  if (action_data.action != ax::mojom::Action::kDoDefault) {
    return SimpleOverlayWindowImageButton::HandleAccessibleAction(action_data);
  }
  if (!IsDrawn() || !GetEnabledInViewsSubtree() ||
      !GetCanProcessEventsWithinSubtree()) {
    return false;
  }
  button_controller()->NotifyClick();
  return true;
}

BEGIN_METADATA(YukonSeekButton)
END_METADATA
#endif

YukonProgressBar::YukonProgressBar(
    base::RepeatingCallback<void(double)> seek)
    : seek_(std::move(seek)) {}

YukonProgressBar::~YukonProgressBar() = default;

void YukonProgressBar::SetMediaPosition(
    const media_session::MediaPosition& position) {
  position_ = position;
  if (!dragging_) {
    drag_fraction_.reset();
  }
  SchedulePaint();
  if (position_.playback_rate() == 0 || position_.duration().is_zero()) {
    timer_.Stop();
  } else if (!timer_.IsRunning()) {
    timer_.Start(FROM_HERE, base::Milliseconds(100),
                 base::BindRepeating(&YukonProgressBar::RepaintIfDrawn,
                                     base::Unretained(this)));
  }
}

void YukonProgressBar::SetChangedCallback(base::RepeatingClosure changed) {
  changed_ = std::move(changed);
}

void YukonProgressBar::SetTrack(float left, float right) {
  track_ = std::make_pair(left, right);
}

void YukonProgressBar::Place(const gfx::Size& window_size) {
  constexpr int kBottomMargin = 9;
  constexpr int kInset = kYukonPipButtonMargin - kSlopX;
  constexpr int kHeight = static_cast<int>(kBarHeight);
  SetBoundsRect({kInset, window_size.height() - kBottomMargin - kHeight - kSlopY,
                 std::max(0, window_size.width() - 2 * kInset),
                 kHeight + 2 * kSlopY});
}

void YukonProgressBar::RepaintIfDrawn() {
  if (IsDrawn()) {
    SchedulePaint();
  }
}

void YukonProgressBar::OnPaint(gfx::Canvas* canvas) {
  const base::TimeDelta duration = position_.duration();
  if (!duration.is_positive() || duration.is_max()) {
    return;
  }
  const gfx::RectF track(kSlopX, kSlopY, width() - 2 * kSlopX, kBarHeight);
  cc::PaintFlags flags;
  flags.setAntiAlias(true);
  flags.setColor(SkColorSetA(SK_ColorWHITE, 0x44));
  canvas->DrawRoundRect(track, kBarHeight / 2, flags);
  const double fraction = std::clamp(
      drag_fraction_.value_or(position_.GetPosition() / duration), 0.0, 1.0);
  if (fraction <= 0) {
    return;
  }
  gfx::RectF played = track;
  played.set_width(
      std::max(kBarHeight, static_cast<float>(track.width() * fraction)));
  flags.setColor(SK_ColorWHITE);
  canvas->DrawRoundRect(played, kBarHeight / 2, flags);
}

bool YukonProgressBar::OnMousePressed(const ui::MouseEvent& event) {
  if (!event.IsOnlyLeftMouseButton()) {
    return false;
  }
  dragging_ = true;
  drag_fraction_ = FractionAt(event.x());
  Changed();
  return true;
}

bool YukonProgressBar::OnMouseDragged(const ui::MouseEvent& event) {
  if (!dragging_) {
    return false;
  }
  drag_fraction_ = FractionAt(event.x());
  Changed();
  return true;
}

void YukonProgressBar::OnMouseReleased(const ui::MouseEvent& event) {
  if (!std::exchange(dragging_, false)) {
    return;
  }
  Changed();
  if (drag_fraction_) {
    seek_.Run(*drag_fraction_);
  }
}

void YukonProgressBar::OnMouseCaptureLost() {
  dragging_ = false;
  drag_fraction_.reset();
  Changed();
}

ui::Cursor YukonProgressBar::GetCursor(const ui::MouseEvent& event) {
#if BUILDFLAG(IS_MAC)
  const bool starting_drag = event.type() == ui::EventType::kMousePressed &&
                             event.IsOnlyLeftMouseButton();
  if (starting_drag ||
      (dragging_ && event.type() != ui::EventType::kMouseReleased)) {
    return ui::mojom::CursorType::kGrabbing;
  }
  return ui::mojom::CursorType::kGrab;
#else
  return ui::mojom::CursorType::kHand;
#endif
}

double YukonProgressBar::FractionAt(int x) const {
  const auto [left, right] = track_.value_or(
      std::pair<float, float>(kSlopX, width() - kSlopX));
  return std::clamp((x - left) / std::max(1.0, double{right} - left), 0.0,
                    1.0);
}

void YukonProgressBar::Changed() {
  SchedulePaint();
  if (changed_) {
    changed_.Run();
  }
}

BEGIN_METADATA(YukonProgressBar)
END_METADATA

YukonControlsFadeAnimation::YukonControlsFadeAnimation(
    const std::vector<raw_ptr<views::View>>& controls,
    Type type)
    : OverlayControlsFadeAnimation(controls, type) {
  SetDuration(base::Milliseconds(200));
}

YukonControlsFadeAnimation::~YukonControlsFadeAnimation() = default;

void YukonControlsFadeAnimation::AnimateToState(double state) {
  OverlayControlsFadeAnimation::AnimateToState(
      gfx::Tween::CalculateValue(gfx::Tween::EASE_IN_OUT, state));
}
