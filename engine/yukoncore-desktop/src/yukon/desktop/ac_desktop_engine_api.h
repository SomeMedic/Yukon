#ifndef YUKON_DESKTOP_AC_DESKTOP_ENGINE_API_H_
#define YUKON_DESKTOP_AC_DESKTOP_ENGINE_API_H_

#include <optional>
#include <string>
#include <string_view>

#include "base/functional/callback.h"
#include "base/values.h"
#include "chrome/browser/yukon/ac_sensitive_args.h"

class Profile;

namespace input {
struct NativeWebKeyboardEvent;
}

namespace yukon::desktop {

using EngineServiceCall = base::OnceCallback<void(
    std::string_view,
    const std::string&,
    const std::string&)>;
using EngineServiceError = base::OnceCallback<void(std::string_view)>;

base::DictValue KeyEventDict(const input::NativeWebKeyboardEvent& event,
                             const char* kind);
std::string SerializeJson(base::ValueView value);
base::DictValue OkDict();
base::DictValue ErrorDict(std::string_view message);
std::string StringArg(const base::DictValue& args, std::string_view key);
std::optional<int> OptionalIntArg(const base::DictValue& args,
                                  std::string_view key);
void RunEngineServiceCall(std::string_view name,
                          bool off_the_record,
                          yukon::Secret args,
                          Profile* profile,
                          EngineServiceCall call,
                          EngineServiceError error);

}

#endif
