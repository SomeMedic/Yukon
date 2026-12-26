#ifndef YUKON_CORE_AC_PAGE_SCRIPT_H_
#define YUKON_CORE_AC_PAGE_SCRIPT_H_

#include <string>

namespace content {
class RenderProcessHost;
}

namespace yukoncore {

void SetPageScript(const std::string& script);
const std::string& GetPageScript();
void SendPageScript(content::RenderProcessHost* host);

}

#endif
