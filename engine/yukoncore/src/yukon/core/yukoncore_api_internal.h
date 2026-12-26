#ifndef YUKON_CORE_YUKONCORE_API_INTERNAL_H_
#define YUKON_CORE_YUKONCORE_API_INTERNAL_H_

#import "yukon/core/public/YukonCore.h"

#include <string>

#include "base/functional/callback_forward.h"

class Profile;

namespace yukoncore {

extern id<YukonCoreEngineDelegate> __strong g_delegate;
extern YukonCoreEngine* __strong g_engine;

NSString* NS(const std::string& s);
NSString* NS(const std::u16string& s);

void WhenProfileGone(Profile* profile, base::OnceClosure done);

}

#endif
