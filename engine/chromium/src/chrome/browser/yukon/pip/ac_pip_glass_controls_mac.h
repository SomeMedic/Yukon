// Copyright 2026 Yukon. Apache-2.0.

#ifndef CHROME_BROWSER_YUKON_PIP_AC_PIP_GLASS_CONTROLS_MAC_H_
#define CHROME_BROWSER_YUKON_PIP_AC_PIP_GLASS_CONTROLS_MAC_H_

#import <Cocoa/Cocoa.h>

namespace yukon_pip_glass {

enum class Material { kGlass, kVibrancy };

void DisableActions(void (^changes)(void));

}

@interface YukonPipGlassControl : NSView
@property(nonatomic) BOOL hovered;
@property(nonatomic) BOOL pressed;
- (void)setGlyph:(NSImage*)glyph;
- (void)setGlyph:(NSImage*)glyph raisedBy:(CGFloat)raise;
- (void)listenForPressesOn:(NSView*)view;
- (void)useMaterial:(yukon_pip_glass::Material)material contrast:(BOOL)contrast;
@end

@interface YukonPipGlassTimeline : NSView
- (void)placeTrack:(NSRect)track
           elapsed:(NSRect)elapsed
         remaining:(NSRect)remaining
        showLabels:(BOOL)showLabels;
- (void)showFraction:(double)fraction duration:(double)duration;
@end

#endif
