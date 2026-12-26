#ifndef YUKON_WIN_KEPT_PAGES_H_
#define YUKON_WIN_KEPT_PAGES_H_

#include <optional>
#include <string_view>
#include <vector>

#include "yukon/desktop/ac_desktop_sleep_core.h"
#include "base/auto_reset.h"

namespace performance_manager {
class PageNode;
}

namespace performance_manager::policies {
extern bool (*g_yukon_keeps_page)(const PageNode* page_node);
}

namespace yukon_win {

inline constexpr int kAnswersForm =
    yukon::desktop::kDesktopKeptByPostedDocument;
inline constexpr int kRunsDownload = yukon::desktop::kDesktopKeptByDownload;
inline constexpr int kOpensLivePage = yukon::desktop::kDesktopKeptByOpenedPage;
inline constexpr int kUnsavedAfterUse =
    yukon::desktop::kDesktopKeptByBeforeUnload;
inline constexpr int kHoldsWebLock = yukon::desktop::kDesktopKeptByWebLock;
inline constexpr int kHoldsBlockingIndexedDBLock =
    yukon::desktop::kDesktopKeptByIndexedDBLock;
inline constexpr int kLiveConnection = yukon::desktop::kDesktopKeptByLiveWebRTC;
inline constexpr int kInspectedByAnotherClient =
    yukon::desktop::kDesktopKeptByDevToolsClient;

std::vector<int> KeptBy(const performance_manager::PageNode* page);

void AskBeforeDiscards();

class OwnReasonsPausedForSleepQuestion {
 public:
  explicit OwnReasonsPausedForSleepQuestion(std::string_view method) {
    if (method == "sleepIfHidden" || method == "sleepIfUnused") {
      paused_.emplace(&performance_manager::policies::g_yukon_keeps_page,
                      nullptr);
    }
  }

 private:
  std::optional<base::AutoReset<bool (*)(const performance_manager::PageNode*)>>
      paused_;
};

}

#endif
