#import "updates.h"
#include <fcntl.h>

// Keep Sparkle out of the monitor's process and its headless CLI. In
// particular, an ad hoc signed framework has no Team ID for library validation.
static NSFileHandle *input;
static NSFileHandle *output;
static dispatch_source_t replies;
static NSMenuItem *check;
static uint8_t state;

static void setState(uint8_t next) {
    state = next;
    check.title = state & MRReady ? @"Restart to Update" :
                  state & MRAvailable ? @"Show Update…" : @"Check for Updates…";
    NSApp.dockTile.badgeLabel = state & (MRReady | MRAvailable) ? @"↑" : nil;
}

void mr_update_command(uint8_t command) {
    if (!input || write(input.fileDescriptor, &command, 1) != 1) setState(0);
}

// The dashboard may be hidden or waiting for its first Metal frame.
static NSWindow *dashboardWindow(void) {
    for (NSWindow *window in NSApp.windows) {
        if ((window.styleMask & NSWindowStyleMaskTitled) && ![window isKindOfClass:NSPanel.class]) {
            return window;
        }
    }
    return nil;
}

// eframe shows the first frame before the queued hide runs. Keep the window
// transparent until AppKit confirms the app is hidden.
static void startHidden(void) {
    NSWindow *window = dashboardWindow();
    window.alphaValue = 0;
    dispatch_async(dispatch_get_main_queue(), ^{
        __block __weak id token;
        void (^restore)(void) = ^{
            window.alphaValue = 1;
            if (token) [NSNotificationCenter.defaultCenter removeObserver:token];
        };
        token = [NSNotificationCenter.defaultCenter addObserverForName:NSApplicationDidHideNotification
            object:NSApp queue:nil usingBlock:^(__unused NSNotification *note) { restore(); }];
        [NSApp hide:nil];
        // Restore visibility even if AppKit declines the hide request.
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC), dispatch_get_main_queue(), restore);
    });
}

// Keep the helper's queue free to handle a quit even if this sheet stays open.
static void explainOtherCopies(void) {
    if (NSApp.hidden) [NSApp unhideWithoutActivation];
    [NSApp activateIgnoringOtherApps:YES];
    NSWindow *window = NSApp.mainWindow ?: NSApp.keyWindow ?: dashboardWindow();
    if (!window || window.attachedSheet) return;
    NSAlert *alert = [NSAlert new];
    alert.messageText = @"Quit the other copies of MacRes first.";
    alert.informativeText = @"Then choose Restart to Update again, or quit all copies to install the update.";
    [window makeKeyAndOrderFront:nil];
    [alert beginSheetModalForWindow:window completionHandler:nil];
}

@interface MRUpdateMenu : NSObject <NSMenuItemValidation>
@end
@implementation MRUpdateMenu
- (BOOL)validateMenuItem:(NSMenuItem *)item {
    return (state & (MRReady | MRCanCheck)) != 0;
}
- (void)check:(id)sender {
    if (state & MRReady) mr_update_command(MRRestart);
    else if (state & MRCanCheck) mr_update_command(MRCheck);
}
@end

bool mr_updates_start(void (*wake)(void)) {
    @autoreleasepool {
        NSBundle *bundle = NSBundle.mainBundle;
        if (!bundle.infoDictionary[@"SUPublicEDKey"] || !bundle.infoDictionary[@"SUFeedURL"]) return false;

        NSUserDefaults *defaults = NSUserDefaults.standardUserDefaults;
        NSDictionary *marker = [defaults dictionaryForKey:MRHiddenRelaunch];
        if (marker) {
            [defaults removeObjectForKey:MRHiddenRelaunch];
            NSDate *date = marker[@"date"];
            if ([date isKindOfClass:NSDate.class] && date.timeIntervalSinceNow <= 0 &&
                date.timeIntervalSinceNow >= -900 &&
                [bundle.infoDictionary[@"CFBundleVersion"] isEqual:marker[@"build"]]) {
                startHidden();
            }
        }

        NSTask *task = [NSTask new];
        task.executableURL = [bundle.bundleURL URLByAppendingPathComponent:
            @"Contents/Helpers/MacResUpdater.app/Contents/MacOS/MacResUpdater"];
        NSPipe *requests = [NSPipe pipe], *responses = [NSPipe pipe];
        task.standardInput = requests;
        task.standardOutput = responses;
        if (![task launchAndReturnError:nil]) return false;
        input = requests.fileHandleForWriting;
        output = responses.fileHandleForReading;
        fcntl(input.fileDescriptor, F_SETFL, O_NONBLOCK);
        fcntl(input.fileDescriptor, F_SETNOSIGPIPE, 1);
        static MRUpdateMenu *target;
        target = [MRUpdateMenu new];
        NSMenu *menu = [NSApp.mainMenu itemAtIndex:0].submenu;
        check = [menu insertItemWithTitle:@"Check for Updates…" action:@selector(check:)
                            keyEquivalent:@"" atIndex:MIN(1, menu.numberOfItems)];
        check.target = target;
        replies = watchPipe(output.fileDescriptor, ^(uint8_t value) {
            if (value == MRWaitForCopies) explainOtherCopies();
            else setState(value);
            wake();
        }, ^{
            setState(0);
            input = nil;
            output = nil;
            replies = nil;
            wake();
        });
        return true;
    }
}

uint8_t mr_update_state(void) { return state; }

bool mr_update_quiet(void) {
    @autoreleasepool {
        return NSApp.hidden && !NSApp.active && NSApp.modalWindow == nil &&
               NSEvent.pressedMouseButtons == 0 &&
               runningCopies(NSBundle.mainBundle) == 1;
    }
}
