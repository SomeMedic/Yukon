#ifndef YUKON_LINUX_AC_LINUX_DESKTOP_PLATFORM_H_
#define YUKON_LINUX_AC_LINUX_DESKTOP_PLATFORM_H_

#include <optional>
#include <string_view>

#include "yukon/desktop/ac_desktop_platform.h"

namespace yukon::linux_desktop_platform {

inline constexpr std::string_view kDefaultBrowserCalls[] = {"YukonSystem.isDefaultBrowser",
                                                            "YukonSystem.setAsDefaultBrowser"};
inline constexpr std::string_view kLoginItemCalls[] = {"YukonSystem.launchAtLoginStatus", "YukonSystem.setLaunchAtLogin"};
inline constexpr std::string_view kOpenExternalCalls[] = {"YukonApp.openExternalURL"};

std::optional<desktop::PlatformCapability> CapabilityForMethod(std::string_view method);

}

#endif
