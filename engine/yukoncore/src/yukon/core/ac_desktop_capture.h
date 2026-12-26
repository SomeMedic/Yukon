// Copyright 2026 Yukon. Apache-2.0.

#ifndef YUKON_CORE_AC_DESKTOP_CAPTURE_H_
#define YUKON_CORE_AC_DESKTOP_CAPTURE_H_

#include <string>

#include "base/functional/callback_forward.h"
#include "content/public/browser/media_stream_request.h"

namespace content {
class WebContents;
}

namespace yukoncore {

void AllowDesktopCapture(content::WebContents* contents,
                         const std::string& source,
                         const std::string& frame_id,
                         const std::string& origin,
                         const std::string& audio);

bool IsDesktopCaptureSystemAudioSupported();
bool IsDesktopCaptureApplicationAudioSupported();

bool IsNativeDisplayPickerAvailable();
void PickNativeDisplaySource(bool window, base::OnceCallback<void(std::string)> done);
void CloseNativeDisplaySource(const std::string& source);

void ApplyDesktopCaptureGrant(content::WebContents* contents,
                              content::MediaStreamRequest& request);

void SetPagesPickDisplayMedia(bool pages_pick);
bool PagesPickDisplayMedia();
bool AnswerNativeDisplayCapture(content::WebContents* contents,
                                const content::MediaStreamRequest& request,
                                content::MediaResponseCallback* callback);

}

#endif
