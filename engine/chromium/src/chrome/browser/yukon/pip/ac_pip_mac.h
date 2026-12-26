// Copyright 2026 Yukon. Apache-2.0.

#ifndef CHROME_BROWSER_YUKON_PIP_AC_PIP_MAC_H_
#define CHROME_BROWSER_YUKON_PIP_AC_PIP_MAC_H_

#include <optional>

#include "base/time/time.h"
#include "build/build_config.h"
#include "ui/gfx/geometry/rect.h"
#include "ui/gfx/native_ui_types.h"

namespace views {
class Widget;
}

std::optional<gfx::Rect> LoadYukonPictureInPictureBounds();
void SaveYukonPictureInPictureBounds(const gfx::Rect& bounds);

void FadeOutYukonPictureInPicture(gfx::NativeWindow window,
                                      base::TimeDelta duration);
void ResetYukonPictureInPictureFade(gfx::NativeWindow window);

#if BUILDFLAG(IS_LINUX)
void ResizeYukonPictureInPicture(views::Widget* widget);
#endif

#endif
