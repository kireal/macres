// A private pipe in each direction. Only the embedded helper links Sparkle.
// The host sends a preference or action, the helper sends complete state bytes.
#import <AppKit/AppKit.h>
#include <unistd.h>

enum {
    MRManual = 1, MRNotify = 2, MRAutomatic = 3, MRMode = 3,
    MRCanCheck = 4, MRReady = 8, MRAvailable = 16, MRBusy = 32,
    MRWaitForCopies = 64, // One-shot request for a sheet in the owner window.
    MRCheck = '?', MRRestart = '!', MRQuietRestart = 'q',
};
static NSString *const MRHiddenRelaunch = @"MacResHiddenUpdate";

// A different installation with the same identifier is not being replaced.
static inline NSUInteger runningCopies(NSBundle *bundle) {
    NSString *path = bundle.bundleURL.URLByResolvingSymlinksInPath.path;
    NSUInteger count = 0;
    for (NSRunningApplication *app in
            [NSRunningApplication runningApplicationsWithBundleIdentifier:bundle.bundleIdentifier]) {
        if (!app.terminated && [app.bundleURL.URLByResolvingSymlinksInPath.path isEqualToString:path]) count++;
    }
    return count;
}

// Consume bytes in order, including bursts of KVO changes. All AppKit and
// Sparkle work, including disconnect handling, stays on the main thread.
static inline dispatch_source_t watchPipe(int fd, void (^receive)(uint8_t), void (^closed)(void)) {
    dispatch_source_t source = dispatch_source_create(DISPATCH_SOURCE_TYPE_READ, fd, 0,
                                                      dispatch_get_main_queue());
    dispatch_source_set_event_handler(source, ^{
        uint8_t bytes[64];
        ssize_t size = read(fd, bytes, sizeof bytes);
        if (size < 0 && errno == EINTR) return;
        if (size <= 0) {
            dispatch_source_cancel(source);
            return;
        }
        for (ssize_t i = 0; i < size; i++) receive(bytes[i]);
    });
    dispatch_source_set_cancel_handler(source, closed);
    dispatch_resume(source);
    return source;
}

bool mr_updates_start(void (*wake)(void));
uint8_t mr_update_state(void);
bool mr_update_quiet(void);
void mr_update_command(uint8_t command);
