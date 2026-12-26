#ifndef YUKON_CORE_AC_NAVIGATION_HOLD_H_
#define YUKON_CORE_AC_NAVIGATION_HOLD_H_

#include <string>

class Profile;

namespace content {
class NavigationThrottleRegistry;
}

namespace yukoncore {

bool HoldNavigationsForRulesets(Profile* profile, const std::string& extension_id, bool renew);

void ReleaseNavigationHold(Profile* profile, const std::string& reason);

void ReleaseNavigationHoldReady(Profile* profile);

void MaybeAddNavigationHoldThrottle(content::NavigationThrottleRegistry& registry);

}

#endif
