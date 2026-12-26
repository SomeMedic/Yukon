#import "YukonPictureInPictureInternal.h"
#import "YukonPiPThrowMath.h"
#import "ACPiPHost.h"

namespace {

BOOL WhereTheThrowMathsMayPutIt(YukonPiPController *controller, NSRect rect) {
  const auto screens = yukon_pip::ThrowScreens();
  if (screens.empty()) return NO;
  const auto placed = yukon_pip::ThrowRect(rect);
  if (yukon_pip_throw::Shortfall(placed, screens.data(), (int)screens.size()) <= 1e-9) return YES;
  return controller.stashedEdge != YukonPiPEdgeNone &&
         yukon_pip_throw::StillPeeks(placed, yukon_pip::kPeek, screens.data(), (int)screens.size());
}

}

@implementation YukonPiPController (Placement)

+ (void)installPlacementHooks {
  SEL constrain = @selector(constrainFrameRect:toScreen:);
  yukon_runtime::ReplaceMethod(NSClassFromString(@"NativeWidgetMacFramelessNSWindow"), constrain, ^id(IMP original) {
    return ^NSRect(NSWindow *window, NSRect rect, NSScreen *screen) {
      YukonPiPController *controller = [YukonPiPController forWindow:window];
      if (controller && WhereTheThrowMathsMayPutIt(controller, rect)) return rect;
      return ((NSRect (*)(id, SEL, NSRect, NSScreen *))original)(window, constrain, rect, screen);
    };
  });
}

@end
