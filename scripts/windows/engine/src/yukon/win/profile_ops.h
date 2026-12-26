#ifndef YUKON_WIN_PROFILE_OPS_H_
#define YUKON_WIN_PROFILE_OPS_H_

#include "yukon/win/api.h"
#include "base/values.h"

namespace yukon_win {

void RunProfileOp(base::DictValue args, Reply reply);

}

#endif
