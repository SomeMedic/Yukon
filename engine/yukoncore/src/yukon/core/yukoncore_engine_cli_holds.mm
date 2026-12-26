#import "yukon/core/public/YukonCore.h"

#include <vector>

#include "yukon/core/ac_discard_veto.h"
#include "base/time/time.h"
#include "content/public/browser/web_contents.h"
#import "yukon/core/yukoncore_internal.h"

@implementation YukonCoreEngine (CliHolds)

+ (NSInteger)holdTabsForCli:(NSArray<YukonCoreTab*>*)tabs
                      until:(NSArray<NSNumber*>*)untilMs
                       live:(NSArray<NSNumber*>*)live
                     marked:(NSMutableIndexSet*)marked {
  std::vector<yukoncore::CliHold> held;
  for (NSUInteger i = 0; i < tabs.count && i < untilMs.count; ++i) {
    held.push_back({tabs[i].contents,
                    base::Time::FromMillisecondsSinceUnixEpoch(
                        untilMs[i].doubleValue),
                    i < live.count && live[i].boolValue});
  }
  const std::vector<bool> placed = yukoncore::SetCliHeldTabs(held);
  for (size_t i = 0; i < placed.size(); ++i) {
    if (placed[i]) {
      [marked addIndex:i];
    }
  }
  return yukoncore::TakeCliHoldVetoes();
}

@end
