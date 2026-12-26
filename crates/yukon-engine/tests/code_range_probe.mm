#import <Foundation/Foundation.h>

@interface YukonProbeWindow : NSObject
@end

@implementation YukonProbeWindow
@end

extern "C" __attribute__((noinline, disable_tail_calls)) bool YukonProbeCallsBack(bool (*callback)(void)) {
  const bool seen = callback();
  return seen;
}
