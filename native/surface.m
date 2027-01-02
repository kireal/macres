// Double-buffered IOSurfaces presented by CoreAnimation. Don't use Metal here:
// its driver allocates large buffers for every GPU core on the first draw.
#import <AppKit/AppKit.h>
#import <IOSurface/IOSurface.h>
#import <QuartzCore/QuartzCore.h>
#include <stdbool.h>
#include <stdint.h>
#include <string.h>

@interface MRSurface : NSObject {
@public
    __weak NSView *view;
    CALayer *layer;
    IOSurfaceRef buffers[2];
    uint32_t width;
    uint32_t height;
    int current;
    bool locked;
}
@end

@implementation MRSurface
@end

static IOSurfaceRef create_surface(uint32_t width, uint32_t height) {
    size_t bpr = IOSurfaceAlignProperty(kIOSurfaceBytesPerRow, (size_t)width * 4);
    size_t alloc_size = IOSurfaceAlignProperty(kIOSurfaceAllocSize, bpr * (size_t)height);
    // 'BGRA' == kCVPixelFormatType_32BGRA (0x42475241)
    NSDictionary *props = @{
        (id)kIOSurfaceWidth: @(width),
        (id)kIOSurfaceHeight: @(height),
        (id)kIOSurfaceBytesPerElement: @4,
        (id)kIOSurfaceBytesPerRow: @(bpr),
        (id)kIOSurfaceAllocSize: @(alloc_size),
        (id)kIOSurfacePixelFormat: @(0x42475241U),
    };
    IOSurfaceRef surf = IOSurfaceCreate((__bridge CFDictionaryRef)props);
    if (surf) {
        // Match egui's gamma/sRGB framebuffer color interpretation on P3 displays.
        IOSurfaceSetValue(surf, kIOSurfaceColorSpace, kCGColorSpaceSRGB);
    }
    return surf;
}

static void drop_buffers(MRSurface *s) {
    for (int i = 0; i < 2; i++) {
        if (s->buffers[i]) CFRelease(s->buffers[i]);
        s->buffers[i] = NULL;
    }
    s->width = s->height = 0;
    s->current = 0;
}

void *mr_surface_create(void *ns_view_ptr) {
    if (!ns_view_ptr) return NULL;
    @autoreleasepool {
        NSView *view = (__bridge NSView *)ns_view_ptr;
        // Let AppKit own the NSView's root backing layer and present onto a
        // dedicated delegate-free child CALayer. Otherwise WinitView's
        // drawRect:/setNeedsDisplay: cycle fights over view.layer.contents.
        view.wantsLayer = YES;
        CALayer *root = view.layer;
        root.opaque = YES;

        CALayer *layer = [CALayer layer];
        layer.opaque = YES;
        layer.frame = view.bounds;
        layer.autoresizingMask = kCALayerWidthSizable | kCALayerHeightSizable;
        layer.contentsGravity = kCAGravityResize;
        layer.actions = @{
            @"contents": [NSNull null],
            @"bounds": [NSNull null],
            @"frame": [NSNull null],
            @"position": [NSNull null],
            @"sublayers": [NSNull null],
        };
        [root addSublayer:layer];

        MRSurface *s = [MRSurface new];
        s->view = view;
        s->layer = layer;
        return (__bridge_retained void *)s;
    }
}

bool mr_surface_next_ready(void *handle, uint32_t width, uint32_t height) {
    if (!handle) return true;
    MRSurface *s = (__bridge MRSurface *)handle;
    if (s->width != width || s->height != height) {
        return true;
    }
    IOSurfaceRef next = s->buffers[s->current];
    return next == NULL || !IOSurfaceIsInUse(next);
}

bool mr_surface_begin_frame(
    void *handle,
    uint32_t width,
    uint32_t height,
    uint8_t **out_ptr,
    uint32_t *out_stride
) {
    if (!handle || width == 0 || height == 0 || !out_ptr || !out_stride) return false;
    @autoreleasepool {
        MRSurface *s = (__bridge MRSurface *)handle;
        if (s->width != width || s->height != height) {
            // Keep existing layer.contents intact until mr_surface_end_frame swaps
            // in the newly painted surface so live resizes never flash blank.
            drop_buffers(s);
            s->width = width;
            s->height = height;
        }
        // A size seen only once during a live resize needs just one buffer.
        if (!s->buffers[s->current]) s->buffers[s->current] = create_surface(width, height);
        IOSurfaceRef surf = s->buffers[s->current];
        if (!surf) return false;
        if (IOSurfaceLock(surf, 0, NULL) != kIOReturnSuccess) {
            return false;
        }
        void *base = IOSurfaceGetBaseAddress(surf);
        size_t stride = IOSurfaceGetBytesPerRow(surf);
        // Validate the whole Rust pixel slice here, while we can still unlock
        // on failure. A successful return always transfers the lock.
        if (!base || stride < (size_t)width * 4 || stride > UINT32_MAX ||
            stride % sizeof(uint32_t) || height > PTRDIFF_MAX / stride) {
            IOSurfaceUnlock(surf, 0, NULL);
            return false;
        }
        s->locked = true;
        *out_ptr = (uint8_t *)base;
        *out_stride = (uint32_t)stride;
        return true;
    }
}

void mr_surface_end_frame(void *handle, bool present) {
    if (!handle) return;
    @autoreleasepool {
        MRSurface *s = (__bridge MRSurface *)handle;
        if (!s->locked) return;
        IOSurfaceRef surf = s->buffers[s->current];
        IOSurfaceUnlock(surf, 0, NULL);
        s->locked = false;
        if (present) {
            [CATransaction begin];
            [CATransaction setDisableActions:YES];
            NSView *view = s->view;
            if (view) {
                CGRect bounds = view.bounds;
                if (!CGRectEqualToRect(s->layer.frame, bounds)) {
                    s->layer.frame = bounds;
                }
            }
            s->layer.contents = (__bridge id)surf;
            [CATransaction commit];
            s->current ^= 1;
        }
    }
}

void mr_surface_release(void *handle) {
    if (!handle) return;
    @autoreleasepool {
        MRSurface *s = (__bridge MRSurface *)handle;
        if (!s->buffers[0] && !s->buffers[1] && !s->layer.contents) return;
        [CATransaction begin];
        [CATransaction setDisableActions:YES];
        s->layer.contents = nil;
        [CATransaction commit];
        [CATransaction flush];
        drop_buffers(s);
    }
}

void mr_surface_destroy(void *handle) {
    if (!handle) return;
    @autoreleasepool {
        mr_surface_release(handle);
        MRSurface *s = (__bridge_transfer MRSurface *)handle;
        [s->layer removeFromSuperlayer];
        s->layer = nil;
        s->view = nil;
    }
}

void mr_set_app_icon(const uint8_t *rgba, uint32_t width, uint32_t height, const char *title) {
    @autoreleasepool {
        if (!NSApp) return;
        if (rgba && width > 0 && height > 0) {
            NSBitmapImageRep *rep = [[NSBitmapImageRep alloc]
                initWithBitmapDataPlanes:NULL
                              pixelsWide:(NSInteger)width
                              pixelsHigh:(NSInteger)height
                           bitsPerSample:8
                         samplesPerPixel:4
                                hasAlpha:YES
                                isPlanar:NO
                          colorSpaceName:NSDeviceRGBColorSpace
                            bitmapFormat:NSBitmapFormatAlphaNonpremultiplied
                             bytesPerRow:(NSInteger)width * 4
                            bitsPerPixel:32];
            if (rep && rep.bitmapData) {
                memcpy(rep.bitmapData, rgba, (size_t)width * (size_t)height * 4);
                NSImage *image = [[NSImage alloc] initWithSize:NSMakeSize(width, height)];
                [image addRepresentation:rep];
                NSApp.applicationIconImage = image;
            }
        }
        if (title && NSApp.mainMenu.numberOfItems > 0) {
            NSMenu *appMenu = [NSApp.mainMenu itemAtIndex:0].submenu;
            if (appMenu) {
                appMenu.title = [NSString stringWithUTF8String:title];
            }
        }
    }
}
