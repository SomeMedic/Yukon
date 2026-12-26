#ifndef YUKON_LINUX_AC_LINUX_KEPT_AWAKE_H_
#define YUKON_LINUX_AC_LINUX_KEPT_AWAKE_H_

#include <vector>

#include "yukon/linux/ac_linux_tab_sleep.h"

namespace yukoncore {

LinuxTabKeptAwake LinuxTabKeptAwakeNow(content::WebContents* contents);
std::vector<int> LinuxTabKeptAwakeCodesNow(content::WebContents* contents);

}

#endif
