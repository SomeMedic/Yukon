#ifndef YUKON_LINUX_AC_LINUX_CONFIG_H_
#define YUKON_LINUX_AC_LINUX_CONFIG_H_

#include <string>
#include <string_view>

#include "yukon/linux/ac_linux_automation.h"
#include "base/files/file_path.h"
#include "base/functional/callback.h"
#include "base/values.h"

namespace yukoncore {

inline constexpr const char* kLinuxConfigCapabilities[] = {"YukonConfig.readFile", "YukonConfig.watch",
                                                           "YukonConfig.writeSchemas"};

void InitLinuxConfig(LinuxModuleSink sink);
bool LinuxConfigInvokes(std::string_view method);
void LinuxConfigInvoke(const std::string& caller, const base::FilePath& user_data_directory, std::string_view method,
                       const base::ListValue& args, base::OnceCallback<void(bool, base::Value)> done);
void LinuxConfigCallerGone(const std::string& caller);

}

#endif
