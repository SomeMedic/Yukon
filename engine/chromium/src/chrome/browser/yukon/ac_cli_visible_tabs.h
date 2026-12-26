// Copyright 2026 Yukon. Apache-2.0.

#ifndef CHROME_BROWSER_YUKON_AC_CLI_VISIBLE_TABS_H_
#define CHROME_BROWSER_YUKON_AC_CLI_VISIBLE_TABS_H_

#include "base/functional/callback_helpers.h"

namespace content {
class WebContents;
}

namespace yukon {

void InstallCliVisibleTabs();

base::ScopedClosureRunner KeepTabVisible(content::WebContents* contents);

}

#endif
