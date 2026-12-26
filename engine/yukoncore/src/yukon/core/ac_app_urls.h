#ifndef YUKON_CORE_AC_APP_URLS_H_
#define YUKON_CORE_AC_APP_URLS_H_

class GURL;

namespace content {
class NavigationThrottleRegistry;
class WebContents;
}

namespace yukoncore {

void AddAppSchemeThrottle(content::NavigationThrottleRegistry& registry);
bool InterceptAppURL(content::WebContents* source,
                     const GURL& url,
                     bool user_gesture);

}

#endif
