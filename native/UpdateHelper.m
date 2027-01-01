// This accessory runs only for its enclosing MacRes.app. Sparkle handles
// scheduling, UI, signed feeds, staging, installation and normal app quit.
#import "updates.h"
#import <Sparkle/Sparkle.h>
#include <fcntl.h>

@interface MRUpdateHelper : NSObject <NSApplicationDelegate, SPUUpdaterDelegate, SPUStandardUserDriverDelegate>
@end

@implementation MRUpdateHelper {
    SPUUpdater *_updater;
    NSBundle *_host;
    NSRunningApplication *_parent;
    dispatch_source_t _input;
    void (^_install)(void);
    NSString *_build;
    BOOL _quiet;
    BOOL _relaunching;
    BOOL _terminating;
    BOOL _extracted;
    BOOL _disconnected;
    BOOL _available;
    uint8_t _lastState;
}

- (void)applicationDidFinishLaunching:(NSNotification *)notification {
    NSURL *url = NSBundle.mainBundle.bundleURL;
    // MacRes.app/Contents/Helpers/MacResUpdater.app
    for (int i = 0; i < 3; i++) url = url.URLByDeletingLastPathComponent;
    _parent = [NSRunningApplication runningApplicationWithProcessIdentifier:getppid()];
    if (![_parent.bundleURL.URLByResolvingSymlinksInPath.path
            isEqualToString:url.URLByResolvingSymlinksInPath.path]) exit(1);
    _host = [NSBundle bundleWithURL:_parent.bundleURL];
    if (!_host.infoDictionary[@"SUPublicEDKey"] || !_host.infoDictionary[@"SUFeedURL"]) exit(1);
    if (runningCopies(NSBundle.mainBundle) > 1) exit(1);
    fcntl(STDOUT_FILENO, F_SETNOSIGPIPE, 1);

    // Sparkle watches one process, then sends Quit to *every* instance of
    // its applicationBundle. Watch this helper instead. The host is still
    // the update target and SURelaunchHostBundle makes it the relaunch target.
    SPUStandardUserDriver *driver = [[SPUStandardUserDriver alloc] initWithHostBundle:_host delegate:self];
    _updater = [[SPUUpdater alloc] initWithHostBundle:_host applicationBundle:NSBundle.mainBundle
                                          userDriver:driver delegate:self];
    NSError *error = nil;
    if (![_updater startUpdater:&error]) {
        NSLog(@"MacRes update checks unavailable (%ld)", (long)error.code);
        exit(1);
    }
    _input = watchPipe(STDIN_FILENO, ^(uint8_t command) { [self handle:command]; }, ^{
        self->_disconnected = YES;
        [self waitForLastExit];
    });
    for (NSString *key in @[@"automaticallyChecksForUpdates", @"automaticallyDownloadsUpdates",
                             @"canCheckForUpdates", @"sessionInProgress"]) {
        [_updater addObserver:self forKeyPath:key options:0 context:NULL];
    }
    if (_updater.automaticallyChecksForUpdates && !_updater.lastUpdateCheckDate) {
        [_updater checkForUpdatesInBackground];
    }
    [self report];
}

- (BOOL)needsToWait {
    // Dismissing Sparkle's Ready to Install window can leave an installer
    // waiting for quit even when there is no immediate installation block.
    return _extracted || _install || _relaunching || _updater.sessionInProgress;
}

- (void)waitForLastExit {
    if (![self needsToWait] || runningCopies(_host) == 0) {
        if (_terminating) [NSApp replyToApplicationShouldTerminate:YES];
        exit(0);
    }
    // The owner quit. Leave any other instances alone until they exit too.
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC), dispatch_get_main_queue(), ^{
        [self waitForLastExit];
    });
}

- (NSApplicationTerminateReply)applicationShouldTerminate:(NSApplication *)sender {
    if (!_host || ![self needsToWait] || runningCopies(_host) == 0) return NSTerminateNow;
    // Sparkle has committed the relaunch request. Only ask our owner to
    // quit, and let EOF on its pipe start the last-exit check.
    if (_relaunching && !_parent.terminated && ![_parent terminate]) return NSTerminateCancel;
    _terminating = YES;
    return NSTerminateLater;
}

- (BOOL)updater:(SPUUpdater *)updater mayPerformUpdateCheck:(SPUUpdateCheck)check
          error:(NSError *__autoreleasing *)error {
    if (!_disconnected) return YES;
    if (error) *error = [NSError errorWithDomain:NSCocoaErrorDomain code:NSUserCancelledError
        userInfo:@{NSLocalizedDescriptionKey: @"The MacRes window that started the update check has quit."}];
    return NO;
}

- (NSString *)feedURLStringForUpdater:(SPUUpdater *)updater {
    return _host.infoDictionary[@"SUFeedURL"];
}

- (uint8_t)mode {
    if (!_updater.automaticallyChecksForUpdates) return MRManual;
    return _updater.automaticallyDownloadsUpdates ? MRAutomatic : MRNotify;
}

- (void)send:(uint8_t)value {
    if (!_disconnected && write(STDOUT_FILENO, &value, 1) != 1) _disconnected = YES;
}

- (void)report {
    uint8_t state = self.mode;
    if (_updater.canCheckForUpdates) state |= MRCanCheck;
    if (_updater.sessionInProgress) state |= MRBusy;
    if (_install) state |= MRReady;
    if (_available) state |= MRAvailable;
    if (state == _lastState) return;
    _lastState = state;
    [self send:state];
}

- (void)observeValueForKeyPath:(NSString *)key ofObject:(id)object
                        change:(NSDictionary *)change context:(void *)context {
    [self report];
}

- (void)handle:(uint8_t)command {
    if (command == MRCheck) {
        if (!_install && _updater.canCheckForUpdates) [_updater checkForUpdates];
    } else if (command == MRRestart || command == MRQuietRestart) {
        if (!_install) return;
        if (_parent.terminated || runningCopies(_host) != 1) {
            if (command == MRRestart) [self send:MRWaitForCopies];
            return;
        }
        if (command == MRQuietRestart && (self.mode != MRAutomatic || !_parent.hidden)) return;
        _quiet = command == MRQuietRestart;
        void (^install)(void) = _install;
        _install = nil;
        [self report];
        install();
    } else if (command >= MRManual && command <= MRAutomatic && !_updater.sessionInProgress && !_install) {
        if (command != MRManual) _updater.automaticallyChecksForUpdates = YES;
        _updater.automaticallyDownloadsUpdates = command == MRAutomatic;
        if (command == MRManual) _updater.automaticallyChecksForUpdates = NO;
        [self report];
    }
}

- (BOOL)supportsGentleScheduledUpdateReminders { return YES; }

- (void)standardUserDriverWillHandleShowingUpdate:(BOOL)show forUpdate:(SUAppcastItem *)item
                                           state:(SPUUserUpdateState *)state {
    _available = !state.userInitiated;
    [self report];
}

- (void)standardUserDriverWillFinishUpdateSession {
    _available = NO;
    [self report];
}

- (void)updater:(SPUUpdater *)updater didExtractUpdate:(SUAppcastItem *)item {
    _extracted = YES;
}

- (BOOL)updater:(SPUUpdater *)updater willInstallUpdateOnQuit:(SUAppcastItem *)item
                           immediateInstallationBlock:(void (^)(void))install {
    if (self.mode != MRAutomatic) return NO;
    _install = [install copy];
    _build = item.versionString;
    [self report];
    return YES;
}

// Also cover Install in Sparkle's own dialog, including manual checks.
- (BOOL)updater:(SPUUpdater *)updater shouldPostponeRelaunchForUpdate:(SUAppcastItem *)item
                           untilInvokingBlock:(void (^)(void))install {
    if (runningCopies(_host) == 1 && !_parent.terminated) return NO;
    _install = [install copy];
    _build = item.versionString;
    [self report];
    if (!_quiet) [self send:MRWaitForCopies];
    _quiet = NO;
    return YES;
}

- (void)updaterWillRelaunchApplication:(SPUUpdater *)updater {
    _relaunching = YES;
    if (!_quiet || !_build) return;
    NSUserDefaults *defaults = [[NSUserDefaults alloc] initWithSuiteName:_host.bundleIdentifier];
    [defaults setObject:@{@"build": _build, @"date": NSDate.date} forKey:MRHiddenRelaunch];
}

- (void)updater:(SPUUpdater *)updater didAbortWithError:(NSError *)error {
    _install = nil;
    _build = nil;
    _quiet = NO;
    _relaunching = NO;
    _available = NO;
    [self report];
}
@end

int main(void) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        static MRUpdateHelper *delegate;
        delegate = [MRUpdateHelper new];
        NSApp.delegate = delegate;
        [NSApp run];
    }
    return 0;
}
