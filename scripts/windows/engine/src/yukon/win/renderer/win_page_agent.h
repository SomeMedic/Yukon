#ifndef YUKON_WIN_RENDERER_WIN_PAGE_AGENT_H_
#define YUKON_WIN_RENDERER_WIN_PAGE_AGENT_H_

namespace content {
class RenderFrame;
}

namespace yukon_win {

void CreateWinPageAgent(content::RenderFrame* frame);
void RunWinPageAgentAtDocumentStart(content::RenderFrame* frame);

}

#endif
