#ifndef YUKON_CORE_YUKONCORE_TAB_INTERNAL_H_
#define YUKON_CORE_YUKONCORE_TAB_INTERNAL_H_

#import <AppKit/AppKit.h>

#import "yukon/core/public/YukonCore.h"
#include "base/memory/raw_ptr.h"

class SkBitmap;

namespace content {
class WebContents;
}

namespace yukoncore {
CGImageRef CreatePicture(const SkBitmap& bitmap);
}

@interface YukonCoreTab () {
  raw_ptr<content::WebContents> _contents;
  int _browserId;
}
@end

#endif
