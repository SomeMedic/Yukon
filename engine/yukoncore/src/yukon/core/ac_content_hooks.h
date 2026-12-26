#ifndef YUKON_CORE_AC_CONTENT_HOOKS_H_
#define YUKON_CORE_AC_CONTENT_HOOKS_H_

#include <stddef.h>

#include <memory>
#include <string>
#include <string_view>

#include "base/functional/callback_forward.h"
#include "extensions/common/extension_id.h"

class GURL;

namespace base {
class UnguessableToken;
}

namespace content {
class BrowserContext;
class DevToolsAgentHost;
class DevToolsAgentHostClient;
class DevToolsSocketFactory;
class RenderFrameHost;
class RenderWidgetHost;
class WebContents;

extern bool g_yukon_opacity_from_default_color;
extern int (*g_yukon_own_visible_capture_count)(WebContents* contents);

bool YukonHasAccessedInitialMainDocument(WebContents* contents);

bool YukonIsVisiblyCapturedByOthers(WebContents* contents);

bool YukonMainFrameHandlesEnterPictureInPicture(WebContents* contents);

DevToolsAgentHost* YukonDevToolsAgentHostForId(const std::string& id);

void YukonUpdateSubresourceLoaderFactories(WebContents* contents);

bool YukonIsCurrentDocument(RenderFrameHost* frame,
                            const base::UnguessableToken& document);
}

namespace gfx {
class Point;
class Rect;
class Size;
}

namespace crypto::apple {
class KeychainV2;
}

class SessionID;

namespace sessions {
class LiveTab;
}

namespace extensions {
struct WebRequestInfo;
namespace declarative_net_request {
struct RequestAction;
}
}

extern int g_yukon_disk_space_check_seconds;

enum YukonDragEnd {
  kYukonDragEndOwnerGone,
  kYukonDragEndDebuggerUnowned,
  kYukonDragEndNativeRefused,
  kYukonDragEndSourceGone,
  kYukonDragEndKinds,
};

extern int g_yukon_drags_ended[kYukonDragEndKinds];

extern bool g_yukon_auto_picture_in_picture_off;

extern bool g_yukon_pip_close_pauses_video;

extern bool g_yukon_pip_glass;

extern bool g_yukon_widevine_without_cdm;

extern bool (*g_yukon_safe_storage_key_may_be_created)();

extern void (*g_yukon_safe_storage_unreadable)(int status,
                                              base::OnceClosure retry);

extern crypto::apple::KeychainV2* (*g_yukon_test_keychain)();

extern bool g_yukon_lazy_storage_usage;

extern bool g_yukon_script_loader_ready_at_once;

extern bool g_yukon_scripts_wait_at_response;

extern bool g_yukon_bluetooth_poll_on_demand;

extern bool g_yukon_hybrid_scan_on_demand;

void YukonSetHybridUiShown(const void* model, bool shown);

extern bool (*g_yukon_restricted_component_extension)(
    const extensions::ExtensionId& extension_id);

extern content::WebContents* g_yukon_window_close_dialog;

extern void (*g_yukon_initial_main_document_accessed)(
    content::WebContents* contents);

extern bool (*g_yukon_live_tab_skips_restore)(sessions::LiveTab* live_tab,
                                              SessionID* source);

extern int (*g_yukon_permission_tab_shown)(content::WebContents*);

extern bool (*g_yukon_windowless_page_screen_rects)(
    content::RenderWidgetHost* host,
    const gfx::Size& view_size,
    gfx::Rect* window_frame_in_screen,
    gfx::Point* view_origin_in_window);

extern bool (*g_yukon_hidden_widget_takes_screen_rects)(
    content::RenderWidgetHost* widget);

extern void (*g_yukon_dnr_rule_matched)(
    content::BrowserContext* browser_context,
    int tab_id,
    const extensions::declarative_net_request::RequestAction& action,
    const extensions::WebRequestInfo& request);

extern void (*g_yukon_dnr_rulesets_in_force)(
    content::BrowserContext* browser_context,
    const extensions::ExtensionId& extension_id,
    bool all_loaded);

extern bool (*g_yukon_devtools_token_factory)(
    const content::DevToolsSocketFactory* factory);

extern bool (*g_yukon_devtools_token_accepts)(
    const content::DevToolsSocketFactory* factory,
    std::string_view token);

extern void (*g_yukon_devtools_token_server)(
    const content::DevToolsSocketFactory* factory,
    std::string_view browser_path,
    int port,
    size_t connections);

extern bool (*g_yukon_devtools_active_target)(
    const content::DevToolsSocketFactory* factory,
    std::string_view token,
    std::string* target_id);

class YukonDevToolsTokenClient {
 public:
  virtual ~YukonDevToolsTokenClient() = default;
  virtual bool FilterCommand(std::string& message, std::string* reply) = 0;
  virtual bool FilterEvent(std::string& message) = 0;
  virtual bool ShouldClose() const = 0;
  virtual bool MayAttachToURL(const GURL& url, bool is_webui) = 0;
  virtual bool MayAttachToRenderFrameHost(
      content::RenderFrameHost* render_frame_host) = 0;
};

extern std::unique_ptr<YukonDevToolsTokenClient> (*g_yukon_devtools_token_client)(
    const content::DevToolsSocketFactory* factory,
    std::string_view token,
    content::DevToolsAgentHostClient* client,
    content::DevToolsAgentHost* host,
    base::RepeatingClosure close);

extern bool (*g_yukon_devtools_may_attach)(
    content::DevToolsAgentHostClient* root_client,
    content::DevToolsAgentHost* host);

extern void (*g_yukon_devtools_session_attached)(
    content::DevToolsAgentHostClient* root_client,
    content::DevToolsAgentHost* host,
    const void* session);

extern void (*g_yukon_devtools_session_detached)(const void* session);

extern bool (*g_yukon_agent_allows_background_file_chooser)(
    content::WebContents* contents);

#endif
