#import "yukon/core/public/YukonCore.h"

#include <memory>
#include <set>
#include <sstream>
#include <string>
#include <vector>

#include "base/cancelable_callback.h"
#include "base/files/file_path.h"
#include "base/functional/bind.h"
#include "base/no_destructor.h"
#include "base/scoped_observation.h"
#include "base/path_service.h"
#include "base/strings/sys_string_conversions.h"
#include "base/task/single_thread_task_runner.h"
#include "chrome/common/chrome_paths.h"
#include "base/time/time.h"
#include "chrome/browser/apps/platform_apps/shortcut_manager.h"
#include "chrome/browser/yukon/ac_cli_tab_interceptors.h"
#include "chrome/browser/yukon/ac_engine.h"
#include "chrome/browser/yukon/ac_profile_deletion.h"
#include "chrome/browser/yukon/ac_tab_restore.h"
#include "chrome/browser/browser_process.h"
#include "chrome/browser/content_settings/host_content_settings_map_factory.h"
#include "chrome/browser/lifetime/browser_shutdown.h"
#include "chrome/browser/profiles/profile.h"
#include "chrome/browser/profiles/profile_destroyer.h"
#include "chrome/browser/profiles/profile_manager.h"
#include "chrome/browser/profiles/profile_manager_observer.h"
#include "chrome/browser/profiles/profiles_state.h"
#include "chrome/browser/sessions/session_restore.h"
#include "chrome/browser/ui/browser.h"
#include "chrome/browser/ui/browser_window.h"
#include "chrome/browser/ui/startup/startup_tab.h"
#include "chrome/browser/webauthn/chrome_authenticator_request_delegate_mac.h"
#include "components/content_settings/core/browser/host_content_settings_map.h"
#include "components/keep_alive_registry/keep_alive_registry.h"
#include "components/prefs/pref_service.h"
#include "components/version_info/version_info.h"
#include "content/public/browser/browser_thread.h"
#include "crypto/apple/keychain_v2.h"
#include "yukon/core/ac_browser.h"
#include "yukon/core/ac_browser_window.h"
#include "yukon/core/ac_cast_dialog.h"
#include "yukon/core/ac_content_hooks.h"
#include "yukon/core/ac_desktop_capture.h"
#include "yukon/core/ac_device_chooser.h"
#include "yukon/core/ac_extension_shortcuts.h"
#include "yukon/core/ac_extension_view.h"
#include "yukon/core/ac_external_apps.h"
#include "yukon/core/ac_hooks.h"
#include "yukon/core/ac_host_visibility.h"
#include "yukon/core/ac_launch_switches.h"
#include "yukon/core/ac_lifetime.h"
#include "yukon/core/ac_main_delegate.h"
#include "yukon/core/ac_page_script.h"
#include "yukon/core/ac_permissions.h"
#include "yukon/core/ac_picture_in_picture.h"
#include "yukon/core/ac_video_upscaling.h"
#import "yukon/core/yukoncore_api_internal.h"
#import "yukon/core/yukoncore_internal.h"

extern "C" int ChromeMain(int argc, const char** argv);

namespace yukoncore {

id<YukonCoreEngineDelegate> __strong g_delegate;
YukonCoreEngine* __strong g_engine;

NSString* NS(const std::string& s) {
  return base::SysUTF8ToNSString(s);
}

NSString* NS(const std::u16string& s) {
  return base::SysUTF16ToNSString(s);
}

}

using yukoncore::g_delegate;

@protocol YukonCoreSessionEnding <NSObject>
@optional
- (void)engineSessionWillEnd;
- (void)engineShutdownWillBegin:(BOOL)sessionEnding;
@end
using yukoncore::g_engine;
using yukoncore::NS;

namespace {

class OffTheRecordRelease : public yukon::ProfileState {
 public:
  using ProfileState::ProfileState;

  base::CancelableOnceClosure pending;

 private:
  void Release() override { pending.Cancel(); }
};

void ReleaseOffTheRecordProfile(base::WeakPtr<Profile> profile) {
  if (!profile || yukoncore::IsProfileDying(profile.get()) ||
      !g_browser_process || g_browser_process->IsShuttingDown()) {
    return;
  }
  if (profile->IsPrimaryOTRProfileWithRegularParent() &&
      !profile->IsSystemProfile() &&
      !yukon::UsesBrowserOwnedPrivateProfileLifetime(profile.get())) {
    ProfileDestroyer::DestroyOTRProfileWhenAppropriate(profile.get());
  }
}

void ApplyAutoPictureInPicture(Profile* profile) {
  HostContentSettingsMapFactory::GetForProfile(profile)->SetDefaultContentSetting(
      ContentSettingsType::AUTO_PICTURE_IN_PICTURE,
      g_yukon_auto_picture_in_picture_off ? CONTENT_SETTING_BLOCK : CONTENT_SETTING_ALLOW);
}

void PrepareProfilePrefs(Profile* profile) {
  if (!profile || profile->IsOffTheRecord()) {
    return;
  }
  PrefService* prefs = profile->GetPrefs();
  if (prefs->FindPreference("session.restore_on_startup")) {
    prefs->SetInteger("session.restore_on_startup", 5);
  }
  if (prefs->FindPreference("download_bubble.partial_view_enabled")) {
    prefs->SetBoolean("download_bubble.partial_view_enabled", false);
  }
  ApplyAutoPictureInPicture(profile);
}

void RestoreAppWindows(Profile* profile) {
  if (g_browser_process->IsShuttingDown()) {
    return;
  }
  if (!profile || !profile->IsRegularProfile() ||
      yukoncore::BackgroundInstance() || yukoncore::TestInstance() ||
      profiles::IsProfileLocked(profile->GetPath())) {
    return;
  }
  static base::NoDestructor<std::set<base::FilePath>> restored;
  if (!restored->insert(profile->GetPath()).second) {
    return;
  }
  yukoncore::WindowHost::HoldStartingProfile(profile);
  SessionRestore::RestoreSession(profile, nullptr,
                                  SessionRestore::RESTORE_APPS, {});
}

class ProfilePrefsApplier : public ProfileManagerObserver {
 public:
  explicit ProfilePrefsApplier(ProfileManager* manager) {
    observation_.Observe(manager);
  }
  void OnProfileAdded(Profile* profile) override {
    PrepareProfilePrefs(profile);
    RestoreAppWindows(profile);
  }
  void OnProfileManagerDestroying() override { observation_.Reset(); }

 private:
  base::ScopedObservation<ProfileManager, ProfileManagerObserver> observation_{this};
};

void StartApplyingProfilePrefs() {
  ProfileManager* manager = g_browser_process->profile_manager();
  for (Profile* profile : manager->GetLoadedProfiles()) {
    PrepareProfilePrefs(profile);
  }
  static base::NoDestructor<ProfilePrefsApplier> applier(manager);
}

void NotifyShutdownWillBegin(BOOL session_ending) {
  id<YukonCoreEngineDelegate> delegate = g_delegate;
  if ([delegate respondsToSelector:@selector(engineShutdownWillBegin:)]) {
    [(id<YukonCoreSessionEnding>)delegate engineShutdownWillBegin:session_ending];
  }
}


}

namespace yukoncore {

namespace {

class MacDeletionHost : public yukon::ProfileDeletionHost {
 public:
  std::optional<std::string> FolderOnDisk(
      std::string_view app_folder) override {
    return std::string(app_folder);
  }
  void ReleaseProfile(Profile* profile) override {
    NoteProfileDeleting(profile);
    WindowHost::ReleaseProfileKeepAlives(profile);
  }
};

}

std::unique_ptr<yukon::ProfileDeletionHost> MacProfileDeletionHost() {
  return std::make_unique<MacDeletionHost>();
}

void OnEngineStarted() {
  if (g_browser_process->IsShuttingDown()) {
    return;
  }
  StartApplyingProfilePrefs();
  for (Profile* profile :
       g_browser_process->profile_manager()->GetLoadedProfiles()) {
    RestoreAppWindows(profile);
  }
  yukon::StartTabHistoryCleaner();
  yukon::InstallCliTabInterceptors();
  InstallPermissionPrompts();
  StartMediaCaptureObserver();
  InstallExternalAppPrompts();
  StartPictureInPictureObserver();
  StartHostVisibility();
  StartVideoUpscaling();
  [g_delegate engineDidStart];
}

int OnProfileAcquired() {
  id<YukonCoreEngineDelegate> delegate = g_delegate;
  if (![delegate respondsToSelector:@selector(engineDidAcquireProfileAtPath:)]) {
    return 0;
  }
  base::FilePath user_data_dir;
  if (!base::PathService::Get(chrome::DIR_USER_DATA, &user_data_dir)) {
    return 1;
  }
  return [delegate engineDidAcquireProfileAtPath:base::SysUTF8ToNSString(user_data_dir.value())];
}

void OnEngineShuttingDown() {
  StopVideoUpscaling();
  NotifyShutdownWillBegin(NO);
  CloseAllExtensionViews();
  WindowHost::CloseBrowserlessWindows();
  WindowHost::ReleaseAllProfileKeepAlives();
  [g_delegate engineWillShutDown];
}

void OnSessionEnding() {
  StopVideoUpscaling();
  NotifyShutdownWillBegin(YES);
  CloseAllExtensionViews();
  id<YukonCoreEngineDelegate> delegate = g_delegate;
  if ([delegate respondsToSelector:@selector(engineSessionWillEnd)]) {
    [(id<YukonCoreSessionEnding>)delegate engineSessionWillEnd];
    return;
  }
  [delegate engineWillShutDown];
}

}

extern "C" __attribute__((visibility("default"))) int YukonCoreMain(
    int argc,
    const char** argv) {
  return ChromeMain(argc, argv);
}

@implementation YukonCoreEngine

+ (int)runWithArgc:(int)argc
              argv:(const char**)argv
          delegate:(id<YukonCoreEngineDelegate>)delegate {
  bool is_browser = true;
  for (int i = 1; i < argc; ++i) {
    if (strncmp(argv[i], "--type=", 7) == 0) {
      is_browser = false;
    }
  }
  if (!is_browser) {
    return ChromeMain(argc, argv);
  }

  g_delegate = delegate;
  g_engine = [[YukonCoreEngine alloc] init];
  AppShortcutManager::SuppressShortcutsForTesting();

  WarmICloudKeychainAnswerForPrefDefaults();
  crypto::apple::KeychainV2::WarmTokenWatcher();
  int rv = ChromeMain(argc, argv);
  g_delegate = nil;
  return rv;
}

+ (YukonCoreEngine*)sharedEngine {
  return g_engine;
}

+ (BOOL)reportsProfileAcquisition {
  return YES;
}

- (YukonCoreProfile*)defaultProfile {
  Profile* profile = ProfileManager::GetLastUsedProfileIfLoaded();
  return profile ? [YukonCoreProfile wrapperFor:profile] : nil;
}

- (void)loadProfile:(NSString*)directoryName
         completion:(void (^)(YukonCoreProfile*))completion {
  ProfileManager* manager = g_browser_process->profile_manager();
  base::FilePath path =
      manager->user_data_dir().Append(base::SysNSStringToUTF8(directoryName));
  if (Profile* dying = yukoncore::DyingProfileAt(path)) {
    yukoncore::WhenProfileGone(dying, base::BindOnce(^{
                              [self loadProfile:directoryName completion:completion];
                            }));
    return;
  }
  Profile* loaded = manager->GetProfileByPath(path);
  if (yukon::IsProfileDeletionPending(path) ||
      (loaded && yukoncore::IsProfileDeleting(loaded))) {
    completion(nil);
    return;
  }
  yukon::LoadProfileUnlessDeleted(
      path, base::BindOnce(
                [](void (^completion)(YukonCoreProfile*), Profile* profile) {
                  completion(profile && !yukoncore::IsProfileDeleting(profile)
                                 ? [YukonCoreProfile wrapperFor:profile]
                                 : nil);
                },
                completion));
}

- (void)quit {
  yukoncore::QuitEngine();
}

- (NSString*)pageScript {
  const std::string& script = yukoncore::GetPageScript();
  return script.empty() ? nil : NS(script);
}

- (void)setPageScript:(NSString*)pageScript {
  yukoncore::SetPageScript(pageScript ? base::SysNSStringToUTF8(pageScript)
                                   : std::string());
}

+ (void)resolvePermission:(NSString*)requestId
                   result:(NSString*)result
                 remember:(BOOL)remember {
  yukoncore::ResolvePermission(base::SysNSStringToUTF8(requestId),
                            base::SysNSStringToUTF8(result), remember);
}

+ (void)startCasting:(int)dialogId sink:(NSString*)sinkId mode:(int)castMode {
  yukoncore::StartCasting(dialogId, base::SysNSStringToUTF8(sinkId), castMode);
}

+ (void)stopCasting:(int)dialogId route:(NSString*)routeId {
  yukoncore::StopCasting(dialogId, base::SysNSStringToUTF8(routeId));
}

+ (void)reservedShortcutsChanged {
  yukoncore::ReservedShortcutsChanged();
}

+ (void)setVideoUpscaling:(BOOL)enabled {
  yukoncore::SetVideoUpscalingEnabled(enabled);
}

+ (void)setVideoUpscalingTestConditions:(NSDictionary<NSString*, NSNumber*>*)conditions {
  NSNumber* on_battery = conditions[@"onBattery"];
  NSNumber* low_power = conditions[@"lowPower"];
  NSNumber* thermal = conditions[@"thermalPressure"];
  NSNumber* capturing = conditions[@"capturing"];
  yukoncore::SetVideoUpscalingTestConditions(
      on_battery ? std::optional<bool>(on_battery.boolValue) : std::nullopt,
      low_power ? std::optional<bool>(low_power.boolValue) : std::nullopt,
      thermal ? std::optional<bool>(thermal.boolValue) : std::nullopt,
      capturing ? std::optional<bool>(capturing.boolValue) : std::nullopt);
}

+ (NSDictionary<NSString*, id>*)videoUpscalingState {
  return yukoncore::VideoUpscalingState();
}

+ (void)setPictureInPictureClosePausesVideo:(BOOL)pauses {
  g_yukon_pip_close_pauses_video = pauses;
}

+ (void)setPictureInPictureGlass:(BOOL)glass {
  g_yukon_pip_glass = glass;
}

+ (void)setAutoPictureInPicture:(BOOL)enabled {
  g_yukon_auto_picture_in_picture_off = !enabled;
  for (Profile* profile : g_browser_process->profile_manager()->GetLoadedProfiles()) {
    if (!profile->IsOffTheRecord()) {
      ApplyAutoPictureInPicture(profile);
    }
  }
}

+ (void)terminateCastRoute:(NSString*)routeId {
  yukoncore::TerminateCastRoute(base::SysNSStringToUTF8(routeId));
}

+ (void)closeCastDialog:(int)dialogId {
  yukoncore::CloseCastDialog(dialogId);
}

+ (void)selectDevice:(int)chooserId index:(int)index {
  yukoncore::SelectDevice(chooserId, index);
}

+ (void)cancelDeviceChooser:(int)chooserId {
  yukoncore::CancelDeviceChooser(chooserId);
}

+ (void)refreshDeviceChooser:(int)chooserId {
  yukoncore::RefreshDeviceChooser(chooserId);
}

+ (void)openDeviceChooserSettings:(int)chooserId {
  yukoncore::OpenDeviceChooserSettings(chooserId);
}

+ (void)resolveExtensionInstallPrompt:(NSString*)requestId accepted:(BOOL)accepted {
  yukoncore::ResolveExtensionInstallPrompt(base::SysNSStringToUTF8(requestId), accepted);
}

- (void)releaseProfile:(YukonCoreProfile*)profile {
  Profile* chrome_profile = profile.chromeProfile;
  if (!chrome_profile || !chrome_profile->IsOffTheRecord()) {
    return;
  }
  auto& pending = yukon::StateFor<OffTheRecordRelease>(chrome_profile).pending;
  pending.Reset(base::BindOnce(&ReleaseOffTheRecordProfile,
                              chrome_profile->GetWeakPtr()));
  content::GetUIThreadTaskRunner({})->PostNonNestableTask(FROM_HERE,
                                                       pending.callback());
}

+ (void)allowDesktopCapture:(NSString*)sourceId
                        tab:(YukonCoreTab*)tab
                      frame:(NSString*)frameId
                     origin:(NSString*)origin
                      audio:(NSString*)audio {
  yukoncore::AllowDesktopCapture(tab.contents, base::SysNSStringToUTF8(sourceId ?: @""),
                              base::SysNSStringToUTF8(frameId ?: @""),
                              base::SysNSStringToUTF8(origin ?: @""),
                              base::SysNSStringToUTF8(audio ?: @""));
}

+ (BOOL)pagesPickDisplayMedia {
  return yukoncore::PagesPickDisplayMedia();
}

+ (void)setPagesPickDisplayMedia:(BOOL)pagesPick {
  yukoncore::SetPagesPickDisplayMedia(pagesPick);
}

+ (BOOL)nativeDisplayPicker {
  return yukoncore::IsNativeDisplayPickerAvailable();
}

+ (void)pickNativeDisplaySource:(BOOL)window
                     completion:(void (^)(NSString* _Nullable sourceId))completion {
  yukoncore::PickNativeDisplaySource(
      window, base::BindOnce(
                  [](void (^completion)(NSString*), std::string source) {
                    completion(source.empty() ? nil : base::SysUTF8ToNSString(source));
                  },
                  completion));
}

+ (void)closeNativeDisplaySource:(NSString*)sourceId {
  if (!sourceId.length) {
    return;
  }
  yukoncore::CloseNativeDisplaySource(base::SysNSStringToUTF8(sourceId));
}

+ (NSDictionary<NSString*, NSNumber*>*)desktopCaptureAudio {
  return @{
    @"system" : @(yukoncore::IsDesktopCaptureSystemAudioSupported()),
    @"application" : @(yukoncore::IsDesktopCaptureApplicationAudioSupported()),
  };
}

+ (NSArray<NSDictionary*>*)testExternalLaunches {
  return yukoncore::TestExternalLaunches();
}

+ (NSArray<NSDictionary*>*)testChooserEvents {
  return yukoncore::TestChooserEvents();
}

+ (void)resolveExternalApp:(NSString*)requestId open:(BOOL)open remember:(BOOL)remember {
  yukoncore::ResolveExternalApp(base::SysNSStringToUTF8(requestId), open, remember);
}

- (void)offTheRecordProfileFor:(YukonCoreProfile*)profile
                    completion:(void (^)(YukonCoreProfile*, NSString*))completion {
  Profile* original = profile.chromeProfile;
  if (!original || original->IsOffTheRecord()) {
    completion(nil, original ? @"not a regular profile" : @"the profile went");
    return;
  }
  Profile* current = original->GetPrimaryOTRProfile(false);
  if (current && yukoncore::IsProfileDying(current)) {
    yukoncore::WhenProfileGone(current, base::BindOnce(^{
                              [self offTheRecordProfileFor:profile completion:completion];
                            }));
    return;
  }
  if (current) {
    if (auto* release = yukon::ExistingStateFor<OffTheRecordRelease>(current)) {
      release->pending.Cancel();
    }
  }
  YukonCoreProfile* otr =
      [YukonCoreProfile wrapperFor:original->GetPrimaryOTRProfile(true)];
  completion(otr, otr ? nil : @"Chrome is destroying it");
}

- (NSString*)keepAliveState {
  std::ostringstream out;
  out << *KeepAliveRegistry::GetInstance()
      << " trying_to_quit=" << browser_shutdown::IsTryingToQuit();
  return NS(out.str());
}

- (NSString*)pictureInPictureCloses {
  return NS(yukoncore::PictureInPictureCloseRecord());
}

- (NSString*)chromiumVersion {
  return NS(std::string(version_info::GetVersionNumber()));
}

@end
