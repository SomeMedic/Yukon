// Copyright 2026 Yukon. Apache-2.0.

#ifndef YUKON_CORE_AC_TAB_DIAGNOSTICS_H_
#define YUKON_CORE_AC_TAB_DIAGNOSTICS_H_

#include <string>

class GURL;

namespace content {
class WebContents;
}

namespace yukoncore {

void WatchTabDiagnostics(content::WebContents* contents);

std::string DiagnosticsUrl(const GURL& url);

}

#endif
