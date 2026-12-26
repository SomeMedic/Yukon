#ifndef YUKON_WIN_AC_CALLS_H_
#define YUKON_WIN_AC_CALLS_H_

#include <string_view>

#include "chrome/browser/yukon/public/ac_engine.h"

namespace yukon_win {

ac_engine_call_t FindEngineCall(std::string_view name);

}

#endif
