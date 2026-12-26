#include "yukon/linux/ac_linux_wayland_host.h"

#include <algorithm>
#include <cmath>
#include <map>
#include <string_view>
#include <utility>

#include "base/no_destructor.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "chrome/browser/ui/tabs/tab_strip_model.h"
#include "content/public/browser/render_widget_host_view.h"
#include "content/public/browser/web_contents.h"
#include "ui/aura/window.h"
#include "ui/aura/window_tree_host.h"
#include "ui/base/base_window.h"
#include "ui/base/ozone_buildflags.h"
#include "ui/gfx/geometry/rect.h"
#include "ui/gfx/native_ui_types.h"
#include "ui/ozone/platform_selection.h"

#if BUILDFLAG(SUPPORTS_OZONE_WAYLAND)
namespace content {
void YukonLinuxFallBackToSoftwareCompositing();
}

extern void (*g_yukon_wayland_sync_failed)();
extern void (*g_yukon_wayland_after_dispatch)();
extern void (*g_yukon_wayland_hosted_page_focused)(void* page_surface);
extern void (*g_yukon_wayland_hosted_page_gone)(void* page_surface);
extern void (*g_yukon_wayland_hosted_page_committed)(void* page_surface,
                                                     uint64_t seq);
extern bool (*g_yukon_wayland_hosted_key_claimed)(uint32_t time, uint32_t key);

namespace ui {
void* YukonWaylandDisplay();
void YukonWaylandTabDrag(void* host,
                         uint64_t origin,
                         uint32_t serial,
                         base::OnceCallback<void(uint64_t, float, float)> done);
void* YukonWaylandHostedSurface(gfx::AcceleratedWidget widget);
void* YukonWaylandHostedHostSurface(gfx::AcceleratedWidget widget);
bool YukonWaylandHostedAttach(gfx::AcceleratedWidget widget,
                              void* host_surface,
                              void* host_xdg_surface,
                              void* host_toplevel,
                              int offset_x,
                              int offset_y);
void YukonWaylandHostedDetach(gfx::AcceleratedWidget widget);
void YukonWaylandHostedDismissPopups(gfx::AcceleratedWidget widget);
void YukonWaylandHostedExpectCommit(gfx::AcceleratedWidget widget,
                                    uint64_t seq);
void YukonWaylandHostedSetGeometry(gfx::AcceleratedWidget widget,
                                   const gfx::Size& logical_size,
                                   const gfx::Rect& logical_clip);
void YukonWaylandHostedSetKeyboard(gfx::AcceleratedWidget widget, bool wanted);
void YukonWaylandHostGone(void* host_surface);
void YukonWaylandSetDialogParent(gfx::AcceleratedWidget dialog,
                                 void* parent_toplevel);
bool YukonWaylandHostedHasKeyboard(gfx::AcceleratedWidget widget);
bool YukonWaylandHostedHasKeyboardFocus(gfx::AcceleratedWidget widget);
}
#endif

namespace yukoncore::linux_app {

namespace {

std::map<uint64_t, WaylandHostWindow>& Hosts() {
  static base::NoDestructor<std::map<uint64_t, WaylandHostWindow>> hosts;
  return *hosts;
}

ClaimedKeys& Claims() {
  static base::NoDestructor<ClaimedKeys> claims;
  return *claims;
}

aura::WindowTreeHost* TreeHostOf(BrowserWindowInterface* browser) {
  if (!browser) {
    return nullptr;
  }
  ui::BaseWindow* window = browser->GetWindow();
  gfx::NativeWindow native = window ? window->GetNativeWindow() : nullptr;
  return native ? native->GetHost() : nullptr;
}

#if BUILDFLAG(SUPPORTS_OZONE_WAYLAND)
gfx::AcceleratedWidget WidgetOf(BrowserWindowInterface* browser) {
  aura::WindowTreeHost* host = TreeHostOf(browser);
  return host ? host->GetAcceleratedWidget() : gfx::kNullAcceleratedWidget;
}

gfx::AcceleratedWidget WidgetOfNative(gfx::NativeWindow native) {
  aura::WindowTreeHost* host = native ? native->GetHost() : nullptr;
  return host ? host->GetAcceleratedWidget() : gfx::kNullAcceleratedWidget;
}

void ResizeWithPageContent(BrowserWindowInterface* browser) {
  content::WebContents* contents =
      browser->GetTabStripModel()->GetActiveWebContents();
  if (auto* view = contents ? contents->GetRenderWidgetHostView() : nullptr) {
    view->SetShouldUseDefaultDeadlineOnResize(true);
  }
}

bool KeyClaimedByApp(uint32_t time, uint32_t key) {
  return Claims().Take(time, key);
}
#endif

int ToDip(int value, double scale) {
  return static_cast<int>(std::lround(value / (scale > 0.0 ? scale : 1.0)));
}

bool ShowInactiveIfHidden(BrowserWindowInterface* browser) {
  ui::BaseWindow* window = browser ? browser->GetWindow() : nullptr;
  if (!window) {
    return false;
  }
  if (!window->IsVisible()) {
    window->ShowInactive();
  }
  return window->IsVisible();
}

}

bool IsRunningOnWayland() {
  const char* platform = ui::GetOzonePlatformName();
  return platform && std::string_view(platform) == "wayland";
}

void* EngineWaylandDisplay() {
#if BUILDFLAG(SUPPORTS_OZONE_WAYLAND)
  return IsRunningOnWayland() ? ui::YukonWaylandDisplay() : nullptr;
#else
  return nullptr;
#endif
}

std::optional<WaylandHostWindow> WaylandHostFromSurface(
    const YukonEngineWindowSurface* surface) {
  if (!surface || surface->kind != YUKON_ENGINE_SURFACE_WAYLAND ||
      surface->size < sizeof(YukonEngineWindowSurface) ||
      !surface->nativeSurface || !surface->nativeShellSurface ||
      surface->windowHandle !=
          static_cast<uint64_t>(reinterpret_cast<uintptr_t>(surface->nativeSurface))) {
    return std::nullopt;
  }
  return WaylandHostWindow{surface->nativeSurface, surface->nativeShellSurface,
                           surface->nativeToplevel};
}

void RememberWaylandHost(uint64_t handle, const WaylandHostWindow& host) {
  Hosts()[handle] = host;
}

void WaylandTabDrag(uint64_t handle,
                    uint64_t origin,
                    uint32_t serial,
                    base::OnceCallback<void(uint64_t, float, float)> done) {
#if BUILDFLAG(SUPPORTS_OZONE_WAYLAND)
  if (auto host = WaylandHostOf(handle)) {
    ui::YukonWaylandTabDrag(host->surface, origin, serial, std::move(done));
  }
#endif
}

void ForgetWaylandHost(uint64_t handle) {
  auto found = Hosts().find(handle);
  if (found == Hosts().end()) {
    return;
  }
  const WaylandHostWindow host = found->second;
  Hosts().erase(found);
#if BUILDFLAG(SUPPORTS_OZONE_WAYLAND)
  ui::YukonWaylandTabDrag(host.surface, 0, 0, {});
  ui::YukonWaylandHostGone(host.surface);
#endif
}

std::optional<WaylandHostWindow> WaylandHostOf(uint64_t handle) {
  auto found = Hosts().find(handle);
  if (found == Hosts().end()) {
    return std::nullopt;
  }
  return found->second;
}

void* WaylandPageSurfaceOf(BrowserWindowInterface* browser) {
#if BUILDFLAG(SUPPORTS_OZONE_WAYLAND)
  const gfx::AcceleratedWidget widget = WidgetOf(browser);
  return widget != gfx::kNullAcceleratedWidget
             ? ui::YukonWaylandHostedSurface(widget)
             : nullptr;
#else
  return nullptr;
#endif
}

bool ShowWaylandPageInParent(BrowserWindowInterface* browser,
                             uint64_t parent,
                             int x,
                             int y,
                             int width,
                             int height,
                             double scale,
                             bool size_from_frame) {
#if BUILDFLAG(SUPPORTS_OZONE_WAYLAND)
  const std::optional<WaylandHostWindow> host = WaylandHostOf(parent);
  const gfx::AcceleratedWidget widget = WidgetOf(browser);
  aura::WindowTreeHost* tree_host = TreeHostOf(browser);
  if (!host || widget == gfx::kNullAcceleratedWidget || !tree_host) {
    return false;
  }
  if (!ui::YukonWaylandHostedAttach(widget, host->surface, host->shell_surface,
                                    host->toplevel, ToDip(x, scale),
                                    ToDip(y, scale))) {
    return false;
  }
  if (size_from_frame) {
    tree_host->SetBoundsInPixels(
        gfx::Rect(0, 0, std::max(1, width), std::max(1, height)));
  }
  return ShowInactiveIfHidden(browser) &&
         ui::YukonWaylandHostedSurface(widget) != nullptr;
#else
  return false;
#endif
}

bool PlaceWaylandPage(BrowserWindowInterface* browser,
                      uint64_t parent,
                      const gfx::Rect& frame,
                      const gfx::Rect& clip_in_frame,
                      uint64_t seq) {
#if BUILDFLAG(SUPPORTS_OZONE_WAYLAND)
  const std::optional<WaylandHostWindow> host = WaylandHostOf(parent);
  const gfx::AcceleratedWidget widget = WidgetOf(browser);
  if (!host || widget == gfx::kNullAcceleratedWidget ||
      ui::YukonWaylandHostedHostSurface(widget) != host->surface) {
    return false;
  }
  if (!ui::YukonWaylandHostedAttach(widget, host->surface, host->shell_surface,
                                    host->toplevel, frame.x(), frame.y())) {
    return false;
  }
  ResizeWithPageContent(browser);
  ui::YukonWaylandHostedSetGeometry(widget, frame.size(), clip_in_frame);
  if (seq != 0) {
    ui::YukonWaylandHostedExpectCommit(widget, seq);
  }
  return true;
#else
  return false;
#endif
}

void SetWaylandDialogParent(gfx::NativeWindow dialog, void* parent_toplevel) {
#if BUILDFLAG(SUPPORTS_OZONE_WAYLAND)
  if (IsRunningOnWayland() && parent_toplevel) {
    ui::YukonWaylandSetDialogParent(WidgetOfNative(dialog), parent_toplevel);
  }
#endif
}

void* WaylandSurfaceOfNative(gfx::NativeWindow native) {
#if BUILDFLAG(SUPPORTS_OZONE_WAYLAND)
  const gfx::AcceleratedWidget widget = WidgetOfNative(native);
  return widget != gfx::kNullAcceleratedWidget
             ? ui::YukonWaylandHostedSurface(widget)
             : nullptr;
#else
  return nullptr;
#endif
}

bool PlaceWaylandNative(gfx::NativeWindow native,
                        uint64_t parent,
                        const gfx::Rect& frame,
                        const gfx::Rect& clip_in_frame,
                        uint64_t seq) {
#if BUILDFLAG(SUPPORTS_OZONE_WAYLAND)
  const std::optional<WaylandHostWindow> host = WaylandHostOf(parent);
  const gfx::AcceleratedWidget widget = WidgetOfNative(native);
  if (!host || widget == gfx::kNullAcceleratedWidget) {
    return false;
  }
  if (!ui::YukonWaylandHostedAttach(widget, host->surface, host->shell_surface,
                                    host->toplevel, frame.x(), frame.y())) {
    return false;
  }
  ui::YukonWaylandHostedSetGeometry(widget, frame.size(), clip_in_frame);
  if (seq != 0) {
    ui::YukonWaylandHostedExpectCommit(widget, seq);
  }
  return true;
#else
  return false;
#endif
}

void SetWaylandNativeKeyboard(gfx::NativeWindow native, bool wanted) {
#if BUILDFLAG(SUPPORTS_OZONE_WAYLAND)
  const gfx::AcceleratedWidget widget = WidgetOfNative(native);
  if (widget != gfx::kNullAcceleratedWidget) {
    ui::YukonWaylandHostedSetKeyboard(widget, wanted);
  }
#endif
}

void DetachWaylandNative(gfx::NativeWindow native) {
#if BUILDFLAG(SUPPORTS_OZONE_WAYLAND)
  const gfx::AcceleratedWidget widget = WidgetOfNative(native);
  if (widget != gfx::kNullAcceleratedWidget) {
    ui::YukonWaylandHostedSetKeyboard(widget, false);
    ui::YukonWaylandHostedDetach(widget);
  }
#endif
}

bool WaylandPageAttachedTo(BrowserWindowInterface* browser, uint64_t parent) {
#if BUILDFLAG(SUPPORTS_OZONE_WAYLAND)
  const std::optional<WaylandHostWindow> host = WaylandHostOf(parent);
  const gfx::AcceleratedWidget widget = WidgetOf(browser);
  return host && widget != gfx::kNullAcceleratedWidget &&
         ui::YukonWaylandHostedHostSurface(widget) == host->surface;
#else
  return false;
#endif
}

void HideWaylandPage(BrowserWindowInterface* browser, bool detach) {
#if BUILDFLAG(SUPPORTS_OZONE_WAYLAND)
  const gfx::AcceleratedWidget widget = WidgetOf(browser);
  if (widget == gfx::kNullAcceleratedWidget) {
    return;
  }
  SetWaylandPageKeyboard(browser, false);
  if (!detach) {
    ui::YukonWaylandHostedDismissPopups(widget);
    return;
  }
  ui::YukonWaylandHostedDetach(widget);
  if (ui::BaseWindow* window = browser->GetWindow();
      window && window->IsVisible()) {
    window->Hide();
  }
#endif
}

void SetWaylandPageKeyboard(BrowserWindowInterface* browser, bool wanted) {
#if BUILDFLAG(SUPPORTS_OZONE_WAYLAND)
  const gfx::AcceleratedWidget widget = WidgetOf(browser);
  if (widget != gfx::kNullAcceleratedWidget) {
    ui::YukonWaylandHostedSetKeyboard(widget, wanted);
  }
#endif
}

bool WaylandPageHasKeyboardFocus(BrowserWindowInterface* browser) {
#if BUILDFLAG(SUPPORTS_OZONE_WAYLAND)
  const gfx::AcceleratedWidget widget = WidgetOf(browser);
  return widget != gfx::kNullAcceleratedWidget &&
         ui::YukonWaylandHostedHasKeyboardFocus(widget);
#else
  return false;
#endif
}

void ClaimWaylandKey(uint32_t time, uint32_t key) {
  Claims().Claim(time, key);
}

void InstallWaylandHooks(const WaylandHooks& hooks) {
  Claims().Clear();
#if BUILDFLAG(SUPPORTS_OZONE_WAYLAND)
  g_yukon_wayland_sync_failed =
      hooks.after_dispatch ? &content::YukonLinuxFallBackToSoftwareCompositing
                           : nullptr;
  g_yukon_wayland_after_dispatch = hooks.after_dispatch;
  g_yukon_wayland_hosted_page_focused = hooks.page_focused;
  g_yukon_wayland_hosted_page_gone = hooks.page_gone;
  g_yukon_wayland_hosted_page_committed = hooks.page_committed;
  g_yukon_wayland_hosted_key_claimed =
      hooks.after_dispatch ? &KeyClaimedByApp : nullptr;
#endif
}

}
