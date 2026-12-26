#ifndef YUKON_CORE_YUKONCORE_INTERNAL_H_
#define YUKON_CORE_YUKONCORE_INTERNAL_H_

#import "yukon/core/public/YukonCore.h"

class Profile;

namespace base {
class FilePath;
}

namespace content {
class WebContents;
}

namespace yukoncore {
class WindowHost;

void NoteProfileDying(Profile* profile);
bool IsProfileDying(const Profile* profile);
Profile* DyingProfileAt(const base::FilePath& path);
void NoteProfileDeleting(Profile* profile);
bool IsProfileDeleting(const Profile* profile);
}

@interface YukonCoreProfile ()
+ (YukonCoreProfile*)wrapperFor:(Profile*)profile;
@property(readonly) Profile* chromeProfile;
@end

@interface YukonCoreTab ()
- (instancetype)initWithContents:(content::WebContents*)contents;
@property(readonly) content::WebContents* contents;
- (void)contentsDestroyed;
- (void)notify:(SEL)selector;
@end

@interface YukonCoreWindow ()
@property(readonly) yukoncore::WindowHost* host;
@end

#endif
