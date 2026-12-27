#import "tiling.h"
#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>

extern AXError _AXUIElementGetWindow(AXUIElementRef window, CGWindowID *number);

static tiling_Frame frameFromRect(CGRect rect) {
    return (tiling_Frame){rect.origin.x, rect.origin.y, rect.size.width, rect.size.height};
}

static CGRect rectFromFrame(tiling_Frame frame) {
    return CGRectMake(frame.x, frame.y, frame.width, frame.height);
}

static id attribute(AXUIElementRef element, CFStringRef key) {
    CFTypeRef object = NULL;
    AXUIElementCopyAttributeValue(element, key, &object);
    return CFBridgingRelease(object);
}

static id focusedWindow(pid_t pid) {
    if (pid <= 0)
        return nil;
    id app = CFBridgingRelease(AXUIElementCreateApplication(pid));
    return attribute((__bridge AXUIElementRef)app, kAXFocusedWindowAttribute);
}

bool remains_focused(uint64_t element) {
    AXUIElementRef window = (AXUIElementRef)element;
    pid_t pid = NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier;
    return [focusedWindow(pid) isEqual:(__bridge id)window];
}

static bool readFrame(AXUIElementRef window, CGRect *frame) {
    id position = attribute(window, kAXPositionAttribute);
    id size = attribute(window, kAXSizeAttribute);
    return position && size &&
           AXValueGetValue((__bridge AXValueRef)position, kAXValueCGPointType, &frame->origin) &&
           AXValueGetValue((__bridge AXValueRef)size, kAXValueCGSizeType, &frame->size);
}

static NSScreen *screenForFrame(CGRect frame) {
    NSScreen *selected = nil;
    CGFloat top = NSScreen.screens.firstObject.frame.size.height;
    CGFloat best = 0;
    for (NSScreen *screen in NSScreen.screens) {
        CGRect bounds = screen.frame;
        bounds.origin.y = top - CGRectGetMaxY(bounds);
        CGRect overlap = CGRectIntersection(frame, bounds);
        CGFloat pixels = CGRectGetWidth(overlap) * CGRectGetHeight(overlap);
        if (pixels <= best)
            continue;
        best = pixels;
        selected = screen;
    }
    return selected;
}

static CGRect workArea(NSScreen *screen) {
    CGRect rect = screen.visibleFrame;
    rect.origin.y = NSScreen.screens.firstObject.frame.size.height - CGRectGetMaxY(rect);
    return rect;
}

static bool locate(AXUIElementRef element, tiling_Window *window) {
    CGRect frame;
    Boolean resizable = false, movable = false;
    if ([attribute(element, CFSTR("AXFullScreen")) boolValue] ||
        [attribute(element, kAXMinimizedAttribute) boolValue] ||
        ![attribute(element, kAXSubroleAttribute) isEqual:(__bridge NSString *)kAXStandardWindowSubrole] ||
        AXUIElementIsAttributeSettable(element, kAXSizeAttribute, &resizable) != kAXErrorSuccess ||
        AXUIElementIsAttributeSettable(element, kAXPositionAttribute, &movable) != kAXErrorSuccess ||
        !resizable || !movable || !readFrame(element, &frame))
        return false;
    window->element = (uint64_t)element;
    window->frame = frameFromRect(frame);
    NSScreen *screen = screenForFrame(frame);
    if (!screen)
        return false;
    window->display = [screen.deviceDescription[@"NSScreenNumber"] unsignedIntValue];
    window->area = frameFromRect(workArea(screen));
    return true;
}

static bool eligible(pid_t pid) {
    pid_t scope = (pid_t)[NSUserDefaults.standardUserDefaults integerForKey:@"HalvesOnlyPID"];
    return pid != getpid() && (!scope || scope == pid);
}

const char *arrange_windows(uint64_t desktop, tiling_Half side, bool manual) {
    @autoreleasepool {
        pid_t front = NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier;
        __attribute__((objc_precise_lifetime)) id focused = eligible(front) ? focusedWindow(front) : nil;
        if (!desktop) {
            tiling_Window window = {.focused = true};
            bool found = focused && locate((__bridge AXUIElementRef)focused, &window);
            return halves_update(desktop, &window, found, NULL, 0, side, manual);
        }
        NSMutableData *alive = [NSMutableData data];
        NSMutableData *snapshot = [NSMutableData data];
        __attribute__((objc_precise_lifetime)) NSMutableArray *elements = [NSMutableArray array];
        NSMutableDictionary<NSNumber *, NSMutableSet *> *visible = [NSMutableDictionary dictionary];
        NSArray *windows =
            CFBridgingRelease(CGWindowListCopyWindowInfo(kCGWindowListOptionAll, kCGNullWindowID));
        for (NSDictionary *entry in windows) {
            NSNumber *pid = entry[(__bridge NSString *)kCGWindowOwnerPID];
            if ([entry[(__bridge NSString *)kCGWindowLayer] intValue] || !eligible(pid.intValue))
                continue;
            NSNumber *number = entry[(__bridge NSString *)kCGWindowNumber];
            CGWindowID windowID = number.unsignedIntValue;
            [alive appendBytes:&windowID length:sizeof(windowID)];
            if (![entry[(__bridge NSString *)kCGWindowIsOnscreen] boolValue])
                continue;
            if (!visible[pid])
                visible[pid] = [NSMutableSet set];
            [visible[pid] addObject:number];
        }
        for (NSNumber *pid in visible) {
            NSRunningApplication *running =
                [NSRunningApplication runningApplicationWithProcessIdentifier:pid.intValue];
            if (!running || running.hidden ||
                running.activationPolicy != NSApplicationActivationPolicyRegular)
                continue;
            id app = CFBridgingRelease(AXUIElementCreateApplication(pid.intValue));
            for (id item in attribute((__bridge AXUIElementRef)app, kAXWindowsAttribute)) {
                AXUIElementRef element = (__bridge AXUIElementRef)item;
                tiling_Window window = {.focused = [focused isEqual:item]};
                if (_AXUIElementGetWindow(element, &window.id) != kAXErrorSuccess ||
                    ![visible[pid] containsObject:@(window.id)] || !locate(element, &window))
                    continue;
                [elements addObject:item];
                [snapshot appendBytes:&window length:sizeof(window)];
            }
        }
        return halves_update(desktop, snapshot.bytes, snapshot.length / sizeof(tiling_Window), alive.bytes,
                             alive.length / sizeof(CGWindowID), side, manual);
    }
}

static bool writeAttribute(AXUIElementRef window, CFStringRef key, AXValueType type,
                           const void *measurement) {
    id object = CFBridgingRelease(AXValueCreate(type, measurement));
    return AXUIElementSetAttributeValue(window, key, (__bridge CFTypeRef)object) == kAXErrorSuccess;
}

static bool place(AXUIElementRef window, CGRect target, CGRect *actual) {
    if (!CGSizeEqualToSize(target.size, actual->size) &&
        !writeAttribute(window, kAXSizeAttribute, kAXValueCGSizeType, &target.size))
        return false;
    if (!CGPointEqualToPoint(target.origin, actual->origin) &&
        !writeAttribute(window, kAXPositionAttribute, kAXValueCGPointType, &target.origin))
        return false;
    if (!readFrame(window, actual))
        return false;
    if (actual->size.width < target.size.width || actual->size.height < target.size.height) {
        if (!writeAttribute(window, kAXSizeAttribute, kAXValueCGSizeType, &target.size))
            return false;
        return readFrame(window, actual);
    }
    return true;
}

bool place_window(uint64_t element, const tiling_Frame *target, tiling_Frame *actual) {
    CGRect frame = rectFromFrame(*actual);
    bool placed = place((AXUIElementRef)element, rectFromFrame(*target), &frame);
    *actual = frameFromRect(frame);
    return placed;
}

static NSMutableDictionary<NSNumber *, id> *observers;
static void (*refreshLayout)(bool);
static id mouseUp;
static bool scheduled;
static bool edited;
static bool pending;

static void queueLayout(bool manual) {
    if (!refreshLayout)
        return;
    pending = true;
    edited |= manual;
    if (scheduled || (NSEvent.pressedMouseButtons & 1))
        return;
    scheduled = true;
    dispatch_async(dispatch_get_main_queue(), ^{
      scheduled = false;
      if (!refreshLayout || (NSEvent.pressedMouseButtons & 1))
          return;
      pending = false;
      bool drag = edited;
      edited = false;
      refreshLayout(drag);
    });
}

static void changed(__unused AXObserverRef observer, __unused AXUIElementRef element, CFStringRef name,
                    __unused void *context) {
    if (CFEqual(name, kAXWindowMovedNotification) || CFEqual(name, kAXWindowResizedNotification)) {
        if (NSEvent.pressedMouseButtons & 1)
            edited = true;
        return;
    }
    queueLayout(false);
}

static void attach(NSRunningApplication *app) {
    pid_t pid = app.processIdentifier;
    if (!observers || !eligible(pid) || app.activationPolicy != NSApplicationActivationPolicyRegular ||
        observers[@(pid)])
        return;
    AXObserverRef observer;
    if (AXObserverCreate(pid, changed, &observer) != kAXErrorSuccess)
        return;
    id owner = CFBridgingRelease(AXUIElementCreateApplication(pid));
    CFStringRef names[] = {kAXWindowCreatedNotification,       kAXUIElementDestroyedNotification,
                           kAXWindowMiniaturizedNotification,  kAXWindowDeminiaturizedNotification,
                           kAXWindowMovedNotification,         kAXWindowResizedNotification,
                           kAXFocusedWindowChangedNotification};
    for (size_t i = 0; i < sizeof(names) / sizeof(names[0]); ++i) {
        AXObserverAddNotification(observer, (__bridge AXUIElementRef)owner, names[i], NULL);
    }
    CFRunLoopAddSource(CFRunLoopGetMain(), AXObserverGetRunLoopSource(observer), kCFRunLoopCommonModes);
    observers[@(pid)] = CFBridgingRelease(observer);
}

static void detach(NSNumber *pid) {
    AXObserverRef observer = (__bridge AXObserverRef)observers[pid];
    if (!observer)
        return;
    CFRunLoopRemoveSource(CFRunLoopGetMain(), AXObserverGetRunLoopSource(observer), kCFRunLoopCommonModes);
    [observers removeObjectForKey:pid];
}

void watch_windows(bool enabled, void (*refresh)(bool)) {
    if (enabled == (refreshLayout != NULL))
        return;
    refreshLayout = enabled ? refresh : NULL;
    edited = false;
    pending = false;
    if (!enabled) {
        for (NSNumber *pid in observers.allKeys)
            detach(pid);
        observers = nil;
        if (mouseUp)
            [NSEvent removeMonitor:mouseUp];
        mouseUp = nil;
        return;
    }
    observers = [NSMutableDictionary dictionary];
    for (NSRunningApplication *app in NSWorkspace.sharedWorkspace.runningApplications)
        attach(app);
    mouseUp =
        [NSEvent addGlobalMonitorForEventsMatchingMask:NSEventMaskLeftMouseUp | NSEventMaskLeftMouseDragged
                                               handler:^(NSEvent *event) {
                                                 if (event.type == NSEventTypeLeftMouseDragged)
                                                     edited = true;
                                                 else if (edited || pending)
                                                     queueLayout(edited);
                                               }];
    queueLayout(false);
}

void observe_activation(void (*refresh)(void)) {
    NSNotificationCenter *center = NSWorkspace.sharedWorkspace.notificationCenter;
    for (NSString *name in @[
             NSWorkspaceDidActivateApplicationNotification, NSWorkspaceDidLaunchApplicationNotification,
             NSWorkspaceDidTerminateApplicationNotification, NSWorkspaceDidHideApplicationNotification,
             NSWorkspaceDidUnhideApplicationNotification, NSWorkspaceActiveSpaceDidChangeNotification,
             NSWorkspaceDidWakeNotification
         ]) {
        [center addObserverForName:name
                            object:nil
                             queue:NSOperationQueue.mainQueue
                        usingBlock:^(NSNotification *note) {
                          if ([name isEqual:NSWorkspaceDidActivateApplicationNotification])
                              refresh();
                          if (!refreshLayout)
                              return;
                          NSRunningApplication *app = note.userInfo[NSWorkspaceApplicationKey];
                          if (app && !eligible(app.processIdentifier))
                              return;
                          if ([name isEqual:NSWorkspaceDidTerminateApplicationNotification])
                              detach(@(app.processIdentifier));
                          else if (app)
                              attach(app);
                          queueLayout(false);
                        }];
    }
    [NSNotificationCenter.defaultCenter addObserverForName:NSApplicationDidChangeScreenParametersNotification
                                                    object:nil
                                                     queue:NSOperationQueue.mainQueue
                                                usingBlock:^(__unused NSNotification *note) {
                                                  queueLayout(false);
                                                }];
}

int saved_mode(void) {
    NSUserDefaults *defaults = NSUserDefaults.standardUserDefaults;
    [defaults registerDefaults:@{@"HalvesMode" : @1}];
    return (int)[defaults integerForKey:@"HalvesMode"];
}
void store_mode(int mode) { [NSUserDefaults.standardUserDefaults setInteger:mode forKey:@"HalvesMode"]; }

bool guide_seen(void) { return [NSUserDefaults.standardUserDefaults boolForKey:@"HalvesGuideSeen"]; }

void mark_guide_seen(void) { [NSUserDefaults.standardUserDefaults setBool:YES forKey:@"HalvesGuideSeen"]; }

static pid_t settingsPID(void) {
    NSRunningApplication *app = NSWorkspace.sharedWorkspace.frontmostApplication;
    return [app.bundleIdentifier isEqualToString:@"com.apple.systempreferences"] ? app.processIdentifier : 0;
}

void watch_settings(bool enabled, void (*refresh)(void)) {
    static NSTimer *timer;
    static id drag;
    if (enabled == (timer != nil) || (enabled && !settingsPID()))
        return;
    if (!enabled) {
        [timer invalidate];
        timer = nil;
        [NSEvent removeMonitor:drag];
        drag = nil;
        return;
    }
    timer = [NSTimer scheduledTimerWithTimeInterval:NSEvent.doubleClickInterval
                                           repeats:YES
                                             block:^(__unused NSTimer *tick) { refresh(); }];
    drag = [NSEvent addGlobalMonitorForEventsMatchingMask:NSEventMaskLeftMouseDragged | NSEventMaskLeftMouseUp
                                                  handler:^(__unused NSEvent *event) { refresh(); }];
}

int settings_position(float width, float height, float *x, float *y) {
    pid_t pid = settingsPID();
    if (!pid)
        return 0;
    NSArray *windows = CFBridgingRelease(CGWindowListCopyWindowInfo(
        kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements, kCGNullWindowID));
    CGRect frame = CGRectZero;
    for (NSDictionary *entry in windows) {
        if ([entry[(__bridge NSString *)kCGWindowOwnerPID] intValue] != pid ||
            [entry[(__bridge NSString *)kCGWindowLayer] intValue] != 0)
            continue;
        CGRect bounds;
        NSDictionary *rect = entry[(__bridge NSString *)kCGWindowBounds];
        if (CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)rect, &bounds) &&
            bounds.size.width * bounds.size.height > frame.size.width * frame.size.height)
            frame = bounds;
    }
    NSScreen *screen = screenForFrame(frame);
    if (!screen)
        return 0;
    CGRect area = workArea(screen);
    CGFloat gap = 12;
    bool right = CGRectGetMaxX(frame) + gap + width <= CGRectGetMaxX(area);
    CGFloat origin = right ? CGRectGetMaxX(frame) + gap : CGRectGetMinX(frame) - gap - width;
    *x = round(MIN(MAX(origin, CGRectGetMinX(area)), CGRectGetMaxX(area) - width));
    *y = round(MIN(MAX(CGRectGetMidY(frame) - height / 2, CGRectGetMinY(area)), CGRectGetMaxY(area) - height));
    return right ? 1 : -1;
}
