#import "yukon/core/public/YukonCore.h"

#include <algorithm>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "base/auto_reset.h"
#include "base/base64.h"
#include "base/pickle.h"
#include "base/strings/sys_string_conversions.h"
#include "base/time/time.h"
#include "chrome/browser/profiles/profile.h"
#include "chrome/browser/ui/browser.h"
#include "chrome/browser/ui/browser_commands.h"
#include "chrome/browser/ui/browser_tabrestore.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "chrome/browser/ui/browser_window/public/global_browser_collection.h"
#include "chrome/browser/ui/navigator/browser_navigator.h"
#include "chrome/browser/ui/navigator/browser_navigator_params.h"
#include "chrome/browser/yukon/ac_container_partitions.h"
#include "chrome/browser/ui/tabs/tab_enums.h"
#include "chrome/browser/ui/tabs/tab_model.h"
#include "chrome/browser/ui/tabs/tab_strip_model.h"
#import "components/remote_cocoa/app_shim/bridged_content_view.h"
#import "components/remote_cocoa/app_shim/native_widget_mac_frameless_nswindow.h"
#include "components/sessions/core/serialized_navigation_entry.h"
#include "components/sessions/core/serialized_user_agent_override.h"
#include "content/public/browser/web_contents.h"
#include "content/public/browser/navigation_entry.h"
#include "components/sessions/content/content_serialized_navigation_builder.h"
#include "ui/base/window_open_disposition.h"
#include "ui/gfx/mac/coordinate_conversion.h"
#include "url/gurl.h"
#include "yukon/core/ac_browser.h"
#include "yukon/core/ac_contents_background.h"
#include "yukon/core/ac_extension_view.h"
#import "yukon/core/yukoncore_internal.h"

@implementation YukonCoreWindow {
  std::unique_ptr<yukoncore::WindowHost> _host;
}

+ (BOOL)isChromeFramelessWindow:(NSWindow*)window {
  return [window isKindOfClass:[NativeWidgetMacFramelessNSWindow class]];
}

@synthesize delegate = _delegate;

- (instancetype)initWithContentRect:(NSRect)rect {
  if ((self = [super init])) {
    _host = std::make_unique<yukoncore::WindowHost>(self,
                                                 gfx::ScreenRectFromNSRect(rect));
    _host->ns_window().restorable = NO;
  }
  return self;
}

- (yukoncore::WindowHost*)host {
  return _host.get();
}

- (NSWindow*)window {
  return _host->ns_window();
}

- (NSView*)hostView {
  return _host->host_view();
}

- (YukonCoreTab*)openTab:(NSString*)url
              profile:(YukonCoreProfile*)profile
           foreground:(BOOL)foreground {
  return [self openTab:url profile:profile foreground:foreground container:@""];
}

- (YukonCoreTab*)openTab:(NSString*)url
              profile:(YukonCoreProfile*)profile
           foreground:(BOOL)foreground
           container:(NSString*)container {
  Browser* browser = _host->BrowserFor(profile.chromeProfile);
  if (!browser) {
    return nil;
  }
  const bool ahead = !url.length;
  const GURL target(ahead ? "about:blank" : base::SysNSStringToUTF8(url));
  std::unique_ptr<content::WebContents> isolated;
  if (container.length) {
    isolated = yukon::NewContainerContents(
        profile.chromeProfile, base::SysNSStringToUTF8(container), target);
    if (!isolated) {
      return nil;
    }
  }
  NavigateParams params =
      isolated ? NavigateParams(browser, std::move(isolated))
               : NavigateParams(browser, target, ui::PAGE_TRANSITION_TYPED);
  params.disposition = foreground ? WindowOpenDisposition::kNewForegroundTab
                                  : WindowOpenDisposition::kNewBackgroundTab;
  params.window_action = NavigateParams::WindowAction::kNoAction;
  auto pending = _host->ScopedPendingOpen({params.disposition, nullptr});
  auto allow_internal = _host->ScopedAllowInternalNavigate();
  Navigate(&params);
  content::WebContents* contents = params.navigated_or_inserted_contents;
  if (!contents) {
    return nil;
  }
  yukoncore::TabBridge* bridge = yukoncore::TabBridge::GetOrCreate(contents);
  if (ahead) {
    bridge->set_made_ahead();
    yukoncore::MarkAheadBlank(contents);
  }
  return bridge->tab();
}

- (YukonCoreTab*)openExtensionView:(NSString*)url
                        profile:(YukonCoreProfile*)profile
                           kind:(NSString*)kind {
  content::WebContents* contents = yukoncore::OpenExtensionView(
      _host->ExistingBrowserFor(profile.chromeProfile), GURL(base::SysNSStringToUTF8(url)),
      [kind isEqualToString:@"sidePanel"] ? yukoncore::ExtensionViewKind::kSidePanel
                                          : yukoncore::ExtensionViewKind::kPopup);
  return contents ? yukoncore::TabBridge::GetOrCreate(contents)->tab() : nil;
}

- (YukonCoreProfile*)activeProfile {
  Profile* profile = _host->active_profile();
  return profile ? [YukonCoreProfile wrapperFor:profile] : nil;
}

- (void)setActiveProfile:(YukonCoreProfile*)profile {
  if (profile.chromeProfile) {
    _host->SetActiveProfile(profile.chromeProfile);
  }
}

- (void)activateTab:(YukonCoreTab*)tab {
  if (yukoncore::DeferWhileTabStripNotifies(^{
        [self activateTab:tab];
      })) {
    return;
  }
  content::WebContents* contents = tab.contents;
  if (!contents) {
    return;
  }
  BrowserWindowInterface* browser =
      GlobalBrowserCollection::GetInstance()->FindBrowserWithTab(contents);
  if (!browser) {
    return;
  }
  auto focusing = yukoncore::TabBridge::GetOrCreate(contents)->HostFocuses();
  _host->NoteHostActivated(static_cast<Browser*>(browser));
  TabStripModel* model = browser->GetTabStripModel();
  int index = model->GetIndexOfWebContents(contents);
  if (index != TabStripModel::kNoTab && index != model->active_index()) {
    model->ActivateTabAt(index);
  }
}

- (NSArray<YukonCoreTab*>*)tabsForProfile:(YukonCoreProfile*)profile {
  NSMutableArray* tabs = [NSMutableArray array];
  Browser* browser = _host->ExistingBrowserFor(profile.chromeProfile);
  if (!browser) {
    return tabs;
  }
  TabStripModel* model = browser->GetTabStripModel();
  for (int i = 0; i < model->count(); ++i) {
    [tabs addObject:yukoncore::TabBridge::GetOrCreate(model->GetWebContentsAt(i))
                        ->tab()];
  }
  return tabs;
}

- (int)chromeWindowIdForProfile:(YukonCoreProfile*)profile {
  Browser* browser = _host->ExistingBrowserFor(profile.chromeProfile);
  return browser ? browser->GetSessionID().id() : -1;
}

- (BOOL)executeChromeCommand:(int)commandId profile:(YukonCoreProfile*)profile {
  Browser* browser = _host->ExistingBrowserFor(profile.chromeProfile);
  return browser && chrome::ExecuteCommand(browser, commandId);
}

- (BOOL)internal {
  return _host->internal();
}

- (void)setInternal:(BOOL)internal {
  _host->set_internal(internal);
}

- (BOOL)automation {
  return _host->automation();
}

- (void)setAutomation:(BOOL)automation {
  _host->set_automation(automation);
}

- (void)showInactive {
  _host->ShowInactive();
}

- (BOOL)actedFullScreen {
  return _host->acted_fullscreen();
}

- (void)setActedFullScreen:(BOOL)acted {
  _host->set_acted_fullscreen(acted);
}

- (YukonCoreAdoption)canAdoptTab:(YukonCoreTab*)tab {
  content::WebContents* contents = tab.contents;
  if (!contents) {
    return YukonCoreAdoptionRefused;
  }
  BrowserWindowInterface* from =
      GlobalBrowserCollection::GetInstance()->FindBrowserWithTab(contents);
  if (!from) {
    return YukonCoreAdoptionAdopted;
  }
  Profile* profile = Profile::FromBrowserContext(contents->GetBrowserContext());
  if (_host->ExistingBrowserFor(profile) == from) {
    return YukonCoreAdoptionAdopted;
  }
  yukoncore::WindowHost* holder = yukoncore::WindowHost::ForBrowser(from);
  if (holder && holder->automation()) {
    return YukonCoreAdoptionRefused;
  }
  using TabAdmission = yukoncore::WindowHost::TabAdmission;
  const auto admission = _host->AdmitTabsFor(profile);
  if (admission == TabAdmission::kRefused ||
      !yukoncore::WindowHost::LetsTabsGo(from, contents)) {
    return YukonCoreAdoptionRefused;
  }
  return admission == TabAdmission::kBusy || yukoncore::IsNotifyingTabStrip()
             ? YukonCoreAdoptionBusy
             : YukonCoreAdoptionAdopted;
}

- (YukonCoreAdoption)adoptTab:(YukonCoreTab*)tab {
  const YukonCoreAdoption adoption = [self canAdoptTab:tab];
  if (adoption != YukonCoreAdoptionAdopted) {
    return adoption;
  }
  content::WebContents* contents = tab.contents;
  BrowserWindowInterface* from =
      GlobalBrowserCollection::GetInstance()->FindBrowserWithTab(contents);
  if (!from) {
    return YukonCoreAdoptionAdopted;
  }
  Browser* to = _host->BrowserFor(
      Profile::FromBrowserContext(contents->GetBrowserContext()));
  if (from == to) {
    return YukonCoreAdoptionAdopted;
  }
  if (!to) {
    return YukonCoreAdoptionRefused;
  }
  TabStripModel* source = from->GetTabStripModel();
  const int index = source->GetIndexOfWebContents(contents);
  if (index == TabStripModel::kNoTab) {
    return YukonCoreAdoptionRefused;
  }
  std::unique_ptr<tabs::TabModel> moved = source->DetachTabAtForInsertion(index);
  if (!moved) {
    return YukonCoreAdoptionRefused;
  }
  TabStripModel* target = to->GetTabStripModel();
  target->InsertDetachedTabAt(target->count(), std::move(moved),
                              AddTabTypes::ADD_NONE);
  return YukonCoreAdoptionAdopted;
}

- (void)placeTab:(YukonCoreTab*)tab index:(int)index pinned:(BOOL)pinned {
  if (yukoncore::DeferWhileTabStripNotifies(^{
        [self placeTab:tab index:index pinned:pinned];
      })) {
    return;
  }
  content::WebContents* contents = tab.contents;
  if (!contents) {
    return;
  }
  BrowserWindowInterface* browser =
      GlobalBrowserCollection::GetInstance()->FindBrowserWithTab(contents);
  if (!browser || yukoncore::WindowHost::ForBrowser(browser) != _host.get()) {
    return;
  }
  TabStripModel* model = browser->GetTabStripModel();
  int at = model->GetIndexOfWebContents(contents);
  if (at == TabStripModel::kNoTab) {
    return;
  }
  if (model->IsTabPinned(at) != static_cast<bool>(pinned)) {
    at = model->SetTabPinned(at, pinned);
  }
  const int pinned_count = model->IndexOfFirstNonPinnedTab();
  int to = std::clamp(index, 0, model->count() - 1);
  to = pinned ? std::min(to, pinned_count - 1) : std::max(to, pinned_count);
  if (to != at) {
    model->MoveWebContentsAt(at, to, false);
  }
}

- (YukonCoreTab*)restoreTab:(NSString*)state
                 profile:(YukonCoreProfile*)profile
              foreground:(BOOL)foreground {
  return [self restoreTab:state profile:profile foreground:foreground container:@""];
}

- (YukonCoreTab*)restoreTab:(NSString*)state
                 profile:(YukonCoreProfile*)profile
              foreground:(BOOL)foreground
              container:(NSString*)container {
  if (yukoncore::IsNotifyingTabStrip()) {
    return nil;
  }
  std::optional<std::vector<uint8_t>> bytes =
      state ? base::Base64Decode(base::SysNSStringToUTF8(state)) : std::nullopt;
  if (!bytes || bytes->empty()) {
    return nil;
  }
  base::Pickle pickle = base::Pickle::WithUnownedBuffer(*bytes);
  base::PickleIterator it(pickle);
  int version = 0, selected = 0, count = 0;
  if (!it.ReadInt(&version) || version != 1 || !it.ReadInt(&selected) ||
      !it.ReadInt(&count) || count <= 0 || count > 1000) {
    return nil;
  }
  std::vector<sessions::SerializedNavigationEntry> navigations;
  for (int i = 0; i < count; ++i) {
    sessions::SerializedNavigationEntry entry;
    if (!entry.ReadFromPickle(&it)) {
      return nil;
    }
    navigations.push_back(std::move(entry));
  }
  selected = std::clamp(selected, 0, count - 1);
  Browser* browser = _host->BrowserFor(profile.chromeProfile);
  if (!browser) {
    return nil;
  }
  auto pending = _host->ScopedPendingOpen(
      {foreground ? WindowOpenDisposition::kNewForegroundTab
                  : WindowOpenDisposition::kNewBackgroundTab,
       nullptr});
  if (container.length) {
    const GURL target(navigations[selected].virtual_url());
    scoped_refptr<content::SiteInstance> site_instance =
        yukon::ContainerSiteInstance(profile.chromeProfile,
                                     base::SysNSStringToUTF8(container), target);
    if (!site_instance) {
      return nil;
    }
    content::WebContents::CreateParams create_params(profile.chromeProfile,
                                                     site_instance.get());
    create_params.initially_hidden = !foreground;
    std::unique_ptr<content::WebContents> isolated =
        content::WebContents::Create(create_params);
    std::vector<std::unique_ptr<content::NavigationEntry>> entries =
        sessions::ContentSerializedNavigationBuilder::ToNavigationEntries(
            navigations, profile.chromeProfile);
    isolated->GetController().Restore(
        selected, content::RestoreType::kRestored, &entries);
    content::WebContents* raw = isolated.get();
    browser->GetTabStripModel()->InsertWebContentsAt(
        browser->GetTabStripModel()->count(), std::move(isolated),
        foreground ? AddTabTypes::ADD_ACTIVE : AddTabTypes::ADD_NONE);
    if (raw->GetVisibility() == content::Visibility::VISIBLE) {
      raw->GetController().LoadIfNecessary();
    }
    return yukoncore::TabBridge::GetOrCreate(raw)->tab();
  }
  content::WebContents* contents = chrome::AddRestoredTab(
      browser, navigations, browser->GetTabStripModel()->count(), selected,
      std::string(), std::nullopt, foreground,
      false, base::TimeTicks::Now(), base::Time::Now(),
      nullptr, sessions::SerializedUserAgentOverride(),
      {}, false,
      std::nullopt);
  return contents ? yukoncore::TabBridge::GetOrCreate(contents)->tab() : nil;
}

- (YukonCoreTab*)duplicateTab:(YukonCoreTab*)source
                   profile:(YukonCoreProfile*)profile
                foreground:(BOOL)foreground {
  return [self duplicateTab:source profile:profile foreground:foreground container:@""];
}

- (YukonCoreTab*)duplicateTab:(YukonCoreTab*)source
                   profile:(YukonCoreProfile*)profile
                foreground:(BOOL)foreground
                container:(NSString*)container {
  if (yukoncore::IsNotifyingTabStrip()) {
    return nil;
  }
  content::WebContents* contents = source.contents;
  Profile* chrome_profile = profile.chromeProfile;
  if (!contents || !chrome_profile ||
      Profile::FromBrowserContext(contents->GetBrowserContext()) != chrome_profile) {
    return nil;
  }
  if (!yukon::ClaimPageForContainer(chrome_profile,
                                   base::SysNSStringToUTF8(container),
                                   contents)) {
    return nil;
  }
  Browser* browser = _host->BrowserFor(chrome_profile);
  if (!browser) {
    return nil;
  }
  std::unique_ptr<content::WebContents> copy = contents->Clone();
  content::WebContents* raw = copy.get();
  auto pending = _host->ScopedPendingOpen(
      {foreground ? WindowOpenDisposition::kNewForegroundTab
                  : WindowOpenDisposition::kNewBackgroundTab,
       contents->GetWeakPtr()});
  TabStripModel* model = browser->GetTabStripModel();
  model->InsertWebContentsAt(model->count(), std::move(copy),
                             foreground ? AddTabTypes::ADD_ACTIVE : AddTabTypes::ADD_NONE);
  return yukoncore::TabBridge::GetOrCreate(raw)->tab();
}

- (void)prepareProfile:(YukonCoreProfile*)profile {
  if (!_host->active_profile()) {
    [self setActiveProfile:profile];
  }
}

- (void)close {
  _host->Close();
}

@end
