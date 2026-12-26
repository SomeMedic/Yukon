#pragma once
#include <string>

namespace content {
class DevToolsAgentHost;
class RenderFrameHost;
DevToolsAgentHost* YukonDevToolsAgentHostForId(const std::string& id);
}

class GURL;

namespace yukon {

class YukonDevToolsTokenClient {
 public:
  virtual ~YukonDevToolsTokenClient() = default;
  virtual bool FilterCommand(std::string& message, std::string* reply) = 0;
  virtual bool FilterEvent(std::string& message) = 0;
  virtual bool ShouldClose() const = 0;
  virtual bool MayAttachToURL(const GURL& url, bool is_webui) = 0;
  virtual bool MayAttachToRenderFrameHost(content::RenderFrameHost* frame) = 0;
};

}
