#ifndef YUKON_LINUX_AC_LINUX_TAB_SLEEP_H_
#define YUKON_LINUX_AC_LINUX_TAB_SLEEP_H_

#include <optional>
#include <vector>

#include "yukon/desktop/ac_desktop_sleep_core.h"
#include "base/values.h"

namespace content {
class WebContents;
}

namespace yukoncore {

inline constexpr int kLinuxSleepUnavailable = yukon::desktop::kDesktopSleepUnavailable;
inline constexpr int kLinuxKeptByPostedDocument = yukon::desktop::kDesktopKeptByPostedDocument;
inline constexpr int kLinuxKeptByBeforeUnload = yukon::desktop::kDesktopKeptByBeforeUnload;
inline constexpr int kLinuxKeptByDownload = yukon::desktop::kDesktopKeptByDownload;
inline constexpr int kLinuxKeptByLiveConnection = yukon::desktop::kDesktopKeptByLiveConnection;
inline constexpr int kLinuxKeptByWebLock = yukon::desktop::kDesktopKeptByWebLock;
inline constexpr int kLinuxKeptByIndexedDBLock = yukon::desktop::kDesktopKeptByIndexedDBLock;
inline constexpr int kLinuxSleptPastSoftKeeps = yukon::desktop::kDesktopSleptPastSoftKeeps;
inline constexpr double kLinuxSleepLongestHiddenSeconds = 7 * 24 * 60 * 60;

struct LinuxTabKeptAwake {
  bool posted_document = false;
  bool before_unload = false;
  bool download = false;
  bool live_connection = false;
  bool web_lock = false;
  bool indexed_db_lock = false;
};

std::vector<int> LinuxKeptAwakeCodes(const LinuxTabKeptAwake& kept_awake);
std::optional<double> ParseLinuxSleepSeconds(const base::ListValue& args);
base::ListValue SleepLinuxTabIfHidden(content::WebContents* contents, double seconds, const LinuxTabKeptAwake& kept_awake = {});
base::ListValue SleepLinuxTabIfUnused(content::WebContents* contents, double seconds, const LinuxTabKeptAwake& kept_awake);

}

#endif
