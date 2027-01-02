// Tells a Ferry that runs behind everything that somebody's using it, so what it only does in front of you can be checked without
// taking the screen, or waking it. Its own window never comes onto the screen, so a clear one the size of a dot stands in for it.
// They look away while the file IN_FRONT_AWAY names is there. Only stats-mac.py loads this.
#import <AppKit/AppKit.h>
#import <objc/runtime.h>

static BOOL here = YES;
static NSWindow *dot;

static boolean_t lit(CGDirectDisplayID _) { return false; }
__attribute__((used, section("__DATA,__interpose"))) static struct { const void *ours, *theirs; } asleep = {lit, CGDisplayIsAsleep};

__attribute__((constructor)) static void start(void) {
  const char *name = getenv("IN_FRONT_AWAY");
  if (!name) return;
  NSString *away = @(name);
  unsetenv("DYLD_INSERT_LIBRARIES");
  class_replaceMethod(NSApplication.class, @selector(isActive), imp_implementationWithBlock(^BOOL(id _) { return here; }), "B@:");
  class_replaceMethod(NSWindow.class, @selector(occlusionState), imp_implementationWithBlock(^NSWindowOcclusionState(id _) { return NSWindowOcclusionStateVisible; }), "Q@:");
  [NSTimer scheduledTimerWithTimeInterval:0.1 repeats:YES block:^(NSTimer *_) {
    if (!dot && NSApp.windows.count) {
      dot = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 1, 1) styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
      dot.releasedWhenClosed = NO;
      dot.alphaValue = 0;
      dot.ignoresMouseEvents = YES;
      [dot orderBack:nil];
    }
    BOOL now = ![NSFileManager.defaultManager fileExistsAtPath:away];
    if (now == here) return;
    here = now;
    [NSNotificationCenter.defaultCenter postNotificationName:now ? NSApplicationDidBecomeActiveNotification : NSApplicationDidResignActiveNotification object:NSApp];
  }];
}
