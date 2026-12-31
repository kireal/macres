// macOS SDK bridge. The callbacks are synchronous and only copy values.
// IOAccelerator client accounting and storage filtering follow macmon (MIT).
#import <AppKit/AppKit.h>
#import <IOKit/IOKitLib.h>
#import <ImageIO/ImageIO.h>
#import <libproc.h>
#import <mach/mach.h>
#import <mach/mach_time.h>
#import <sys/mount.h>
#import <sys/resource.h>
#import <sys/sysctl.h>
#include "volume.h"

bool mr_system_space(uint64_t out[2]) {
    return system_space(out);
}

bool mr_reduce_motion(void) {
    @autoreleasepool {
        return NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion;
    }
}

void mr_autoreleasepool(void (*fn)(void *), void *ctx) {
    @autoreleasepool {
        fn(ctx);
    }
}

static bool draw_cgimage(CGImageRef cg, uint8_t *rgba, size_t side) {
    if (!cg) return false;
    CGColorSpaceRef color = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGContextRef ctx = CGBitmapContextCreate(rgba, side, side, 8, side * 4, color,
        kCGImageAlphaPremultipliedLast | kCGBitmapByteOrder32Big);
    CGColorSpaceRelease(color);
    if (!ctx) return false;
    CGContextSetInterpolationQuality(ctx, kCGInterpolationHigh);
    CGContextDrawImage(ctx, CGRectMake(0, 0, side, side), cg);
    CGContextRelease(ctx);
    return true;
}

// Restrict direct bundle reads to local, non-TCC-protected system/app volumes
// so we never touch remote disks or trigger Documents/Desktop/Downloads prompts.
static bool is_safe_local_bundle(const char *path) {
    static const char *const prefixes[] = {
        "/Applications/",
        "/System/Applications/",
        "/System/Library/",
        "/Library/",
        "/opt/",
    };
    bool allowed = false;
    for (size_t i = 0; i < sizeof(prefixes) / sizeof(prefixes[0]); i++) {
        if (strncmp(path, prefixes[i], strlen(prefixes[i])) == 0) {
            allowed = true;
            break;
        }
    }
    if (!allowed) return false;
    struct statfs fs;
    return statfs(path, &fs) == 0 && (fs.f_flags & MNT_LOCAL);
}

// Decode the smallest representation >= side directly via ImageIO with caching
// disabled, avoiding AppKit/NSImage/IconServices full-res bitmap retention.
static bool extract_icns(NSString *bundlePath, uint8_t *rgba, size_t side) {
    NSString *plistPath = [bundlePath stringByAppendingPathComponent:@"Contents/Info.plist"];
    NSDictionary *plist = [NSDictionary dictionaryWithContentsOfFile:plistPath];
    if (![plist isKindOfClass:NSDictionary.class]) return false;

    NSString *iconName = nil;
    id raw = plist[@"CFBundleIconFile"];
    if ([raw isKindOfClass:NSString.class] && [(NSString *)raw length] > 0) {
        iconName = raw;
    } else {
        id icons = plist[@"CFBundleIcons"];
        id primary = [icons isKindOfClass:NSDictionary.class] ? icons[@"CFBundlePrimaryIcon"] : nil;
        id files = [primary isKindOfClass:NSDictionary.class] ? primary[@"CFBundleIconFiles"] : nil;
        if ([files isKindOfClass:NSArray.class] && [[(NSArray *)files lastObject] isKindOfClass:NSString.class]) {
            iconName = [(NSArray *)files lastObject];
        } else if ([plist[@"CFBundleIconName"] isKindOfClass:NSString.class]) {
            iconName = plist[@"CFBundleIconName"];
        }
    }
    if (iconName.length == 0) return false;
    if (iconName.pathExtension.length == 0) {
        iconName = [iconName stringByAppendingPathExtension:@"icns"];
    }
    NSString *iconPath = [[bundlePath stringByAppendingPathComponent:@"Contents/Resources"]
        stringByAppendingPathComponent:iconName];
    if (![NSFileManager.defaultManager isReadableFileAtPath:iconPath]) return false;

    NSURL *url = [NSURL fileURLWithPath:iconPath];
    NSDictionary *srcOpts = @{(id)kCGImageSourceShouldCache: @NO};
    CGImageSourceRef src = CGImageSourceCreateWithURL((__bridge CFURLRef)url, (__bridge CFDictionaryRef)srcOpts);
    if (!src) return false;

    size_t count = CGImageSourceGetCount(src);
    if (count == 0) {
        CFRelease(src);
        return false;
    }
    size_t bestIdx = 0;
    size_t bestGte = SIZE_MAX;
    size_t bestLt = 0;
    bool foundGte = false;
    for (size_t i = 0; i < count; i++) {
        CFDictionaryRef props = CGImageSourceCopyPropertiesAtIndex(src, i, NULL);
        if (!props) continue;
        NSDictionary *d = CFBridgingRelease(props);
        size_t w = [d[(id)kCGImagePropertyPixelWidth] unsignedIntegerValue];
        size_t h = [d[(id)kCGImagePropertyPixelHeight] unsignedIntegerValue];
        size_t dim = w > h ? w : h;
        if (dim >= side) {
            if (dim < bestGte) {
                bestGte = dim;
                bestIdx = i;
                foundGte = true;
            }
        } else if (!foundGte && dim > bestLt) {
            bestLt = dim;
            bestIdx = i;
        }
    }
    NSDictionary *thumbOpts = @{
        (id)kCGImageSourceCreateThumbnailFromImageAlways: @YES,
        (id)kCGImageSourceThumbnailMaxPixelSize: @(side),
        (id)kCGImageSourceCreateThumbnailWithTransform: @YES,
        (id)kCGImageSourceShouldCache: @NO,
        (id)kCGImageSourceShouldCacheImmediately: @NO,
    };
    CGImageRef cg = CGImageSourceCreateThumbnailAtIndex(src, bestIdx, (__bridge CFDictionaryRef)thumbOpts);
    CFRelease(src);
    if (!cg) return false;
    bool ok = draw_cgimage(cg, rgba, side);
    CGImageRelease(cg);
    return ok;
}

// 0 = missing, 1 = matched by bundle, 2 = matched only by PID.
uint8_t mr_icon(const char *path, int32_t pid, uint8_t *rgba, size_t side) {
    @autoreleasepool {
        NSString *file = [NSString stringWithUTF8String:path];
        if (!file) return 0;
        // Fast path: decode local non-TCC bundle .icns directly via ImageIO at
        // 32px without touching AppKit/NSWorkspace or IconServices caches.
        if (is_safe_local_bundle(path) && extract_icns(file, rgba, side)) {
            return 1;
        }
        // Fallback for Assets.car-only Apple apps or bundles under user dirs.
        // Try O(1) PID lookup first before scanning runningApplications.
        NSImage *image = nil;
        bool bundleMatch = false;
        NSRunningApplication *byPid = [NSRunningApplication runningApplicationWithProcessIdentifier:pid];
        if (byPid) {
            image = byPid.icon;
            bundleMatch = [byPid.bundleURL.path isEqualToString:file];
        }
        if (!image) {
            for (NSRunningApplication *app in NSWorkspace.sharedWorkspace.runningApplications) {
                if ([app.bundleURL.path isEqualToString:file]) {
                    image = app.icon;
                    bundleMatch = true;
                    break;
                }
            }
        }
        if (!image) return 0;
        // Request a 1x `side x side` representation explicitly so AppKit does
        // not decode and cache a 512px/1024px representation.
        CGRect rect = CGRectMake(0, 0, side, side);
        NSDictionary *hints = @{NSImageHintCTM: [NSAffineTransform transform]};
        CGImageRef cg = [image CGImageForProposedRect:&rect context:nil hints:hints];
        if (!draw_cgimage(cg, rgba, side)) return 0;
        return bundleMatch ? 1 : 2;
    }
}

static uint64_t usec(struct timeval t) {
    return (uint64_t)t.tv_sec * 1000000 + t.tv_usec;
}

// start time is a Unix timestamp in microseconds, available even for system tasks.
static uint64_t started(pid_t pid) {
    int mib[] = {CTL_KERN, KERN_PROC, KERN_PROC_PID, pid};
    struct kinfo_proc p;
    size_t size = sizeof(p);
    if (sysctl(mib, 4, &p, &size, NULL, 0) || size != sizeof(p)) return 0;
    return usec(p.kp_proc.p_starttime);
}

bool mr_path(int pid, uint64_t start, char *buf, uint32_t size) {
    return start && proc_pidpath(pid, buf, size) > 0 && started(pid) == start;
}

typedef struct {
    uint64_t start, cpu_ns, memory, read, write;
    uint32_t pid, parent, threads;
    bool task, disk;
    char name[MAXCOMLEN+1];
} MRProcess;

size_t mr_kinfo_proc_size(void) {
    return sizeof(struct kinfo_proc);
}

size_t mr_processes(MRProcess *rows, size_t capacity, void *scratch, size_t scratch_bytes) {
    int mib[] = {CTL_KERN, KERN_PROC, KERN_PROC_ALL, 0};
    size_t needed = capacity * sizeof(struct kinfo_proc);
    size_t size = needed;
    bool owned = !scratch || scratch_bytes < needed;
    struct kinfo_proc *ps = owned ? calloc(capacity, sizeof(*ps)) : (struct kinfo_proc *)scratch;
    if (!ps) return 0;
    if (sysctl(mib, 4, ps, &size, NULL, 0)) {
        if (owned) free(ps);
        return errno == ENOMEM ? capacity : 0;
    }
    mach_timebase_info_data_t clock;
    if (mach_timebase_info(&clock) != KERN_SUCCESS || !clock.denom) {
        if (owned) free(ps);
        return 0;
    }
    size_t n = 0;
    for (size_t i = 0; i < size/sizeof(*ps); i++) {
        struct extern_proc *p = &ps[i].kp_proc;
        if (p->p_pid < 0 || p->p_stat == SZOMB) continue;
        MRProcess *row = &rows[n++];
        *row = (MRProcess){.pid=p->p_pid, .start=usec(p->p_starttime),
                           .parent=ps[i].kp_eproc.e_ppid};
        memcpy(row->name, p->p_comm, MAXCOMLEN);
        struct proc_taskinfo task;
        if (proc_pidinfo(p->p_pid, PROC_PIDTASKINFO, 0, &task, sizeof(task)) != sizeof(task)) continue;
        row->task = true;
        row->threads = task.pti_threadnum;
        row->memory = task.pti_resident_size;
        uint64_t ticks = task.pti_total_user + task.pti_total_system;
        struct rusage_info_v4 usage = {};
        if (proc_pid_rusage(p->p_pid, RUSAGE_INFO_V4, (rusage_info_t *)&usage) == 0) {
            row->disk = true;
            row->read = usage.ri_diskio_bytesread;
            row->write = usage.ri_diskio_byteswritten;
            row->memory = usage.ri_phys_footprint;
            ticks = usage.ri_user_time + usage.ri_system_time;
        }
        row->cpu_ns = (__uint128_t)ticks * clock.numer / clock.denom;
    }
    if (owned) free(ps);
    return n;
}

uint32_t mr_ticks(uint32_t *out, uint32_t capacity) {
    processor_info_array_t raw = NULL;
    mach_msg_type_number_t length = 0;
    natural_t n = 0;
    mach_port_t host = mach_host_self();
    kern_return_t rc = host_processor_info(host, PROCESSOR_CPU_LOAD_INFO, &n, &raw, &length);
    mach_port_deallocate(mach_task_self(), host);
    if (rc != KERN_SUCCESS) return 0;
    if (length <= capacity) memcpy(out, raw, length*sizeof(*raw));
    vm_deallocate(mach_task_self(), (vm_address_t)raw, length*sizeof(*raw));
    return length <= capacity ? length : 0;
}

uint64_t mr_uptime(void) {
    struct timeval boot;
    size_t len = sizeof(boot);
    if (sysctlbyname("kern.boottime", &boot, &len, NULL, 0) != 0) return 0;
    return time(NULL) - boot.tv_sec;
}

// This clock includes sleep, unlike mach_absolute_time. It also ignores
// corrections to the calendar clock, so they cannot reorder the history.
uint64_t mr_continuous_ns(void) {
    mach_timebase_info_data_t clock;
    if (mach_timebase_info(&clock) != KERN_SUCCESS || !clock.denom) return 0;
    return (__uint128_t)mach_continuous_time() * clock.numer / clock.denom;
}

// User-requested sampling continues while the window is hidden. This activity
// does not hold the display or the computer awake. Pause and exit both end it.
void *mr_begin_sampling(void) {
    @autoreleasepool {
        id token = [NSProcessInfo.processInfo
            beginActivityWithOptions:NSActivityUserInitiatedAllowingIdleSystemSleep
            reason:@"Record MacRes resource history"];
        return (__bridge_retained void *)token;
    }
}

void mr_end_sampling(void *handle) {
    @autoreleasepool {
        id token = (__bridge_transfer id)handle;
        if (token) [NSProcessInfo.processInfo endActivity:token];
    }
}

static id property(io_registry_entry_t entry, CFStringRef key) {
    return CFBridgingRelease(IORegistryEntryCreateCFProperty(entry, key, NULL, 0));
}

static io_iterator_t services(const char *name) {
    io_iterator_t it = 0;
    if (IOServiceGetMatchingServices(kIOMainPortDefault, IOServiceMatching(name), &it) != KERN_SUCCESS) return 0;
    return it;
}

typedef void (*Client)(void *, uint64_t, int, uint64_t);
typedef struct {
    int32_t util, renderer, tiler;
    uint64_t in_use, allocated;
    bool memory;
} MRGraphics;

bool mr_graphics(MRGraphics *stats, void *ctx, Client client) {
    @autoreleasepool {
        io_iterator_t gpus = services("IOAccelerator");
        if (!gpus) return false;
        bool ok = false;
        io_object_t gpu;
        while ((gpu = IOIteratorNext(gpus))) {
            NSDictionary *perf = property(gpu, CFSTR("PerformanceStatistics"));
            if ([perf isKindOfClass:NSDictionary.class]) {
                if (perf[@"Device Utilization %"]) stats->util = [perf[@"Device Utilization %"] intValue];
                if (perf[@"Renderer Utilization %"]) stats->renderer = [perf[@"Renderer Utilization %"] intValue];
                if (perf[@"Tiler Utilization %"]) stats->tiler = [perf[@"Tiler Utilization %"] intValue];
                if (perf[@"In use system memory"] && perf[@"Alloc system memory"]) {
                    stats->memory = true;
                    stats->in_use = [perf[@"In use system memory"] unsignedLongLongValue];
                    stats->allocated = [perf[@"Alloc system memory"] unsignedLongLongValue];
                }
            }
            io_iterator_t it;
            if (IORegistryEntryGetChildIterator(gpu, kIOServicePlane, &it) == KERN_SUCCESS) {
                // A client can disappear during the walk. Duplicate IDs on a retry
                // replace the earlier value in the receiving map.
                for (int attempt = 0; attempt < 3; attempt++) {
                    io_object_t obj;
                    while ((obj = IOIteratorNext(it))) {
                        @autoreleasepool {
                            uint64_t ident;
                            NSString *owner = property(obj, CFSTR("IOUserClientCreator"));
                            NSArray *queues = property(obj, CFSTR("AppUsage"));
                            int pid = 0;
                            if ([owner isKindOfClass:NSString.class] && [queues isKindOfClass:NSArray.class]
                                && sscanf(owner.UTF8String, "pid %d", &pid) == 1 && pid > 0
                                && IORegistryEntryGetRegistryEntryID(obj, &ident) == KERN_SUCCESS) {
                                uint64_t ns = 0;
                                for (NSDictionary *q in queues) {
                                    if (![q isKindOfClass:NSDictionary.class]) continue;
                                    NSNumber *t = q[@"accumulatedGPUTime"];
                                    if ([t isKindOfClass:NSNumber.class] && t.longLongValue >= 0) ns += t.unsignedLongLongValue;
                                }
                                client(ctx, ident, pid, ns);
                                ok = true;
                            }
                        }
                        IOObjectRelease(obj);
                    }
                    if (IOIteratorIsValid(it)) break;
                    IOIteratorReset(it);
                }
                IOObjectRelease(it);
            }
            IOObjectRelease(gpu);
        }
        IOObjectRelease(gpus);
        return ok;
    }
}

typedef void (*Drive)(void *, uint64_t, const char *, const char *, uint64_t, uint64_t, uint64_t);

void mr_drives(void *ctx, Drive drive) {
    @autoreleasepool {
        io_iterator_t drivers = services("IOBlockStorageDriver");
        if (!drivers) return;
        io_object_t d;
        while ((d = IOIteratorNext(drivers))) {
            NSDictionary *device = CFBridgingRelease(IORegistryEntrySearchCFProperty(d,
                kIOServicePlane, CFSTR("Device Characteristics"), NULL,
                kIORegistryIterateRecursively | kIORegistryIterateParents));
            NSDictionary *s = property(d, CFSTR("Statistics"));
            uint64_t ident;
            io_registry_entry_t media = 0;
            if (![device[@"Product Name"] isEqual:@"Disk Image"] && s[@"Bytes (Read)"] && s[@"Bytes (Write)"]
                && IORegistryEntryGetRegistryEntryID(d, &ident) == KERN_SUCCESS
                && IORegistryEntryGetChildEntry(d, kIOServicePlane, &media) == KERN_SUCCESS) {
                NSString *bsd = property(media, CFSTR("BSD Name"));
                NSString *model = device[@"Product Name"];
                NSNumber *size = property(media, CFSTR("Size"));
                if (bsd) drive(ctx, ident, bsd.UTF8String, (model ?: @"Physical drive").UTF8String,
                    size.unsignedLongLongValue, [s[@"Bytes (Read)"] unsignedLongLongValue],
                    [s[@"Bytes (Write)"] unsignedLongLongValue]);
                IOObjectRelease(media);
            }
            IOObjectRelease(d);
        }
        IOObjectRelease(drivers);
    }
}

// Mapping a mounted filesystem back to its physical driver works for APFS
// synthesized disks too. Only inspect locally mounted user data filesystems.
typedef void (*Volume)(void *, uint64_t, uint64_t, uint64_t);
void mr_volumes(void *ctx, Volume volume) {
    struct statfs *mounts = NULL;
    int count = getmntinfo_r_np(&mounts, MNT_NOWAIT);
    for (int i = 0; i < count; i++) {
        struct statfs *s = &mounts[i];
        if (!(s->f_flags & MNT_LOCAL) || strncmp(s->f_mntfromname, "/dev/disk", 9)) continue;
        if (strcmp(s->f_mntonname, "/System/Volumes/Data") && strncmp(s->f_mntonname, "/Volumes/", 9)) continue;
        io_object_t entry = IOServiceGetMatchingService(kIOMainPortDefault,
            IOBSDNameMatching(kIOMainPortDefault, 0, s->f_mntfromname+5));
        while (entry) {
            io_object_t next = 0;
            if (IOObjectConformsTo(entry, "IOBlockStorageDriver")) {
                uint64_t ident;
                if (IORegistryEntryGetRegistryEntryID(entry, &ident) == KERN_SUCCESS)
                    volume(ctx, ident, s->f_blocks * s->f_bsize, s->f_bavail * s->f_bsize);
            } else {
                IORegistryEntryGetParentEntry(entry, kIOServicePlane, &next);
            }
            IOObjectRelease(entry);
            entry = next;
        }
    }
    free(mounts);
}
_Static_assert(sizeof(MRProcess) == 72, "MRProcess ABI changed");

// Cocoa owns the normal app menu and traffic lights. The additional commands
// are dispatched to egui on its next frame, even if sampling is paused.
@interface MRMenuTarget : NSObject
@property(nonatomic, assign) void (*dispatchCommand)(uint32_t);
@end
@implementation MRMenuTarget
- (void)performCommand:(NSMenuItem *)item {
    self.dispatchCommand((uint32_t)item.tag);
}
@end

static MRMenuTarget *commands;
static NSMenuItem *askGuide;
static NSMenuItem *appPatterns;

void mr_advisor(bool enabled) {
    askGuide.hidden = !enabled;
    appPatterns.hidden = !enabled;
}

void mr_guide_name(const char *name) {
    @autoreleasepool {
        askGuide.title = [NSString stringWithFormat:@"Ask %s…", name];
    }
}

static NSMenuItem *action(NSString *title, NSString *key, NSInteger tag) {
    NSMenuItem *item = [[NSMenuItem alloc] initWithTitle:title
        action:@selector(performCommand:) keyEquivalent:key];
    item.target = commands;
    item.tag = tag;
    return item;
}

static NSMenu *submenu(NSString *title) {
    NSMenuItem *item = [NSApp.mainMenu addItemWithTitle:title action:NULL keyEquivalent:@""];
    item.submenu = [[NSMenu alloc] initWithTitle:title];
    return item.submenu;
}

void mr_menu(void (*dispatch)(uint32_t)) {
    @autoreleasepool {
        if (commands || !NSApp.mainMenu.numberOfItems) return;
        commands = [MRMenuTarget new];
        commands.dispatchCommand = dispatch;
        NSMenu *appMenu = [NSApp.mainMenu itemAtIndex:0].submenu;
        [appMenu insertItem:action(@"Settings…", @",", 10) atIndex:MIN(1, appMenu.numberOfItems)];
        NSMenu *view = submenu(@"View");
        [view addItem:action(@"Dashboard", @"0", 0)];
        [view addItem:action(@"Edit Layout…", @"l", 17)];
        [view addItem:action(@"Pause or Resume Sampling", @"p", 11)];
        [view addItem:NSMenuItem.separatorItem];
        NSArray *names = @[@"CPU", @"GPU", @"Memory", @"Power", @"Network", @"Disk I/O"];
        for (NSInteger i = 1; i <= 6; i++)
            [view addItem:action(names[i-1], [@(i) stringValue], i)];
        [view addItem:NSMenuItem.separatorItem];
        [view addItem:action(@"Full Process List", @"7", 8)];
        [view addItem:action(@"Containers", @"8", 13)];
        appPatterns = action(@"App Patterns", @"9", 14);
        [view addItem:appPatterns];
        askGuide = action(@"Ask Byte…", @"b", 9);
        [view addItem:askGuide];
        [view addItem:NSMenuItem.separatorItem];
        [view addItem:action(@"Filter List…", @"f", 7)];
        [view addItem:action(@"Group by Application", @"g", 12)];
        [view addItem:NSMenuItem.separatorItem];
        [view addItem:action(@"Swarm", @"k", 15)];
        [view addItem:action(@"Swarm Report…", @"r", 16)];
        NSMenu *window = submenu(@"Window");
        [window addItemWithTitle:@"Minimize" action:@selector(performMiniaturize:) keyEquivalent:@"m"];
        [window addItemWithTitle:@"Zoom" action:@selector(performZoom:) keyEquivalent:@""];
        NSMenuItem *full = [window addItemWithTitle:@"Enter Full Screen"
            action:@selector(toggleFullScreen:) keyEquivalent:@"f"];
        full.keyEquivalentModifierMask = NSEventModifierFlagCommand | NSEventModifierFlagControl;
        [window addItem:NSMenuItem.separatorItem];
        [window addItemWithTitle:@"Close" action:@selector(performClose:) keyEquivalent:@"w"];
        NSApp.windowsMenu = window;
    }
}

bool mr_window_frame(float *frame) {
    @autoreleasepool {
        NSScreen *primary = NSScreen.screens.firstObject;
        if (!primary) return false;
        NSRect visible = primary.visibleFrame;
        CGFloat w = MIN(frame[2], MAX(740, visible.size.width - 24));
        CGFloat h = MIN(frame[3], MAX(480, visible.size.height - 24));
        frame[0] = round(NSMidX(visible) - w / 2);
        frame[1] = round(NSMaxY(primary.frame) - NSMidY(visible) - h / 2);
        frame[2] = w;
        frame[3] = h;
        return true;
    }
}

// Clicking the Dock icon or switching back unhides an app without extra code.
void mr_hide(void) {
    @autoreleasepool {
        [NSApp hide:nil];
    }
}

void mr_startup_error(const char *message) {
    @autoreleasepool {
        NSAlert *alert = [[NSAlert alloc] init];
        alert.messageText = @"MacRes couldn’t open the dashboard.";
        alert.informativeText = [NSString stringWithUTF8String:message];
        [alert runModal];
    }
}
