#import <AVFoundation/AVFoundation.h>

@interface YukonWallpaperMovie : NSObject
@property(nonatomic, strong) AVAssetReader *reader;
@property(nonatomic, strong) AVAssetReaderVideoCompositionOutput *output;
@property(nonatomic) size_t width;
@property(nonatomic) size_t height;
@property(nonatomic) double interval;
@property(nonatomic) double remaining;
@end

@implementation YukonWallpaperMovie
- (void)dealloc {
    if (_reader.status == AVAssetReaderStatusReading) [_reader cancelReading];
}
@end

static BOOL validSize(CGSize size) {
    return size.width >= 1 && size.height >= 1 && size.width <= 8192 && size.height <= 8192
        && size.width * size.height <= 4096 * 2304;
}

static AVMutableVideoComposition *compositionFor(AVAssetTrack *track) {
    CGSize size = track.naturalSize;
    if (!validSize(size) || !track.formatDescriptions.count) return nil;
    for (id value in track.formatDescriptions) {
        CMVideoDimensions dimensions = CMVideoFormatDescriptionGetDimensions((__bridge CMVideoFormatDescriptionRef)value);
        if (!validSize(CGSizeMake(dimensions.width, dimensions.height))) return nil;
    }
    CGAffineTransform transform = track.preferredTransform;
    CGRect frame = CGRectApplyAffineTransform((CGRect){CGPointZero, size}, transform);
    if (!validSize(frame.size) || !isfinite(frame.origin.x) || !isfinite(frame.origin.y)) return nil;
    CGFloat w = frame.size.width;
    CGFloat h = frame.size.height;
    CGFloat scale = fmin(1, fmin(1920 / fmax(w, h), 1200 / fmin(w, h)));
    transform.tx -= frame.origin.x;
    transform.ty -= frame.origin.y;
    transform = CGAffineTransformConcat(transform, CGAffineTransformMakeScale(scale, scale));
    AVMutableVideoCompositionLayerInstruction *layer =
        [AVMutableVideoCompositionLayerInstruction videoCompositionLayerInstructionWithAssetTrack:track];
    [layer setTransform:transform atTime:kCMTimeZero];
    AVMutableVideoCompositionInstruction *instruction = [AVMutableVideoCompositionInstruction videoCompositionInstruction];
    instruction.timeRange = track.timeRange;
    instruction.layerInstructions = @[layer];
    AVMutableVideoComposition *composition = [AVMutableVideoComposition videoComposition];
    composition.renderSize = CGSizeMake(round(w * scale), round(h * scale));
    float fps = track.nominalFrameRate;
    double rate = isfinite(fps) && fps > 0 ? fmin(24, fmax(1, fps)) : 24;
    composition.frameDuration = CMTimeMakeWithSeconds(1 / rate, 60000);
    composition.instructions = @[instruction];
    return composition;
}

void *yukon_movie_open(const char *path, uint32_t *width, uint32_t *height) {
    @autoreleasepool {
        @try {
            NSURL *url = [NSURL fileURLWithFileSystemRepresentation:path isDirectory:NO relativeToURL:nil];
            AVURLAsset *asset = [AVURLAsset URLAssetWithURL:url options:@{
                AVURLAssetReferenceRestrictionsKey: @(AVAssetReferenceRestrictionForbidAll),
                AVURLAssetOverrideMIMETypeKey: @"video/mp4"
            }];
            AVAssetTrack *track = [asset tracksWithMediaType:AVMediaTypeVideo].firstObject;
            double duration = CMTimeGetSeconds(track.timeRange.duration);
            if (!track || !isfinite(duration) || duration <= 0 || asset.hasProtectedContent) return NULL;
            AVMutableVideoComposition *composition = compositionFor(track);
            if (!composition || !validSize(composition.renderSize)) return NULL;
            AVAssetReader *reader = [AVAssetReader assetReaderWithAsset:asset error:nil];
            reader.timeRange = track.timeRange;
            AVAssetReaderVideoCompositionOutput *output =
                [AVAssetReaderVideoCompositionOutput assetReaderVideoCompositionOutputWithVideoTracks:@[track]
                    videoSettings:@{(id)kCVPixelBufferPixelFormatTypeKey: @(kCVPixelFormatType_32BGRA)}];
            output.videoComposition = composition;
            output.alwaysCopiesSampleData = NO;
            if (![reader canAddOutput:output]) return NULL;
            [reader addOutput:output];
            if (![reader startReading]) return NULL;
            YukonWallpaperMovie *movie = [YukonWallpaperMovie new];
            movie.reader = reader;
            movie.output = output;
            movie.interval = CMTimeGetSeconds(composition.frameDuration);
            movie.remaining = duration;
            movie.width = *width = (uint32_t)composition.renderSize.width;
            movie.height = *height = (uint32_t)composition.renderSize.height;
            return (__bridge_retained void *)movie;
        } @catch (NSException *exception) {
            return NULL;
        }
    }
}

static BOOL copyImage(CVPixelBufferRef buffer, YukonWallpaperMovie *movie, uint8_t *dst, size_t count) {
    size_t row = movie.width * 4;
    if (!buffer || count != row * movie.height || CVPixelBufferGetWidth(buffer) != movie.width
        || CVPixelBufferGetHeight(buffer) != movie.height
        || CVPixelBufferGetPixelFormatType(buffer) != kCVPixelFormatType_32BGRA
        || CVPixelBufferLockBaseAddress(buffer, kCVPixelBufferLock_ReadOnly) != kCVReturnSuccess) return NO;
    const uint8_t *src = CVPixelBufferGetBaseAddress(buffer);
    size_t stride = CVPixelBufferGetBytesPerRow(buffer);
    BOOL valid = src != NULL && stride >= row;
    if (valid) {
        for (size_t y = 0; y < movie.height; ++y) {
            memcpy(dst + row * y, src + stride * y, row);
        }
        for (size_t i = 3; i < count; i += 4) dst[i] = 255;
    }
    CVPixelBufferUnlockBaseAddress(buffer, kCVPixelBufferLock_ReadOnly);
    return valid;
}

double yukon_movie_next(void *opaque, uint8_t *dst, size_t count) {
    @autoreleasepool {
        @try {
            YukonWallpaperMovie *movie = (__bridge YukonWallpaperMovie *)opaque;
            if (movie.remaining < 0.000001) return 0;
            CMSampleBufferRef sample = [movie.output copyNextSampleBuffer];
            if (!sample) return 0;
            BOOL copied = copyImage(CMSampleBufferGetImageBuffer(sample), movie, dst, count);
            CFRelease(sample);
            if (!copied) return 0;
            double delay = fmin(movie.interval, movie.remaining);
            movie.remaining -= delay;
            return delay;
        } @catch (NSException *exception) {
            return 0;
        }
    }
}

void yukon_movie_close(void *opaque) {
    @autoreleasepool {
        (void)CFBridgingRelease(opaque);
    }
}
