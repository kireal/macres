// The disposable replacement for the optional install test. It must never
// open a real MacRes profile when Sparkle relaunches it via Launch Services.
#import "../native/updates.h"

static NSWindow *window;

static void wake(void) {
    uint8_t state = mr_update_state();
    if ((state & MRBusy) || !(state & MRCanCheck)) return;
    if ((state & MRMode) == MRAutomatic) {
        mr_update_command(MRManual);
    } else if ((state & MRMode) == MRManual && NSApp.hidden && window.alphaValue == 1) {
        NSString *directory = NSBundle.mainBundle.bundlePath.stringByDeletingLastPathComponent;
        [@"ok" writeToFile:[directory stringByAppendingPathComponent:@"restarted"]
                atomically:YES encoding:NSUTF8StringEncoding error:nil];
        [NSApp terminate:nil];
    }
}

int main(void) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        NSApp.mainMenu = [[NSMenu alloc] initWithTitle:@"Main"];
        NSMenuItem *app = [NSApp.mainMenu addItemWithTitle:@"Test" action:NULL keyEquivalent:@""];
        app.submenu = [[NSMenu alloc] initWithTitle:@"Test"];
        dispatch_async(dispatch_get_main_queue(), ^{
            // Mimic the runner showing its first window before the queued hide runs.
            window = [[NSWindow alloc] initWithContentRect:NSMakeRect(20, 20, 740, 480)
                styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
            if (!mr_updates_start(wake)) exit(1);
            [window makeKeyAndOrderFront:nil];
            if (!NSApp.hidden && window.alphaValue > 0) exit(1);
            // The helper can finish before AppKit finishes hiding the window.
            dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 2*NSEC_PER_SEC),
                           dispatch_get_main_queue(), ^{ wake(); });
            dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 10*NSEC_PER_SEC),
                           dispatch_get_main_queue(), ^{ exit(1); });
        });
        [NSApp run];
    }
    return 0;
}
