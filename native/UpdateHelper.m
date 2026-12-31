// This accessory runs only for its enclosing MacRes.app. Sparkle handles
// scheduling, UI, signed feeds, staging, installation and normal app quit.
#import "updates.h"
#import <Sparkle/Sparkle.h>

@interface MRUpdateHelper : NSObject <NSApplicationDelegate, SPUUpdaterDelegate, SPUStandardUserDriverDelegate>
@end

@implementation MRUpdateHelper {
    SPUUpdater *_updater;
    NSBundle *_host;
    dispatch_source_t _input;
    void (^_install)(void);
    NSString *_build;
    BOOL _quiet;
    BOOL _available;
    uint8_t _lastState;
}

- (void)applicationDidFinishLaunching:(NSNotification *)notification {
    NSURL *url = NSBundle.mainBundle.bundleURL;
    // MacRes.app/Contents/Helpers/MacResUpdater.app
    for (int i = 0; i < 3; i++) url = url.URLByDeletingLastPathComponent;
    NSRunningApplication *parent = [NSRunningApplication runningApplicationWithProcessIdentifier:getppid()];
    if (![parent.bundleURL.URLByResolvingSymlinksInPath.path
            isEqualToString:url.URLByResolvingSymlinksInPath.path]) exit(1);
    _host = [NSBundle bundleWithURL:parent.bundleURL];
    if (!_host.infoDictionary[@"SUPublicEDKey"] || !_host.infoDictionary[@"SUFeedURL"]) exit(1);

    SPUStandardUserDriver *driver = [[SPUStandardUserDriver alloc] initWithHostBundle:_host delegate:self];
    _updater = [[SPUUpdater alloc] initWithHostBundle:_host applicationBundle:_host
                                          userDriver:driver delegate:self];
    NSError *error = nil;
    if (![_updater startUpdater:&error]) {
        NSLog(@"MacRes update checks unavailable (%ld)", (long)error.code);
        exit(1);
    }
    _input = watchPipe(STDIN_FILENO, ^(uint8_t command) { [self handle:command]; }, ^{ exit(0); });
    for (NSString *key in @[@"automaticallyChecksForUpdates", @"automaticallyDownloadsUpdates",
                             @"canCheckForUpdates", @"sessionInProgress"]) {
        [_updater addObserver:self forKeyPath:key options:0 context:NULL];
    }
    if (_updater.automaticallyChecksForUpdates && !_updater.lastUpdateCheckDate) {
        [_updater checkForUpdatesInBackground];
    }
    [self report];
}

- (NSString *)feedURLStringForUpdater:(SPUUpdater *)updater {
    return _host.infoDictionary[@"SUFeedURL"];
}

- (uint8_t)mode {
    if (!_updater.automaticallyChecksForUpdates) return MRManual;
    return _updater.automaticallyDownloadsUpdates ? MRAutomatic : MRNotify;
}

- (void)report {
    uint8_t state = self.mode;
    if (_updater.canCheckForUpdates) state |= MRCanCheck;
    if (_updater.sessionInProgress) state |= MRBusy;
    if (_install) state |= MRReady;
    if (_available) state |= MRAvailable;
    if (state == _lastState) return;
    _lastState = state;
    if (write(STDOUT_FILENO, &state, 1) != 1) exit(0);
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
        if (command == MRQuietRestart) {
            // Sparkle asks all running instances of the app to quit. Never
            // interrupt a second window, or a host that has just resurfaced.
            NSArray<NSRunningApplication *> *hosts =
                [NSRunningApplication runningApplicationsWithBundleIdentifier:_host.bundleIdentifier];
            if (self.mode != MRAutomatic || hosts.count != 1 ||
                hosts.firstObject.processIdentifier != getppid() || !hosts.firstObject.hidden) return;
        }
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

- (BOOL)updater:(SPUUpdater *)updater willInstallUpdateOnQuit:(SUAppcastItem *)item
                           immediateInstallationBlock:(void (^)(void))install {
    if (self.mode != MRAutomatic) return NO;
    _install = [install copy];
    _build = item.versionString;
    [self report];
    return YES;
}

- (void)updaterWillRelaunchApplication:(SPUUpdater *)updater {
    if (!_quiet || !_build) return;
    NSUserDefaults *defaults = [[NSUserDefaults alloc] initWithSuiteName:_host.bundleIdentifier];
    [defaults setObject:@{@"build": _build, @"date": NSDate.date} forKey:MRHiddenRelaunch];
}

- (void)updater:(SPUUpdater *)updater didAbortWithError:(NSError *)error {
    _install = nil;
    _build = nil;
    _quiet = NO;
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
