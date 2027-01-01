// Run the real mr_end with a fake application, process record and signal sink.
// No application is launched and no process receives a signal.
#import <AppKit/AppKit.h>
#import <sys/sysctl.h>
#include <assert.h>

static const pid_t fixturePID = INT_MAX;
static bool found, replaceDuringLookup, exitsDuringQuit, acceptsQuit;
static int requests, signalSent;
static struct kinfo_proc process;

@interface QuitTarget : NSObject
@end
@implementation QuitTarget
- (BOOL)terminate {
    requests++;
    if (exitsDuringQuit) process.kp_proc.p_starttime.tv_sec = 0;
    return acceptsQuit;
}
@end

@implementation NSRunningApplication (TestLookup)
+ (NSRunningApplication *)testAppForPID:(pid_t)pid {
    assert(pid == fixturePID);
    if (replaceDuringLookup) process.kp_proc.p_starttime.tv_sec++;
    return found ? (id)[QuitTarget new] : nil;
}
@end

static int readProcess(int *mib, void *out, size_t *size) {
    assert(mib[2] == KERN_PROC_PID && mib[3] == fixturePID && *size == sizeof(process));
    memcpy(out, &process, sizeof(process));
    return 0;
}

#define runningApplicationWithProcessIdentifier testAppForPID
#define sysctl(mib, count, out, size, in, len) readProcess(mib, out, size)
#define kill(pid, sig) (assert((pid) == fixturePID), signalSent = (sig), 0)
#import "../native/mac.m"

static int end(bool force) {
    requests = signalSent = 0;
    process.kp_proc.p_starttime.tv_sec = 1;
    return mr_end(fixturePID, 1000000, force);
}

int main(void) {
    found = true;
    assert(end(false) == EIO && requests == 1 && !signalSent);
    exitsDuringQuit = true;
    assert(end(false) == ESRCH && requests == 1 && !signalSent);
    exitsDuringQuit = false;
    acceptsQuit = true;
    assert(end(false) == 0 && requests == 1 && !signalSent);
    assert(end(true) == 0 && !requests && signalSent == SIGKILL);
    replaceDuringLookup = true;
    assert(end(false) == ESRCH && !requests && !signalSent);
    found = false;
    assert(end(false) == ESRCH && !requests && !signalSent);
    replaceDuringLookup = false;
    assert(end(false) == 0 && !requests && signalSent == SIGTERM);
    puts("Verified app quit, failed requests, PID changes and explicit force quit.");
    return 0;
}
