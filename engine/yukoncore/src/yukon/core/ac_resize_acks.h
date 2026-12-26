// Copyright 2026 Yukon. Apache-2.0.

#ifndef YUKON_CORE_AC_RESIZE_ACKS_H_
#define YUKON_CORE_AC_RESIZE_ACKS_H_

#include "base/functional/callback.h"
#include "base/time/time.h"

namespace content {
class WebContents;
}

namespace yukoncore {

using ResizeAcked = base::RepeatingCallback<void(base::TimeDelta)>;

void WatchResizeAcks(content::WebContents* contents, ResizeAcked acked);

}

#endif
