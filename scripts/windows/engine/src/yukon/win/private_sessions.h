#ifndef YUKON_WIN_PRIVATE_SESSIONS_H_
#define YUKON_WIN_PRIVATE_SESSIONS_H_

#include "yukon/desktop/ac_desktop_profile_ops.h"

namespace yukon_win {

class PrivateSessions {
 public:
  static yukon::desktop::DesktopPrivateSessions* Get();
  static bool IsPrivateName(std::string_view name);
};

}

#endif
