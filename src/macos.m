#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>

static id attribute(AXUIElementRef element, CFStringRef key) {
    CFTypeRef object = NULL;
    AXUIElementCopyAttributeValue(element, key, &object);
    return CFBridgingRelease(object);
}

static id focusedWindow(pid_t pid) {
    id app = CFBridgingRelease(AXUIElementCreateApplication(pid));
    return attribute((__bridge AXUIElementRef)app, kAXFocusedWindowAttribute);
}

static bool readFrame(AXUIElementRef window, CGRect *frame) {
    id position = attribute(window, kAXPositionAttribute);
    id size = attribute(window, kAXSizeAttribute);
    return position && size &&
        AXValueGetValue((__bridge AXValueRef)position, kAXValueCGPointType, &frame->origin) &&
        AXValueGetValue((__bridge AXValueRef)size, kAXValueCGSizeType, &frame->size);
}

bool capture_window(pid_t *pid, CGRect *area, void **retained) {
    *pid = NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier;
    if (*pid <= 0) return false;
    id focused = focusedWindow(*pid);
    if (!focused) return false;
    AXUIElementRef window = (__bridge AXUIElementRef)focused;
    Boolean resizable = false;
    CGRect frame;
    if ([attribute(window, CFSTR("AXFullScreen")) boolValue] ||
        AXUIElementIsAttributeSettable(window, kAXSizeAttribute, &resizable) != kAXErrorSuccess ||
        !resizable || !readFrame(window, &frame)) return false;

    CGFloat top = NSScreen.screens.firstObject.frame.size.height;
    frame.origin.y = top - CGRectGetMaxY(frame);
    CGFloat best = 0;
    for (NSScreen *screen in NSScreen.screens) {
        CGRect overlap = CGRectIntersection(frame, screen.frame);
        CGFloat pixels = CGRectGetWidth(overlap) * CGRectGetHeight(overlap);
        if (pixels > best) {
            best = pixels;
            *area = screen.visibleFrame;
            area->origin.y = top - CGRectGetMaxY(*area);
        }
    }
    if (best == 0) return false;
    *retained = (__bridge_retained void *)focused;
    return true;
}

static bool isFocused(AXUIElementRef window, pid_t pid) {
    return NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier == pid &&
        [focusedWindow(pid) isEqual:(__bridge id)window];
}

bool matches_window(AXUIElementRef window, pid_t pid, CGWindowID number) {
    if (!isFocused(window, pid)) return false;
    NSArray *windows = CFBridgingRelease(CGWindowListCopyWindowInfo(kCGWindowListOptionIncludingWindow, number));
    NSDictionary *bounds = windows.firstObject[(__bridge NSString *)kCGWindowBounds];
    CGRect screenFrame, axFrame;
    return bounds && CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)bounds, &screenFrame) &&
        readFrame(window, &axFrame) && CGRectEqualToRect(CGRectIntegral(screenFrame), CGRectIntegral(axFrame));
}

static bool writeAttribute(AXUIElementRef window, CFStringRef key, AXValueType type, const void *measurement) {
    id object = CFBridgingRelease(AXValueCreate(type, measurement));
    return AXUIElementSetAttributeValue(window, key, (__bridge CFTypeRef)object) == kAXErrorSuccess;
}

bool place_window(AXUIElementRef window, pid_t pid, CGRect target, bool right, bool bottom) {
    if (!isFocused(window, pid)) return false;
    CGRect actual;
    if (!writeAttribute(window, kAXSizeAttribute, kAXValueCGSizeType, &target.size) ||
        !readFrame(window, &actual)) return false;
    CGPoint origin = target.origin;
    if (right) origin.x = CGRectGetMaxX(target) - actual.size.width;
    if (bottom) origin.y = CGRectGetMaxY(target) - actual.size.height;
    if (!writeAttribute(window, kAXPositionAttribute, kAXValueCGPointType, &origin)) return false;
    return CGSizeEqualToSize(actual.size, target.size) ||
        writeAttribute(window, kAXSizeAttribute, kAXValueCGSizeType, &target.size);
}

const char *spaceman_path(void) {
    NSRunningApplication *app = [NSRunningApplication runningApplicationsWithBundleIdentifier:@"anomaly.spaceman"].firstObject;
    return [app.bundleURL URLByAppendingPathComponent:@"Contents/MacOS/spaceman"].fileSystemRepresentation;
}

void observe_activation(void (*refresh)(void)) {
    [NSWorkspace.sharedWorkspace.notificationCenter addObserverForName:NSWorkspaceDidActivateApplicationNotification
        object:nil queue:NSOperationQueue.mainQueue usingBlock:^(__unused NSNotification *note) { refresh(); }];
}

bool is_paused(void) { return [NSUserDefaults.standardUserDefaults boolForKey:@"paused"]; }
void set_paused(bool paused) { [NSUserDefaults.standardUserDefaults setBool:paused forKey:@"paused"]; }
