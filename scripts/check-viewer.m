// Offscreen WebKit checks. No HTTP listener, live profile, private link,
// clipboard, SSH or window on the user's desktop. Run from the repo root.
#import <AppKit/AppKit.h>
#import <WebKit/WebKit.h>

static NSString *readFile(NSString *path) {
    NSError *error = nil;
    NSString *s = [NSString stringWithContentsOfFile:path encoding:NSUTF8StringEncoding error:&error];
    if (!s) {
        fprintf(stderr, "%s\n", error.localizedDescription.UTF8String);
        exit(1);
    }
    return s;
}

static BOOL check(WKWebView *page, NSString *test, NSString *name, BOOL async) {
    double end = NSProcessInfo.processInfo.systemUptime + (async ? 30 : 10);
    while (page.loading && NSProcessInfo.processInfo.systemUptime < end)
        [NSRunLoop.mainRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.01]];
    __block NSString *result;
    void (^finish)(id, NSError *) = ^(id reply, NSError *error) {
        result = error ? error.userInfo[@"WKJavaScriptExceptionMessage"] ?: error.localizedDescription
                       : [reply description] ?: @"No test result";
    };
    if (async)
        [page callAsyncJavaScript:test arguments:@{} inFrame:nil
                   inContentWorld:WKContentWorld.pageWorld completionHandler:finish];
    else
        [page evaluateJavaScript:test completionHandler:finish];
    while (!result && NSProcessInfo.processInfo.systemUptime < end)
        [NSRunLoop.mainRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.01]];
    int width = (int)page.frame.size.width;
    if (![result isEqualToString:@"pass"]) {
        fprintf(stderr, "%s at %d px failed · %s\n", name.UTF8String, width,
                (result ?: @"timed out").UTF8String);
        return NO;
    }
    printf("%s at %d px passed\n", name.UTF8String, width);
    return YES;
}

int main(void) {
    @autoreleasepool {
        [NSApplication.sharedApplication setActivationPolicy:NSApplicationActivationPolicyProhibited];
        // Block all page requests. Supply the real CSS and evaluate the real
        // dashboard scripts with test snapshots in place of the network layer.
        NSString *head = [NSString stringWithFormat:
            @"<head><meta http-equiv=\"Content-Security-Policy\" "
            "content=\"default-src 'none'; style-src 'unsafe-inline'\"><style>%@\n%@</style>",
            readFile(@"src/viewer/viewer.css"), readFile(@"src/viewer/inspect.css")];
        NSString *html = [readFile(@"src/viewer/index.html")
            stringByReplacingOccurrencesOfString:@"<head>" withString:head];
        NSMutableArray *packs = [NSMutableArray array];
        for (NSString *name in @[@"night", @"expanse", @"winamp", @"macos", @"studio"])
            [packs addObject:readFile([NSString stringWithFormat:@"themes/%@/theme.json", name])];
        NSString *script = [NSString stringWithFormat:@"const MacResPresets=[%@];\n%@\n%@\n%@",
            [packs componentsJoinedByString:@","],
            readFile(@"src/viewer/charts.js"), readFile(@"src/viewer/inspect.js"),
            readFile(@"scripts/viewer-cases.js")];
        WKWebViewConfiguration *config = [WKWebViewConfiguration new];
        config.websiteDataStore = WKWebsiteDataStore.nonPersistentDataStore;
        for (NSNumber *width in @[@320, @390, @1024, @1440]) {
            WKWebView *page = [[WKWebView alloc] initWithFrame:NSMakeRect(0,0,width.doubleValue,844)
                                                  configuration:config];
            [page loadHTMLString:html baseURL:nil];
            NSString *test = [NSString stringWithFormat:@"window.expectedWidth=%@;\n%@", width, script];
            if (!check(page, test, @"WebKit", NO)) return 1;
        }
        NSURL *file = [NSURL fileURLWithPath:@"docs/themes/index.html"];
        NSString *gallery = [readFile(@"scripts/gallery-cases.js")
            stringByAppendingString:@"\nreturn await checkGallery();"];
        for (NSNumber *width in @[@320, @840, @1440]) {
            WKWebView *page = [[WKWebView alloc] initWithFrame:NSMakeRect(0,0,width.doubleValue,844)
                                                  configuration:config];
            [page loadFileURL:file allowingReadAccessToURL:file.URLByDeletingLastPathComponent];
            if (!check(page, gallery, @"Theme gallery", YES)) return 1;
        }
    }
    return 0;
}
