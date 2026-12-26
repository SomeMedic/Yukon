#ifndef YUKON_LINUX_AC_LINUX_NAVIGATION_HOLD_H_
#define YUKON_LINUX_AC_LINUX_NAVIGATION_HOLD_H_

#include <string>

class Profile;

namespace yukon {

void InstallLinuxNavigationHold();
void HoldLinuxNavigations(Profile* profile);
void ReleaseLinuxNavigations(Profile* profile, const std::string& why);

}

#endif
