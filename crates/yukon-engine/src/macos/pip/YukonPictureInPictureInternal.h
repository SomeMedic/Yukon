#import "ACPiPHost.h"
#import "YukonPiPThrowMath.h"
#import "YukonPiPGestureLog.h"

#include <vector>

@interface NSWindow (YukonPreventsActivation)
- (void)_setPreventsActivation:(BOOL)prevents;
- (BOOL)_preventsActivation;
- (NSInteger)_resizeDirectionForMouseLocation:(NSPoint)location;
- (BOOL)_isNonactivatingPanel;
@end

namespace yukon_pip {

constexpr CGFloat kPeek = 28;
constexpr CGFloat kReturnMargin = 16;
constexpr CGFloat kButtonMargin = 12, kButtonSize = 28;
constexpr CFTimeInterval kCornerBendDuration = 0.2;

void StyleVideoClip(CALayer *layer);

}

typedef NS_ENUM(NSInteger, YukonPiPEdge) { YukonPiPEdgeNone = 0, YukonPiPEdgeLeft = -1, YukonPiPEdgeRight = 1 };

@interface YukonPiPHandle : NSView
@property (nonatomic) BOOL hovered;
@property (nonatomic) YukonPiPEdge edge;
@end

@interface YukonPiPOverlay : NSView
- (void)setCaptionText:(NSString *)text;
@property (nonatomic, readonly) YukonPiPHandle *handle;
@end

@interface YukonPiPResizeCursor : NSObject
@property (nonatomic, readonly) BOOL showing;
@property (nonatomic) BOOL enabled;
- (instancetype)initWithWindow:(NSWindow *)window view:(NSView *)view;
- (void)detach;
- (BOOL)follow:(NSPoint)pointInWindow;
- (NSDictionary *)resizeStarted;
- (NSDictionary *)probe;
@end

@interface YukonPiPController : NSObject
@property (nonatomic, readonly) NSWindow *window;
@property (nonatomic, weak) ACPiPSource *view;
@property (nonatomic, copy) NSString *host;
@property (nonatomic, readonly) YukonPiPOverlay *overlay;
@property (nonatomic, readonly) YukonPiPResizeCursor *resizeCursor;
@property (nonatomic, readonly) YukonPiPEdge stashedEdge;
@property (nonatomic) BOOL keepOnTop;
+ (instancetype)forWindow:(NSWindow *)window;
- (instancetype)initWithWindow:(NSWindow *)window;
- (void)roundCorners;
- (CGFloat)cornerRadius;
- (void)backToTab;
- (void)backToTabFromDoubleClick;
- (void)unstash;
- (NSMenu *)menu;
- (void)stopMotion;
- (void)abandonSwipe;
- (NSScreen *)gestureHome;
- (NSDictionary *)throwInfo;
@end

@interface YukonPiPController () {
  NSWindow *_window;
  __weak ACPiPSource *_view;
  NSString *_host;
  YukonPiPOverlay *_overlay;
  YukonPiPResizeCursor *_resizeCursor;
  YukonPiPEdge _stashedEdge;
  YukonPiPEdge _pulledFrom;
  __weak NSScreen *_pulledFromScreen;
  NSRect _pullStart;
  BOOL _keepOnTop;
  NSMutableArray *_observers;
  id _spaceObserver;
  id _contrastObserver;
  NSTimer *_slide;
  BOOL _animating;
  BOOL _sawDrag;
  BOOL _swiping;
  NSPoint _swipeGrab;
  NSPoint _swipeLastDelta;
  NSPoint _swipePointer;
  CFTimeInterval _swipeBeganAt;
  NSTimeInterval _swipeLastAt;
  BOOL _awaitingMomentum;
  NSRect _swipePlaced;
  NSRect _swipeStart;
  BOOL _dragging;
  BOOL _dragMoving;
  NSPoint _dragGrab;
  NSPoint _dragFrom;
  NSTimeInterval _dragBeganAt;
  ACPiPStamp *_dragStamp;
  ACPiPStamp *_swipeStamp;
  ACPiPStamp *_placementStamp;
  NSInteger _dragOffCursor;
  double _dragMaxOff;
  double _dragSlowestMove;
  NSMutableArray *_dragTrace;
  std::vector<yukon_pip_throw::Sample> _dragSamples;
  __weak NSScreen *_dragHome;
  NSDictionary *_lastDrag;
  NSDictionary *_lastRelease;
  NSDictionary *_lastSkip;
  NSInteger _skips;
  NSDictionary *_lastSwipe;
  NSMutableDictionary *_lastThrow;
  __weak NSScreen *_lastScreen;
  __weak NSScreen *_swipeHome;
  __weak NSScreen *_stashScreen;
}
- (BOOL)acceptsInput;
- (void)detach;
- (void)toggleKeepOnTop:(id)sender;
- (void)backToTabFromMenu:(id)sender;
- (void)windowMoved;
- (void)fitCorners:(BOOL)animated;
- (void)restyleVideoClip;
- (void)bendCornersTo:(CGFloat)radius animated:(BOOL)animated;
- (void)screenChanged;
- (NSScreen *)homeScreen;
- (YukonPiPEdge)edgeBeyond;
- (BOOL)throwFrom:(NSPoint)grab velocity:(NSPoint)velocity;
- (void)throwTo:(NSRect)target velocity:(NSPoint)velocity corner:(int)corner;
- (void)settle;
- (void)rescueIfLost;
- (NSRect)frameStashedAt:(YukonPiPEdge)edge;
- (void)stashAt:(YukonPiPEdge)edge;
- (void)animateTo:(NSRect)target;
- (void)swipeBegan:(NSEvent *)event;
- (void)moveBy:(yukon_pip_throw::Point)delta;
- (void)swipeMoved:(NSEvent *)event;
- (void)swipeEnded:(NSEvent *)event cancelled:(BOOL)cancelled;
- (NSRect)leaveTuckIfPulledOut:(NSPoint)velocity;
- (NSRect)leaveTuckAt:(YukonPiPEdge)edge on:(NSRect)visible velocity:(NSPoint)velocity;
- (BOOL)settleIntoCornerPulledInto:(NSPoint)velocity;
- (YukonPiPEdge)edgeFlickedPast:(NSPoint)velocity;
- (void)reportRelease:(NSString *)outcome stamp:(ACPiPStamp *)stamp;
- (void)swipeCoasted:(NSEvent *)event;
- (void)endMomentumWait;
- (YukonPiPEdge)edgeBeyondFor:(NSRect)frame;
- (void)setStashedEdge:(YukonPiPEdge)edge;
- (void)dragReleasedAt:(NSPoint)pointer velocity:(NSPoint)velocity;
@end

@interface YukonPiPController (Spaces)
- (void)activeSpaceChanged;
@end

@interface YukonPiPController (Workspaces)
+ (void)installWorkspaceHooks;
@end

@interface YukonPiPController (Placement)
+ (void)installPlacementHooks;
@end

@interface YukonPiPController (ResizeCursor)
- (void)resizeStarted;
@end

@interface YukonPiPController (Swipe)
+ (BOOL)handleSwipe:(NSEvent *)event;
+ (void)abandonSwipeOn:(NSWindow *)window;
- (void)dragBegan:(NSEvent *)event;
- (void)followPointer:(NSEvent *)event;
- (void)dragMoved:(NSEvent *)event;
- (void)dragEnded:(NSEvent *)event;
- (void)unstashFromHandle;
- (void)devSwipe:(NSArray<NSString *> *)args;
- (void)devDrag:(NSArray<NSString *> *)args;
@end

@interface YukonPiPController (Skip)
- (BOOL)skipBy:(double)seconds at:(NSPoint)point clickCount:(NSInteger)clickCount;
- (BOOL)skipDraggedBy:(double)seconds at:(NSPoint)point clickCount:(NSInteger)clickCount;
- (BOOL)skipBy:(double)seconds at:(NSPoint)point clickCount:(NSInteger)clickCount stamp:(ACPiPStamp *)stamp;
- (NSDictionary *)skipInfo;
@end

@interface YukonPiPZoom : NSObject
+ (BOOL)zooms:(NSWindow *)window;
+ (instancetype)forWindow:(NSWindow *)window;
+ (BOOL)enabled;
+ (BOOL)beginEdgeResize:(NSWindow *)window event:(NSEvent *)event;
+ (BOOL)continueEdgeResize:(NSEvent *)event;
+ (BOOL)edgeResizing;
+ (void)devPinch:(NSWindow *)window args:(NSArray<NSString *> *)args;
+ (NSDictionary *)devPinchStats:(NSWindow *)window;
+ (NSString *)devStandInWindow:(NSWindow *)window;
- (void)pinchBegan;
- (void)pinchBy:(double)factor at:(NSPoint)pointer;
- (void)pinchEnded;
- (void)cancelStandIn;
- (void)zoomBy:(double)factor at:(NSPoint)pointer ease:(BOOL)ease;
- (NSInteger)standInNumber;
- (NSInteger)pinchSession;
- (NSRect)shownFrame;
- (void)notePinchUnfocused:(BOOL)unfocused fromOtherApp:(BOOL)fromOtherApp;
@end

@interface YukonPiPZoom (Routing)
+ (BOOL)handle:(NSEvent *)event;
+ (BOOL)handleFromOtherApp:(NSEvent *)event;
+ (BOOL)anyZoomable;
+ (NSWindow *)windowUnder:(NSPoint)pointer;
+ (NSArray<NSDictionary *> *)devWindowsAt:(NSPoint)pointer;
+ (NSDictionary *)devLastPinch;
+ (void)yieldPinchOn:(NSWindow *)window;
+ (void)finishPendingPinch;
+ (void)dropStandInOn:(NSWindow *)window;
@end

namespace yukon_pip {

extern NSString *const kZoomDefault;
extern const void *const kZoomKey;
void CancelPressOn(NSWindow *window);
BOOL IsChromeFloatingWindow(NSWindow *window);
BOOL IsChromeVideoPictureInPicture(NSWindow *window);
BOOL IsChromeDocumentPictureInPicture(NSWindow *window);
BOOL IsPictureInPictureWindow(NSWindow *window);
BOOL SightWaitsForFocus();
BOOL PressHeldOverPictureInPicture();
void NoteDocumentPress(NSEvent *event);
BOOL DocumentJustPressed();
BOOL JoinsFullScreenSpaces(NSWindow *window);
void JoinFullScreenSpaces(NSWindow *window);
void FloatOverActiveSpace(NSWindow *window);
NSScreen *ScreenFor(NSRect frame);
void PreventActivation(NSWindow *window);
BOOL PreventsActivation(NSWindow *window);
extern NSInteger gActivations;
void MarkBackToTabActivation();
BOOL ConsumeBackToTabActivation();
BOOL ActivateApp(NSString *why);
void ActivateWithOnlyPictureInPicture(YukonPiPController *controller, BOOL move);
BOOL ActiveOnlyForPictureInPicture();
BOOL ThrowEnabled();
NSPoint PointerOf(NSEvent *event);
void PinchFromOtherApp(NSEvent *event);
BOOL FollowsPinchesFromOtherApps();
yukon_pip_throw::Rect ThrowRect(NSRect r);
int ScreenIndex(NSScreen *screen);
std::vector<yukon_pip_throw::Screen> ThrowScreens();

}
