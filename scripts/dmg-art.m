// The Finder background uses the same panorama, palette and type as MacRes.
// All coordinates are logical points measured from the window's top left.
#import <AppKit/AppKit.h>
#import <CoreText/CoreText.h>

enum { Width = 640, Height = 384 };

static NSColor *color(unsigned rgb) {
    return [NSColor colorWithSRGBRed:(rgb >> 16) / 255.
                               green:((rgb >> 8) & 255) / 255.
                                blue:(rgb & 255) / 255.
                               alpha:1];
}

static void box(int x, int y, int w, int h, unsigned rgb) {
    [color(rgb) setFill];
    NSRectFill(NSMakeRect(x, Height - y - h, w, h));
}

static void panel(int cx, int y, int w, int h, unsigned rgb) {
    box(cx - w / 2 + 6, y, w - 12, h, rgb);
    box(cx - w / 2 + 3, y + 3, w - 6, h - 6, rgb);
    box(cx - w / 2, y + 6, w, h - 12, rgb);
}

static NSFont *font(NSString *name, CGFloat size) {
    NSString *path = [@"assets/fonts" stringByAppendingPathComponent:name];
    NSData *data = [NSData dataWithContentsOfFile:path];
    NSCAssert(data, @"Missing font %@", path);
    CGDataProviderRef source = CGDataProviderCreateWithCFData((__bridge CFDataRef)data);
    CGFontRef face = CGFontCreateWithDataProvider(source);
    NSFont *result = CFBridgingRelease(CTFontCreateWithGraphicsFont(face, size, NULL, NULL));
    CGFontRelease(face);
    CGDataProviderRelease(source);
    return result;
}

static void line(NSString *text, NSFont *face, unsigned rgb, CGFloat mid) {
    NSDictionary *attrs = @{NSFontAttributeName:face, NSForegroundColorAttributeName:color(rgb)};
    NSSize size = [text sizeWithAttributes:attrs];
    [text drawAtPoint:NSMakePoint(round((Width - size.width)/2), round(Height - mid - size.height/2))
        withAttributes:attrs];
}

static NSBitmapImageRep *bitmap(int w, int h, int scale) {
    NSBitmapImageRep *image = [[NSBitmapImageRep alloc] initWithBitmapDataPlanes:NULL
        pixelsWide:w*scale pixelsHigh:h*scale bitsPerSample:8 samplesPerPixel:4 hasAlpha:YES
        isPlanar:NO colorSpaceName:NSCalibratedRGBColorSpace bytesPerRow:4*w*scale bitsPerPixel:32];
    image.size = NSMakeSize(w, h);
    return image;
}

int main(int argc, const char **argv) {
    @autoreleasepool {
        if (argc != 2) return 2;
        NSBitmapImageRep *sky = bitmap(480, 40, 1);
        if (fread(sky.bitmapData, 4, 480*40, stdin) != 480*40) return 1;
        NSFont *title = font(@"Jersey10-Regular.ttf", 46);
        NSFont *body = font(@"Geist-Medium.ttf", 16);
        NSFont *mono = font(@"JetBrainsMono-Medium.ttf", 12);
        for (int scale = 1; scale <= 2; scale++) {
            NSBitmapImageRep *image = bitmap(Width, Height, scale);
            NSGraphicsContext *ctx = [NSGraphicsContext graphicsContextWithBitmapImageRep:image];
            [NSGraphicsContext saveGraphicsState];
            NSGraphicsContext.currentContext = ctx;
            ctx.imageInterpolation = NSImageInterpolationNone;
            box(0, 0, Width, Height, 0x0c1221);
            line(@"MACRES", title, 0x59efb4, 39);
            line(@"Drag MacRes to the Applications folder.", body, 0xd5e1f2, 79);
            for (int cx = 166; cx <= 474; cx += 308) {
                panel(cx, 108, 194, 179, 0x2c405b);
                panel(cx, 109, 192, 177, 0x141e32);
            }
            for (int i = 0; i < 3; i++) {
                unsigned tint[] = {0x25625f, 0x3aa987, 0x59efb4};
                for (int j = -4; j <= 4; j++) {
                    box(295 + i*20 - abs(j)*4 + 9, 177 + 4*j, 8, 4, tint[i]);
                }
            }
            line(@"APPLE SILICON   /   macOS 13+", mono, 0x97aac4, 314);
            [sky drawInRect:NSMakeRect(0, 0, Width, 54)];
            [NSGraphicsContext restoreGraphicsState];
            NSString *file = scale == 1 ? @"Install.png" : @"Install@2x.png";
            NSString *path = [@(argv[1]) stringByAppendingPathComponent:file];
            NSData *png = [image representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
            if (![png writeToFile:path atomically:YES]) return 1;
        }
    }
    return 0;
}
