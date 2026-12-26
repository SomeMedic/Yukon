#ifndef YUKON_CORE_AC_HOOKS_H_
#define YUKON_CORE_AC_HOOKS_H_

#include <memory>
#include <optional>
#include <string>

#include "yukon/core/ac_content_hooks.h"
#include "base/containers/span.h"
#include "base/functional/callback_forward.h"
#include "base/functional/callback_helpers.h"
#include "base/memory/scoped_refptr.h"
#include "chrome/browser/file_system_access/file_system_access_permission_request_manager.h"
#include "chrome/browser/ui/extensions/extension_popup_types.h"
#include "components/permissions/permission_prompt.h"
#include "content/public/browser/media_stream_request.h"
#include "extensions/browser/extension_install_prompt_client.h"
#include "third_party/blink/public/mojom/choosers/file_chooser.mojom-forward.h"
#include "ui/base/resource/resource_bundle.h"

class Browser;
class BrowserUiController;
class BrowserWebContentsDelegate;
class BrowserWindow;
class BrowserWindowInterface;
class DesktopBrowserWindowCapabilities;
class ExclusiveAccessManager;
class GURL;
class Profile;
class SkBitmap;
class UnloadController;

namespace autofill {
struct Suggestion;
}

namespace chrome {
class BrowserCommandController;
}

namespace content {
class BrowserContext;
class FileSelectListener;
class JavaScriptDialogManager;
class RenderFrameHost;
class WeakDocumentPtr;
}

namespace network {
class URLLoaderFactoryBuilder;
}

namespace extensions {
class Extension;
class InstallPromptData;
}

namespace media_router {
class MediaRouterUI;
}

namespace permissions {
class ChooserController;
}

namespace ui {
class Accelerator;
}

namespace url {
class Origin;
}

namespace web_app {
class AppBrowserController;
}

extern bool g_yukon_embedder;

extern ui::ResourceBundle::Delegate* g_yukon_resource_bundle_delegate;

extern bool g_yukon_viewless_browsers;

extern bool g_yukon_skip_cpu_health_sampling;

extern bool g_yukon_background_instance;

extern BrowserWindow* (*g_yukon_browser_window_factory)(Browser*);

extern bool (*g_yukon_keeps_window_without_tabs)(
    const BrowserWindowInterface* browser);

extern std::unique_ptr<BrowserWebContentsDelegate> (
    *g_yukon_create_web_contents_delegate)(
    BrowserWindowInterface* browser,
    ExclusiveAccessManager& exclusive_access_manager,
    chrome::BrowserCommandController& command_controller,
    UnloadController& unload_controller,
    web_app::AppBrowserController* app_browser_controller,
    BrowserWindow& window,
    DesktopBrowserWindowCapabilities& capabilities,
    BrowserUiController& browser_ui_controller);

extern std::unique_ptr<permissions::PermissionPrompt> (
    *g_yukon_create_permission_prompt)(
    content::WebContents* web_contents,
    permissions::PermissionPrompt::Delegate* delegate,
    bool* default_handling);

extern bool (*g_yukon_file_system_restore_prompt)(
    const FileSystemAccessPermissionRequestManager::RequestData& request,
    base::OnceCallback<void(permissions::PermissionAction)>& callback,
    content::WebContents* web_contents);

extern bool (*g_yukon_external_protocol_dialog)(
    const GURL& url,
    content::WebContents* web_contents,
    bool has_user_gesture,
    const std::optional<url::Origin>& initiating_origin,
    content::WeakDocumentPtr initiator_document,
    const std::u16string& program_name);

extern int (*g_yukon_external_protocol_document_commits)(
    content::WebContents* web_contents);

extern bool (*g_yukon_history_eligible)(content::WebContents*);

namespace autofill {
extern void (*g_yukon_autofill_suggestions_shown)(
    content::WebContents* web_contents,
    base::span<const Suggestion> suggestions);
}

extern bool (*g_yukon_password_bubble)(content::WebContents* web_contents);

extern bool (*g_yukon_device_chooser)(
    content::WebContents* contents,
    std::unique_ptr<permissions::ChooserController>* controller,
    base::ScopedClosureRunner* fullscreen_blocker,
    base::OnceClosure* close_closure);

extern bool (*g_yukon_media_access_request)(
    content::WebContents* web_contents,
    const content::MediaStreamRequest& request,
    content::MediaResponseCallback* callback);

extern bool (*g_yukon_wants_cast_dialog)(content::WebContents* initiator);

extern bool (*g_yukon_cast_dialog)(content::WebContents* initiator,
                                   media_router::MediaRouterUI* ui,
                                   base::ScopedClosureRunner* fullscreen_blocker);

extern bool (*g_yukon_hidden_from_extensions)(
    const BrowserWindowInterface* browser);

extern bool (*g_yukon_allows_hidden_navigate)(
    const BrowserWindowInterface* browser);

extern bool (*g_yukon_omits_from_session_service)(
    const BrowserWindowInterface* browser);

extern bool (*g_yukon_extension_install_prompt)(
    Profile* profile,
    content::WebContents* parent,
    const extensions::InstallPromptData& prompt,
    extensions::ExtensionInstallPromptClient::DoneCallback* done_callback);

extern bool (*g_yukon_extension_installed)(
    Profile* profile,
    scoped_refptr<const extensions::Extension> extension,
    const SkBitmap* icon);

namespace download_crx_util {
extern bool g_yukon_prompts_without_tab;
}

extern bool (*g_yukon_extension_side_panel)(
    BrowserWindowInterface* browser_window,
    content::WebContents* web_contents,
    const extensions::ExtensionId& extension_id,
    bool open);

extern std::optional<bool> (*g_yukon_open_action_popup)(
    BrowserWindowInterface& browser,
    const extensions::Extension& extension,
    ShowPopupCallback& callback,
    std::string* error);

extern void (*g_yukon_devtools_dock_changed)(BrowserWindowInterface* browser,
                                             content::WebContents* inspected,
                                             content::WebContents* devtools);

extern int (*g_yukon_tab_shown_by_host)(content::WebContents*);

extern bool (*g_yukon_reserved_accelerator)(const ui::Accelerator& accelerator);

extern bool (*g_yukon_reserved_global_accelerator)(const ui::Accelerator& accelerator);

extern void (*g_yukon_global_shortcuts_resumed)();

namespace extensions {
void YukonReregisterGlobalCommands(content::BrowserContext* context);
}

void YukonAutoPictureInPictureHostVisibilityChanged(
    content::WebContents* contents);

extern void (*g_yukon_will_create_subresource_url_loader_factory)(
    content::RenderFrameHost* frame,
    network::URLLoaderFactoryBuilder& factory_builder);

extern content::JavaScriptDialogManager* (
    *g_yukon_agent_javascript_dialog_manager)(content::WebContents* source);

extern bool (*g_yukon_agent_file_chooser)(
    content::RenderFrameHost* render_frame_host,
    scoped_refptr<content::FileSelectListener>* listener,
    const blink::mojom::FileChooserParams& params);

extern bool (*g_yukon_agent_suppress_permission_embargo)(
    content::WebContents* contents);

#endif
