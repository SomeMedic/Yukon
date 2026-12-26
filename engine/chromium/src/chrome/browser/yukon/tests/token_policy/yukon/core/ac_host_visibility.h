#pragma once

namespace content {
class WebContents;
}

namespace yukoncore {
inline bool InAutomationWindow(content::WebContents*) { return false; }
}
