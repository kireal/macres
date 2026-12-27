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
        NSString *script = [NSString stringWithFormat:@"%@\n%@\n%@",
            readFile(@"src/viewer/charts.js"), readFile(@"src/viewer/inspect.js"),
            readFile(@"scripts/viewer-cases.js")];
        WKWebViewConfiguration *config = [WKWebViewConfiguration new];
        config.websiteDataStore = WKWebsiteDataStore.nonPersistentDataStore;
        for (NSNumber *width in @[@320, @390, @1024, @1440]) {
            WKWebView *page = [[WKWebView alloc] initWithFrame:NSMakeRect(0,0,width.doubleValue,844)
                                                  configuration:config];
            [page loadHTMLString:html baseURL:nil];
            double end = NSProcessInfo.processInfo.systemUptime + 10;
            while (page.loading && NSProcessInfo.processInfo.systemUptime < end)
                [NSRunLoop.mainRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.01]];
            __block NSString *result;
            NSString *test = [NSString stringWithFormat:@"window.expectedWidth=%@;\n%@", width, script];
            [page evaluateJavaScript:test completionHandler:^(id reply, NSError *error) {
                result = error ? error.userInfo[@"WKJavaScriptExceptionMessage"] ?: error.localizedDescription
                               : [reply description] ?: @"No test result";
            }];
            while (!result && NSProcessInfo.processInfo.systemUptime < end)
                [NSRunLoop.mainRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.01]];
            if (![result isEqualToString:@"pass"]) {
                fprintf(stderr, "WebKit at %d px failed · %s\n", width.intValue,
                        (result ?: @"timed out").UTF8String);
                return 1;
            }
            printf("WebKit at %d px passed\n", width.intValue);
        }
    }
    return 0;
}
