#import <AppKit/AppKit.h>

#define YUKONCORE_EXPORT __attribute__((visibility("default")))

NS_ASSUME_NONNULL_BEGIN

@class YukonCoreEngine;
@class YukonCoreProfile;
@class YukonCoreTab;
@class YukonCoreWindow;

@protocol YukonCoreEngineDelegate <NSObject>
- (void)engineDidStart;
- (void)engineWillShutDown;
- (void)engineQuitCancelled;
- (nullable YukonCoreWindow*)engineWindowForNewBrowserOfProfile:(YukonCoreProfile*)profile
                                                        type:(NSString*)type;
- (void)engine:(YukonCoreEngine*)engine
    permissionRequest:(NSDictionary<NSString*, id>*)request
                  tab:(YukonCoreTab*)tab;
- (void)engine:(YukonCoreEngine*)engine permissionRequestDismissed:(NSString*)requestId;
- (void)engine:(YukonCoreEngine*)engine
    extensionSidePanel:(NSDictionary<NSString*, id>*)panel
                   tab:(YukonCoreTab*)tab;
- (BOOL)engine:(YukonCoreEngine*)engine
    extensionActionPopup:(NSDictionary<NSString*, id>*)popup
                     tab:(YukonCoreTab*)tab;
- (BOOL)engine:(YukonCoreEngine*)engine
    extensionActionShortcut:(NSDictionary<NSString*, id>*)shortcut
                        tab:(YukonCoreTab*)tab;
- (BOOL)engineIsReservedKeyEvent:(NSEvent*)event;
- (BOOL)engineIsReservedKey:(NSString*)key
               unshiftedKey:(NSString*)unshiftedKey
                  modifiers:(NSEventModifierFlags)modifiers;
- (void)engine:(YukonCoreEngine*)engine
    extensionInstallPrompt:(NSDictionary<NSString*, id>*)prompt
                   profile:(YukonCoreProfile*)profile
                       tab:(nullable YukonCoreTab*)tab;
- (void)engine:(YukonCoreEngine*)engine
    extensionInstallFailed:(NSString*)message
                       tab:(nullable YukonCoreTab*)tab;
- (void)engine:(YukonCoreEngine*)engine
    deviceChooser:(NSDictionary<NSString*, id>*)chooser
              tab:(YukonCoreTab*)tab;
- (void)engine:(YukonCoreEngine*)engine
    castDialog:(NSDictionary<NSString*, id>*)dialog
           tab:(YukonCoreTab*)tab;
- (void)engine:(YukonCoreEngine*)engine
    castRoutes:(NSArray<NSDictionary<NSString*, NSString*>*>*)routes
       profile:(YukonCoreProfile*)profile;
@optional
- (int)engineDidAcquireProfileAtPath:(NSString*)userDataDir;
@end

YUKONCORE_EXPORT
@interface YukonCoreEngine : NSObject
+ (int)runWithArgc:(int)argc
              argv:(const char* _Nonnull* _Nonnull)argv
          delegate:(id<YukonCoreEngineDelegate>)delegate;
@property(class, readonly, nullable) YukonCoreEngine* sharedEngine;
@property(class, readonly) BOOL reportsProfileAcquisition;

@property(readonly) YukonCoreProfile* defaultProfile;
- (void)loadProfile:(NSString*)directoryName
         completion:(void (^)(YukonCoreProfile* _Nullable profile))completion;
- (void)quit;
@property(nonatomic, copy, nullable) NSString* pageScript;
+ (void)resolvePermission:(NSString*)requestId
                   result:(NSString*)result
                 remember:(BOOL)remember;
+ (void)resolveExtensionInstallPrompt:(NSString*)requestId accepted:(BOOL)accepted;
+ (void)startCasting:(int)dialogId sink:(NSString*)sinkId mode:(int)castMode;
+ (void)stopCasting:(int)dialogId route:(NSString*)routeId;
+ (void)closeCastDialog:(int)dialogId;
+ (void)terminateCastRoute:(NSString*)routeId;
+ (void)setAutoPictureInPicture:(BOOL)enabled;
+ (void)setPictureInPictureClosePausesVideo:(BOOL)pauses;
+ (void)setPictureInPictureGlass:(BOOL)glass;
+ (void)setVideoUpscaling:(BOOL)enabled;
+ (void)setVideoUpscalingTestConditions:(NSDictionary<NSString*, NSNumber*>*)conditions;
@property(class, readonly) NSDictionary<NSString*, id>* videoUpscalingState;
+ (void)reservedShortcutsChanged;
+ (void)selectDevice:(int)chooserId index:(int)index;
+ (void)cancelDeviceChooser:(int)chooserId;
+ (void)refreshDeviceChooser:(int)chooserId;
+ (void)openDeviceChooserSettings:(int)chooserId;
- (void)releaseProfile:(YukonCoreProfile*)profile;
+ (void)resolveExternalApp:(NSString*)requestId open:(BOOL)open remember:(BOOL)remember;
@property(class, readonly) NSArray<NSDictionary*>* testExternalLaunches;
@property(class, readonly) NSArray<NSDictionary*>* testChooserEvents;
+ (void)allowDesktopCapture:(NSString*)sourceId
                        tab:(YukonCoreTab*)tab
                      frame:(nullable NSString*)frameId
                     origin:(nullable NSString*)origin
                      audio:(nullable NSString*)audio;
@property(class, readonly) NSDictionary<NSString*, NSNumber*>* desktopCaptureAudio;
@property(class) BOOL pagesPickDisplayMedia;
@property(class, readonly) BOOL nativeDisplayPicker;
+ (void)pickNativeDisplaySource:(BOOL)window
                     completion:(void (^)(NSString* _Nullable sourceId))completion;
+ (void)closeNativeDisplaySource:(NSString*)sourceId;
- (void)offTheRecordProfileFor:(YukonCoreProfile*)profile
                    completion:(void (^)(YukonCoreProfile* _Nullable offTheRecord,
                                         NSString* _Nullable error))completion;
@property(readonly) NSString* chromiumVersion;
@property(readonly) NSString* keepAliveState;
@property(readonly) NSString* pictureInPictureCloses;
@end

@interface YukonCoreEngine (IdleProfiles)
- (nullable NSString*)sleepIdleProfile:(YukonCoreProfile*)profile
                           hostedTabs:(NSArray<YukonCoreTab*>*)tabs;
- (NSString*)unloadIdleProfile:(YukonCoreProfile*)profile;
@end

@interface YukonCoreEngine (CliHolds)
+ (NSInteger)holdTabsForCli:(NSArray<YukonCoreTab*>*)tabs
                      until:(NSArray<NSNumber*>*)untilMs
                       live:(NSArray<NSNumber*>*)live
                     marked:(NSMutableIndexSet*)marked;
@end

YUKONCORE_EXPORT
@interface YukonCoreProfile : NSObject
@property(readonly) NSString* name;
@property(readonly) NSString* path;
@property(readonly) BOOL offTheRecord;
@property(readonly) BOOL destroyed;
- (nullable NSString*)loadComponentExtension:(NSString*)path;
- (void)warmSpareRenderer;
- (void)holdNavigationsUntilRulesetsOf:(NSString*)extensionId;
- (BOOL)holdNavigationsUntilRulesetsOf:(NSString*)extensionId renew:(BOOL)renew;
- (void)releaseNavigationHold:(NSString*)reason;
- (void)releaseNavigationHoldReady;
- (void)watchCastRoutes;
@property BOOL passwordsOffered;
@property BOOL addressesAutofilled;
@property BOOL cardsAutofilled;
@property BOOL preloadPages;
- (void)clearBrowsingData:(NSArray<NSString*>*)types
                    since:(nullable NSDate*)since
               completion:(nullable void (^)(void))completion;
- (void)clearContainer:(NSString*)container
                 types:(NSArray<NSString*>*)types
               sinceMs:(double)sinceMs
               untilMs:(double)untilMs
                origin:(nullable NSString*)origin
            completion:(void (^)(BOOL))completion;
- (void)deleteContainer:(NSString*)container
             completion:(void (^)(BOOL))completion;
@end

@interface YukonCoreProfile (Icons)
- (void)fetchIcon:(NSString*)url
         maxBytes:(NSUInteger)maxBytes
       completion:(void (^)(NSData* _Nullable body))completion;
@end

typedef NS_ENUM(NSInteger, YukonCoreAdoption) {
  YukonCoreAdoptionRefused,
  YukonCoreAdoptionAdopted,
  YukonCoreAdoptionBusy,
};

@protocol YukonCoreWindowDelegate <NSObject>
@optional
- (void)window:(YukonCoreWindow*)window
    didInsertTab:(YukonCoreTab*)tab
          opener:(nullable YukonCoreTab*)opener
     disposition:(NSString*)disposition;
- (void)window:(YukonCoreWindow*)window didRemoveTab:(YukonCoreTab*)tab;
- (void)window:(YukonCoreWindow*)window didActivateTab:(YukonCoreTab*)tab;
- (void)window:(YukonCoreWindow*)window
    devToolsDidChangeForTab:(YukonCoreTab*)tab
                       view:(nullable NSView*)devToolsView;
- (void)window:(YukonCoreWindow*)window
                    tab:(YukonCoreTab*)tab
    didChangeFullscreen:(BOOL)fullscreen;
- (void)window:(YukonCoreWindow*)window
    passwordPrompt:(NSDictionary<NSString*, id>*)prompt
            forTab:(YukonCoreTab*)tab;
- (void)window:(YukonCoreWindow*)window
    autofillPrompt:(NSDictionary<NSString*, id>*)prompt
            forTab:(YukonCoreTab*)tab;
- (void)window:(YukonCoreWindow*)window showRequestedActive:(BOOL)active;
- (BOOL)windowShouldClose:(YukonCoreWindow*)window;
- (void)windowDidCancelClose:(YukonCoreWindow*)window;
- (void)windowCanTakeTabs:(YukonCoreWindow*)window;
- (void)window:(YukonCoreWindow*)window
    confirmCloseWithDownloads:(int)count
                   completion:(void (^)(BOOL closeAnyway))completion;
- (BOOL)window:(YukonCoreWindow*)window preHandleKeyEvent:(NSEvent*)event;
- (BOOL)window:(YukonCoreWindow*)window handleKeyEvent:(NSEvent*)event;
@end

YUKONCORE_EXPORT
@interface YukonCoreWindow : NSObject
+ (BOOL)isChromeFramelessWindow:(NSWindow*)window;
- (instancetype)initWithContentRect:(NSRect)rect;
@property(readonly) NSWindow* window;
@property(readonly) NSView* hostView;
@property(weak, nullable) id<YukonCoreWindowDelegate> delegate;

- (YukonCoreTab*)openTab:(NSString*)url
              profile:(YukonCoreProfile*)profile
           foreground:(BOOL)foreground;
- (nullable YukonCoreTab*)openTab:(NSString*)url
                       profile:(YukonCoreProfile*)profile
                    foreground:(BOOL)foreground
                     container:(NSString*)container;
- (nullable YukonCoreTab*)openExtensionView:(NSString*)url
                                 profile:(YukonCoreProfile*)profile
                                    kind:(NSString*)kind;
@property(nonatomic, nullable) YukonCoreProfile* activeProfile;
- (void)activateTab:(YukonCoreTab*)tab;
- (NSArray<YukonCoreTab*>*)tabsForProfile:(YukonCoreProfile*)profile;
- (int)chromeWindowIdForProfile:(YukonCoreProfile*)profile;
- (BOOL)executeChromeCommand:(int)commandId profile:(YukonCoreProfile*)profile;
- (void)showInactive;
@property(nonatomic) BOOL actedFullScreen;
- (void)close;

- (void)prepareProfile:(YukonCoreProfile*)profile;
- (YukonCoreAdoption)adoptTab:(YukonCoreTab*)tab;
- (YukonCoreAdoption)canAdoptTab:(YukonCoreTab*)tab;
- (nullable YukonCoreTab*)restoreTab:(nullable NSString*)state
                          profile:(YukonCoreProfile*)profile
                       foreground:(BOOL)foreground;
- (nullable YukonCoreTab*)restoreTab:(nullable NSString*)state
                          profile:(YukonCoreProfile*)profile
                       foreground:(BOOL)foreground
                       container:(NSString*)container;
- (nullable YukonCoreTab*)duplicateTab:(YukonCoreTab*)source
                            profile:(YukonCoreProfile*)profile
                         foreground:(BOOL)foreground;
- (nullable YukonCoreTab*)duplicateTab:(YukonCoreTab*)source
                               profile:(YukonCoreProfile*)profile
                            foreground:(BOOL)foreground
                            container:(NSString*)container;
- (void)placeTab:(YukonCoreTab*)tab index:(int)index pinned:(BOOL)pinned;
@property(nonatomic) BOOL internal;
@property(nonatomic) BOOL automation;
@end

@protocol YukonCoreTabDelegate <NSObject>
@optional
- (void)tabDidChangeTitle:(YukonCoreTab*)tab;
- (void)tabDidChangeURL:(YukonCoreTab*)tab;
- (void)tabDidChangeLoading:(YukonCoreTab*)tab;
- (void)tabDidChangeProgress:(YukonCoreTab*)tab;
- (void)tabDidChangeFavicon:(YukonCoreTab*)tab;
- (void)tabDidChangeNavigationState:(YukonCoreTab*)tab;
- (void)tab:(YukonCoreTab*)tab didFindMatches:(int)count active:(int)active final:(BOOL)final;
- (void)tab:(YukonCoreTab*)tab
    didReceivePageMessage:(NSString*)kind
                     json:(NSString*)json
                    frame:(NSString*)frameId
                     main:(BOOL)main
                   origin:(NSString*)origin;
- (void)tabWillClose:(YukonCoreTab*)tab;
- (void)tab:(YukonCoreTab*)tab rendererGone:(NSString*)status code:(int)code;
- (void)tab:(YukonCoreTab*)tab didFailLoad:(NSString*)url code:(int)code description:(NSString*)text;
- (void)tab:(YukonCoreTab*)tab didChangeStatusText:(NSString*)text;
- (void)tab:(YukonCoreTab*)tab didRequestAppURL:(NSString*)url userGesture:(BOOL)userGesture;
- (void)tabDidChangeThemeColor:(YukonCoreTab*)tab;
- (void)tabDidCommitDocument:(YukonCoreTab*)tab;
- (void)tabDidGainFocus:(YukonCoreTab*)tab;
- (void)tabDidChangeAudio:(YukonCoreTab*)tab;
- (void)tabDidChangeSecurity:(YukonCoreTab*)tab;
- (void)tabDidChangeZoom:(YukonCoreTab*)tab;
- (void)tab:(YukonCoreTab*)tab didBlockPopup:(NSDictionary<NSString*, NSString*>*)popup;
- (void)tab:(YukonCoreTab*)tab preferredSizeDidChange:(NSSize)size;
- (void)tab:(YukonCoreTab*)tab resizeAcknowledgedAfter:(double)milliseconds;
- (void)tab:(YukonCoreTab*)tab externalAppRequest:(NSDictionary<NSString*, id>*)request;
- (void)tab:(YukonCoreTab*)tab requestsActivation:(NSString*)reason;
- (void)tab:(YukonCoreTab*)tab didChangePictureInPicture:(NSDictionary<NSString*, id>*)state;
- (void)tab:(YukonCoreTab*)tab didShowAutofillSuggestions:(NSArray<NSDictionary<NSString*, NSString*>*>*)items;
- (void)tab:(YukonCoreTab*)tab didBlockRequests:(int)count lastURL:(NSString*)url;
- (NSArray<NSDictionary<NSString*, NSString*>*>*)tab:(YukonCoreTab*)tab
                         contextMenuItemsForSelection:(NSString*)text;
- (NSArray<NSDictionary<NSString*, NSString*>*>*)tab:(YukonCoreTab*)tab
                              contextMenuItemsForPage:(NSString*)url;
- (void)tab:(YukonCoreTab*)tab
    contextMenuCommand:(NSString*)itemId
                  text:(NSString*)selection
             modifiers:(NSDictionary<NSString*, NSNumber*>*)modifiers;
- (nullable NSString*)tab:(YukonCoreTab*)tab linkToCopy:(NSString*)url;
- (void)tab:(YukonCoreTab*)tab shareFromContextMenu:(NSDictionary<NSString*, id>*)share;
- (void)tab:(YukonCoreTab*)tab didShowContextMenu:(NSArray<NSDictionary*>*)items;
- (nullable NSDictionary<NSString*, id>*)tab:(YukonCoreTab*)tab
                              runContextMenu:(NSDictionary<NSString*, id>*)menu;
- (void)tab:(YukonCoreTab*)tab navigationBecameDownload:(NSString*)url;
- (void)tabDidChangeDiscarded:(YukonCoreTab*)tab;
- (void)tabBecameUnresponsive:(YukonCoreTab*)tab;
- (void)tabBecameResponsive:(YukonCoreTab*)tab;
- (void)tab:(YukonCoreTab*)tab didChangeMediaAccess:(NSDictionary<NSString*, NSNumber*>*)access;
- (nullable NSArray<NSString*>*)tab:(YukonCoreTab*)tab
                  answerFileChooser:(NSDictionary<NSString*, id>*)chooser;
@end

YUKONCORE_EXPORT
@interface YukonCoreTab : NSObject
@property(readonly) NSView* view;
@property(readonly, weak) YukonCoreProfile* profile;
@property(readonly) int tabId;
@property(readonly) NSString* url;
@property(readonly) NSString* title;
@property(readonly) BOOL loading;
@property(readonly) double progress;
@property(readonly, nullable) NSImage* favicon;
@property(readonly) BOOL canGoBack;
@property(readonly) BOOL canGoForward;
@property(readonly) BOOL closed;
@property(weak, nullable) id<YukonCoreTabDelegate> delegate;

- (void)focus;
- (void)find:(NSString*)text forward:(BOOL)forward;
- (void)stopFinding;
- (void)close;
@property(readonly, nullable) NSDictionary<NSString*, id>* passwordPrompt;
- (void)resolvePasswordPrompt:(NSString*)action
                     username:(nullable NSString*)username
                     password:(nullable NSString*)password;
@property(readonly, nullable) NSDictionary<NSString*, id>* autofillPrompt;
- (void)resolveAutofillPrompt:(NSInteger)promptId action:(NSString*)action;

@property(readonly, nullable) NSString* faviconURL;
@property(readonly, nullable) NSString* themeColor;
@property(readonly) BOOL audible;
@property(nonatomic) BOOL muted;
@property(readonly) int browserId;
@property(readonly, nullable) NSString* committedOrigin;
@property(readonly, nullable) NSString* documentOrigin;
@property(readonly) BOOL initialDocumentAccessed;
@property(readonly) BOOL committedInitial;
- (void)closeNow;
@property(readonly) BOOL asksBeforeLeaving;
- (void)askBeforeLeaving:(void (^)(BOOL leave))answer;
@property(nonatomic) BOOL temporary;
- (void)setTemporarySource:(nullable YukonCoreTab*)source;
- (void)deliverHeldPageMessages;
@property(readonly) NSDictionary<NSString*, id>* securityInfo;
- (BOOL)discard;
- (NSArray<NSNumber*>*)sleepIfHiddenFor:(NSTimeInterval)seconds;
- (NSArray<NSNumber*>*)sleepIfUnusedFor:(NSTimeInterval)seconds;
@property(readonly) BOOL discarded;
- (BOOL)unloadKeepingHistory;
@property(readonly, nullable) NSString* discardReason;
@property(nonatomic) BOOL frozen;
- (void)resolveUnresponsive:(BOOL)terminate;
- (BOOL)showAutofillSuggestions:(BOOL)passwords;
@property(readonly, nullable) NSDictionary<NSString*, NSNumber*>* popupFeatures;
@property(readonly) NSSize preferredSize;
- (void)setPopupMaxHeight:(NSInteger)height;
@end

@interface YukonCoreTab (Navigation)
- (void)goBack;
- (void)goForward;
- (void)reload;
- (void)stop;
- (void)loadURL:(NSString*)url userInitiated:(BOOL)userInitiated;
- (void)goToOffset:(int)offset;
- (void)reloadIgnoringCache;
- (void)loadIfNeeded;
@property(readonly) NSArray<NSDictionary<NSString*, id>*>* navigationEntries;
@property(readonly) int committedHTTPStatus;
@property(readonly) int committedDocumentCount;
@end

@interface YukonCoreTab (Page)
- (void)executeJavaScript:(NSString*)code frame:(nullable NSString*)frameId;
- (BOOL)pageWindowDragDocumentCurrentAt:(NSTimeInterval)press;
- (void)pageWindowDragHit:(NSString*)hitTest
                 pressAt:(NSTimeInterval)press
              completion:(void (^)(BOOL eligible))completion;
- (void)evaluate:(NSString*)code completion:(void (^)(NSString* _Nullable json))completion;
- (BOOL)hasLiveFrame:(NSString*)frameId;
- (void)callPage:(NSString*)kind json:(NSString*)json;
- (void)callFrame:(NSString*)frameId kind:(NSString*)kind json:(NSString*)json;
- (void)grantUserActivationToFrame:(NSString*)frameId;
@property(nonatomic, copy, nullable) NSString* pageColor;
@property(nonatomic, nullable) NSColor* contentsBackgroundColor;
@property(nonatomic) double zoomFactor;
- (void)zoomStep:(int)direction;
@property(readonly) double pinchScale;
@end

@interface YukonCoreTab (Commands)
- (BOOL)executeChromeCommand:(int)command;
- (void)openBlockedPopup:(NSString*)popupId always:(BOOL)always;
- (void)showDevTools;
- (void)showDevToolsPanel:(NSString*)panel;
- (void)closeDevTools;
@property(readonly, nullable) NSView* devToolsView;
- (void)devToolsLayoutForSize:(NSSize)size
                     devTools:(NSRect*)devToolsFrame
                         page:(NSRect*)pageFrame;
- (void)devToolsCall:(NSString*)method
              params:(nullable NSDictionary*)params
             timeout:(NSTimeInterval)timeout
          completion:(void (^)(NSDictionary* _Nullable result,
                               NSString* _Nullable error))completion;
@end

@interface YukonCoreTab (Media)
@property(readonly, nullable) NSString* mediaCaptureSourceId;
- (void)copyPicture:(NSTimeInterval)timeout completion:(void (^)(CGImageRef _Nullable picture))completion;
- (BOOL)stopCapture;
- (void)noteShownByHost:(BOOL)shown;
- (void)noteInShownSlot;
- (void)exitFullscreen;
- (void)exitExclusiveAccess;
- (void)exitPictureInPicture;
- (void)enterPictureInPictureForClickAt:(NSTimeInterval)clickTime
                             completion:(void (^)(NSString* route, BOOL opened))completion;
- (BOOL)shareThisTabInsteadFor:(YukonCoreTab*)capturer;
- (BOOL)showCastDialog;
@end

@interface YukonCoreTab (Extensions)
- (NSString*)executeExtensionAction:(NSString*)extensionId;
- (NSDictionary<NSString*, NSDictionary*>*)actionStatesForExtensions:(NSArray<NSString*>*)extensionIds;
- (nullable NSString*)sidePanelURLForExtension:(NSString*)extensionId;
@end

typedef NS_ENUM(NSInteger, YukonCorePageScrollAck) {
  YukonCorePageScrollAckBegin,
  YukonCorePageScrollAckUpdate,
};

@protocol YukonCorePageScrollObserver <NSObject>
- (void)pageView:(NSView*)view
     ackedScroll:(YukonCorePageScrollAck)ack
        consumed:(BOOL)consumed;
- (void)pageView:(NSView*)view overscrolledAllowingHorizontal:(BOOL)allowed;
@end

YUKONCORE_EXPORT
@interface YukonCorePageView : NSObject
+ (BOOL)isPageView:(NSView*)view;
+ (void)setScrollObserver:(nullable id<YukonCorePageScrollObserver>)observer;
+ (BOOL)takeSwipes:(NSView*)view;
+ (BOOL)takesSwipes:(NSView*)view;
+ (BOOL)isEditingText:(NSView*)view;
@end

NS_ASSUME_NONNULL_END
