#ifndef YUKON_DESKTOP_AC_DESKTOP_CLIPBOARD_H_
#define YUKON_DESKTOP_AC_DESKTOP_CLIPBOARD_H_

#include "base/functional/callback.h"
#include "base/values.h"

namespace yukon::desktop {

using DesktopClipboardReply = base::OnceCallback<void(base::Value)>;

void ReadDesktopClipboardText(DesktopClipboardReply reply);
void WriteDesktopClipboardText(const base::DictValue& args,
                               DesktopClipboardReply reply);

}

#endif
