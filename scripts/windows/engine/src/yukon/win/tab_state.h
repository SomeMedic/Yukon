#ifndef YUKON_WIN_TAB_STATE_H_
#define YUKON_WIN_TAB_STATE_H_

#include <string>

#include "yukon/desktop/ac_desktop_tab_observer.h"

namespace content {
class WebContents;
}

namespace yukon_win {

using TabState = yukon::desktop::DesktopTabObserver;

TabState* BindTab(content::WebContents* contents, std::string key);

}

#endif
