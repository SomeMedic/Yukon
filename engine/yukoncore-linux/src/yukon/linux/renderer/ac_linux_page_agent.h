#ifndef YUKON_LINUX_RENDERER_AC_LINUX_PAGE_AGENT_H_
#define YUKON_LINUX_RENDERER_AC_LINUX_PAGE_AGENT_H_

namespace content {
class RenderFrame;
}

namespace yukon {

void CreateLinuxPageAgent(content::RenderFrame* frame);
void RunLinuxPageAgentAtDocumentStart(content::RenderFrame* frame);

}

#endif
