#include "yukon/win/private_sessions.h"

#include <utility>

#include "yukon/win/host.h"
#include "base/functional/bind.h"
#include "chrome/browser/profiles/profile.h"

namespace yukon_win {

yukon::desktop::DesktopPrivateSessions* PrivateSessions::Get() {
  static yukon::desktop::DesktopPrivateSessions* sessions = [] {
    auto* instance = yukon::desktop::DesktopPrivateSessions::Get();
    yukon::desktop::DesktopPrivateSessionHooks hooks;
    hooks.forget_profile = base::BindRepeating([](Profile* profile) {
      Host::Get()->ForgetProfile(profile);
    });
    hooks.close_browsers = base::BindRepeating([](Profile* profile) {
      Host::Get()->CloseBrowsersOf(profile);
    });
    instance->SetHooks(std::move(hooks));
    return instance;
  }();
  return sessions;
}

bool PrivateSessions::IsPrivateName(std::string_view name) {
  return yukon::desktop::DesktopPrivateSessions::IsPrivateName(name);
}

}
