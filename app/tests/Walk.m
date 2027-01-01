// Loaded into the real Mac app by walk.py. It presses things at random, with real events, and after every few it asks the window
// itself what a click would land on. Anything you can see and can't press is a failure, and so is anything Esc can't get out of.
// The app isn't changed for this, so an old build can be walked too.
#import <AppKit/AppKit.h>
#import <objc/runtime.h>
#include <fcntl.h>
#include <pthread.h>
#include <stdarg.h>
#include <stdatomic.h>

// MARK: What the engine hears

// The engine opens a file for nearly everything it's asked, and never on the thread that draws. So its answers come now, late, as an
// error, or not at all, by what opening one does.
enum { NOW, LATE, WRONG, NEVER };
static NSString *const ways[] = {@"now", @"late", @"error", @"never"};
static atomic_int way = NOW;

static int opens(const char *path, int flags, ...) {
  va_list rest;
  va_start(rest, flags);
  int mode = flags & O_CREAT ? va_arg(rest, int) : 0;
  va_end(rest);
  if (path && !pthread_main_np() && strstr(path, "/Application Support/ferry/")) {
    int is = atomic_load(&way);
    if (is == LATE) usleep(1200 * 1000);
    if (is == WRONG) { errno = EIO; return -1; }
    while (is == NEVER && atomic_load(&way) == NEVER) usleep(20 * 1000);
  }
  return open(path, flags, mode);
}
__attribute__((used, section("__DATA,__interpose"))) static struct { const void *ours, *theirs; } swap[] = {{opens, open}};

// MARK: Chance

static uint64_t chance;
static uint64_t next(void) {
  uint64_t z = (chance += 0x9E3779B97F4A7C15);
  z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9;
  z = (z ^ (z >> 27)) * 0x94D049BB133111EB;
  return z ^ (z >> 31);
}
static int below(int n) { return (int)(next() % (uint64_t)n); }

// MARK: What's in the window

@interface Seen : NSObject
@property NSString *says, *on;
@property NSPoint at;
@property BOOL reached, scrolls, types;
@end
@implementation Seen
@end

/// Not the dark behind "Just the page". It fills the screen once Ferry is the app being used, and it's nobody's to press.
static NSWindow *front(void) {
  NSWindow *main = nil;
  for (NSWindow *w in NSApp.windows)
    if (w.visible && (w.styleMask & NSWindowStyleMaskTitled) && w.frame.size.height > 300 && !w.sheetParent && (!main || w.frame.size.width > main.frame.size.width)) main = w;
  while (main.attachedSheet) main = main.attachedSheet;
  return main;
}

static NSView *under(NSWindow *w, NSPoint at) { return [w.contentView.superview hitTest:at]; }

static NSString *named(NSView *hit) {
  for (NSView *v = hit; v; v = v.superview) if (v.accessibilityIdentifier.length && ![v.accessibilityIdentifier hasPrefix:@"_NS"]) return v.accessibilityIdentifier;
  return NSStringFromClass(hit.class) ?: @"nothing";
}

static BOOL pressable(NSString *role) {
  static NSSet *all;
  if (!all) all = [NSSet setWithArray:@[NSAccessibilityButtonRole, NSAccessibilityLinkRole, NSAccessibilityTextFieldRole, NSAccessibilityTextAreaRole, NSAccessibilityCheckBoxRole, NSAccessibilityRadioButtonRole, NSAccessibilitySliderRole, NSAccessibilityPopUpButtonRole]];
  return role && [all containsObject:role];
}

static void gather(id one, NSWindow *w, BOOL scrolls, int deep, NSMutableArray<Seen *> *into, NSMutableSet *names) {
  if (deep > 60) return;
  NSString *role = [one respondsToSelector:@selector(accessibilityRole)] ? [one accessibilityRole] : nil;
  NSString *name = [one respondsToSelector:@selector(accessibilityIdentifier)] ? [one accessibilityIdentifier] : nil;
  if (name.length) [names addObject:name];
  NSView *view = [one isKindOfClass:NSView.class] ? one : [one isKindOfClass:NSCell.class] ? [one controlView] : nil;
  if (view && pressable(role) && [one isAccessibilityEnabled] && !view.hiddenOrHasHiddenAncestor && name.length) {
    NSRect shown = NSIntersectionRect([view convertRect:NSIntersectionRect(view.visibleRect, view.bounds) toView:nil], w.contentView.superview.bounds);
    if (shown.size.width >= 10 && shown.size.height >= 10) {
      Seen *it = [Seen new];
      it.says = [NSString stringWithFormat:@"%@ “%@”", name, [one accessibilityLabel] ?: @""];
      it.scrolls = scrolls;
      it.types = [role isEqual:NSAccessibilityTextFieldRole] || [role isEqual:NSAccessibilityTextAreaRole];
      // The middle first. Something may lie over part of it, such as a bar over a long list.
      static const double across[] = {0.5, 0.2, 0.8, 0.35, 0.65, 0.06, 0.94};
      for (int y = 0; y < 7 && !it.reached; y++)
        for (int x = 0; x < 7 && !it.reached; x++) {
          NSPoint at = NSMakePoint(NSMinX(shown) + shown.size.width * across[x], NSMinY(shown) + shown.size.height * across[y]);
          NSView *hit = under(w, at);
          if (!it.on) it.on = named(hit);
          if (hit && ([hit isDescendantOf:view] || (it.types && [view isDescendantOf:hit]))) (it.reached = YES, it.at = at);
        }
      [into addObject:it];
    }
  }
  if ([role isEqual:NSAccessibilityScrollAreaRole]) scrolls = YES;
  if ([one respondsToSelector:@selector(accessibilityChildren)]) for (id child in [one accessibilityChildren]) gather(child, w, scrolls, deep + 1, into, names);
}

static NSArray<Seen *> *look(NSMutableSet *names) {
  NSMutableArray *all = [NSMutableArray new];
  NSWindow *w = front();
  if (w) gather(w, w, NO, 0, all, names);
  return all;
}

static BOOL reads(NSSet *names) {
  for (NSString *name in names) if ([name isEqual:@"reading"] || ([name hasPrefix:@"page-"] && [name substringFromIndex:5].intValue)) return YES;
  return NO;
}

static NSCountedSet *been;
static NSMutableArray<NSString *> *did;

/// What's wrong with the window at this moment, or nothing.
static NSString *wrong(BOOL home) {
  NSMutableSet *names = [NSMutableSet new];
  NSArray<Seen *> *all = look(names);
  int reached = 0;
  // Beside an open drawer, a click is for closing it. That's only right while you can see the drawer.
  BOOL drawer = NO;
  for (Seen *it in all) drawer |= it.reached && [it.says hasPrefix:@"view-all "];
  for (Seen *it in all) {
    reached += it.reached;
    // You can scroll a row out from under a bar. Anything else has to be there when you can see it.
    if (!it.reached && !it.scrolls && !(drawer && [it.on isEqual:@"peek-away"])) return [NSString stringWithFormat:@"%@ can be seen and not pressed. A click there lands on %@", it.says, it.on];
  }
  if ([names containsObject:@"chapters"]) [been addObject:@"series"];
  BOOL reading = reads(names);
  if (reading) [been addObject:@"reader"];
  if ([names containsObject:@"dismiss-menu"]) [been addObject:@"menu"];
  if (front().sheetParent) [been addObject:@"sheet"];
  if (!reached && !reading) return all.count ? [NSString stringWithFormat:@"nothing can be pressed, out of %lu. A click lands on %@", all.count, all[0].on] : @"nothing in the window can be pressed";
  if (!reached) {
    // While you read, the controls go. The page has to take a click then, because that's what brings them back.
    NSWindow *w = front();
    NSView *hit = under(w, NSMakePoint(NSMidX(w.contentView.bounds), NSMidY(w.contentView.bounds)));
    BOOL book = NO;
    for (NSView *v = hit; v; v = v.superview) book |= [NSStringFromClass(v.class) hasSuffix:@".Book"] || [NSStringFromClass(v.class) hasSuffix:@".LongPage"] || [v.accessibilityIdentifier isEqual:@"book"];
    if (!book) return [NSString stringWithFormat:@"a click on the page lands on %@", hit.class];
  }
  if (home) {
    if (reading || [names containsObject:@"dismiss-menu"] || front().sheetParent) return @"Esc didn’t get home";
    // With the search open there's no room for the menu on a phone. Closing it is all that's left to do.
    for (Seen *it in all) if (it.reached && ([it.says hasPrefix:@"other "] || [it.says hasPrefix:@"search-close "])) return nil;
    return @"Esc didn’t get home";
  }
  return nil;
}

// MARK: Doing things

static void note(NSString *what) { [did addObject:[NSString stringWithFormat:@"%@ [%@]", what, ways[atomic_load(&way)]]]; }

static void click(NSPoint at, BOOL right) {
  NSWindow *w = front();
  NSEventType types[] = {NSEventTypeMouseMoved, right ? NSEventTypeRightMouseDown : NSEventTypeLeftMouseDown, right ? NSEventTypeRightMouseUp : NSEventTypeLeftMouseUp};
  for (int n = 0; n < 3; n++)
    [NSApp postEvent:[NSEvent mouseEventWithType:types[n] location:at modifierFlags:0 timestamp:NSProcessInfo.processInfo.systemUptime windowNumber:w.windowNumber context:nil eventNumber:0 clickCount:n ? 1 : 0 pressure:n == 1] atStart:NO];
}
static void key(int code, NSString *letters) {
  for (int n = 0; n < 2; n++)
    [NSApp postEvent:[NSEvent keyEventWithType:n ? NSEventTypeKeyUp : NSEventTypeKeyDown location:NSZeroPoint modifierFlags:0 timestamp:NSProcessInfo.processInfo.systemUptime windowNumber:front().windowNumber context:nil characters:letters charactersIgnoringModifiers:letters isARepeat:NO keyCode:code] atStart:NO];
}
// Once a sheet has closed, AppKit stops passing keys to the window of an app that was never in front. So the app's own watchers hear
// each key first, oldest first, and what they let by goes straight to the window.
static NSMutableArray<NSArray *> *watchers;
static void hand(NSEvent *e) {
  if (e.type != NSEventTypeKeyDown && e.type != NSEventTypeKeyUp) return [NSApp sendEvent:e];
  for (NSArray *one in watchers.copy) {
    NSEvent *(^hears)(NSEvent *) = one[2];
    if ([one[1] unsignedLongLongValue] & NSEventMaskFromType(e.type) && !(e = hears(e))) return;
  }
  [front() sendEvent:e];
}
static void overhear(void) {
  watchers = [NSMutableArray new];
  Method add = class_getClassMethod(NSEvent.class, @selector(addLocalMonitorForEventsMatchingMask:handler:)), drop = class_getClassMethod(NSEvent.class, @selector(removeMonitor:));
  id (*adds)(id, SEL, NSEventMask, id) = (void *)method_getImplementation(add);
  void (*drops)(id, SEL, id) = (void *)method_getImplementation(drop);
  method_setImplementation(add, imp_implementationWithBlock(^id(id me, NSEventMask mask, id hears) {
    id one = adds(me, @selector(addLocalMonitorForEventsMatchingMask:handler:), mask, hears);
    if (one) [watchers addObject:@[one, @(mask), [hears copy]]];
    return one;
  }));
  method_setImplementation(drop, imp_implementationWithBlock(^(id me, id one) {
    [watchers filterUsingPredicate:[NSPredicate predicateWithBlock:^BOOL(NSArray *w, id _) { return w[0] != one; }]];
    drops(me, @selector(removeMonitor:), one);
  }));
}
static void escape(void) { key(53, @"\x1b"); }

static void step(void) {
  NSArray<Seen *> *all = [look([NSMutableSet new]) filteredArrayUsingPredicate:[NSPredicate predicateWithFormat:@"reached == YES"]];
  int roll = below(100);
  if (roll < 50 && all.count) {
    // The ways into a comic and back are where it went wrong before, so they come up more.
    NSMutableArray<Seen *> *likely = [NSMutableArray new];
    for (Seen *it in all) for (NSString *s in @[@"series-", @"begin", @"carry", @"work-", @"leave", @"back", @"reader-links", @"options", @"other", @"dress-open"]) if ([it.says hasPrefix:s]) { [likely addObject:it]; break; }
    NSArray<Seen *> *from = likely.count && below(2) ? likely : all;
    Seen *it = from[below((int)from.count)];
    note([@"press " stringByAppendingString:it.says]);
    click(it.at, NO);
  } else if (roll < 57 && all.count) {
    Seen *it = all[below((int)all.count)];
    if (it.types) return;
    note([@"right-click " stringByAppendingString:it.says]);
    click(it.at, YES);
  } else if (roll < 72) { note(@"Esc"); escape(); }
  else if (roll < 86) {
    int n = below(4);
    note(@[@"left", @"right", @"down", @"up"][n]);
    key((int[]){123, 124, 125, 126}[n], [NSString stringWithFormat:@"%C", (unichar[]){NSLeftArrowFunctionKey, NSRightArrowFunctionKey, NSDownArrowFunctionKey, NSUpArrowFunctionKey}[n]]);
  } else if (roll < 93) {
    static const struct { int code; char letter; } letters[] = {{8, 'c'}, {31, 'o'}, {2, 'd'}, {37, 'l'}, {38, 'j'}, {40, 'k'}, {44, '/'}, {36, '\r'}, {49, ' '}, {17, 't'}, {46, 'm'}, {3, 'f'}};
    int n = below(12);
    note([NSString stringWithFormat:@"key %@", letters[n].letter == '\r' ? @"Return" : [NSString stringWithFormat:@"%c", letters[n].letter]]);
    key(letters[n].code, [NSString stringWithFormat:@"%c", letters[n].letter]);
  } else {
    // Never the top edge, where the window's own buttons are.
    NSSize s = front().contentView.bounds.size;
    NSPoint at = NSMakePoint(below((int)s.width), below((int)s.height - 60));
    note([NSString stringWithFormat:@"click at %.0f, %.0f", at.x, s.height - at.y]);
    click(at, NO);
  }
}

// MARK: The walk

static int rounds, went, presses;
static _Atomic double beat;
static double now(void) { return NSProcessInfo.processInfo.systemUptime; }
static void after(double wait, void (^then)(void)) {
  // In every mode, because something in the app may be tracking the pointer.
  NSTimer *t = [NSTimer timerWithTimeInterval:wait repeats:NO block:^(NSTimer *_) { then(); }];
  [NSRunLoop.mainRunLoop addTimer:t forMode:NSRunLoopCommonModes];
}
static void finish(NSString *why) {
  if (why) {
    printf("STUCK after %d: %s\n", presses, why.UTF8String);
    for (NSString *one in [did subarrayWithRange:NSMakeRange(MAX(0, (int)did.count - 20), MIN(20, did.count))]) printf("    %s\n", one.UTF8String);
    if (getenv("WALK_TELLS") && pthread_main_np()) {
      NSMutableSet *names = [NSMutableSet new];
      for (Seen *it in look(names)) printf("  sees %s%s on %s\n", it.reached ? "" : "NOT ", it.says.UTF8String, it.on.UTF8String);
      NSWindow *w = front();
      printf("  names %s\n  keys go to %s\n", [[names.allObjects componentsJoinedByString:@" "] UTF8String], w.firstResponder.description.UTF8String);
      NSBitmapImageRep *as = [w.contentView bitmapImageRepForCachingDisplayInRect:w.contentView.bounds];
      [w.contentView cacheDisplayInRect:w.contentView.bounds toBitmapImageRep:as];
      [[as representationUsingType:NSBitmapImageFileTypePNG properties:@{}] writeToFile:@(getenv("WALK_TELLS")) atomically:YES];
    }
  } else {
    printf("%d presses, home %d times. Seen:", presses, went);
    for (NSString *one in @[@"series", @"reader", @"menu", @"sheet"]) printf(" %s %lu", one.UTF8String, [been countForObject:one]);
    printf("\n");
  }
  fflush(stdout);
  _exit(why ? 3 : 0);
}
/// Waits for the window to come right, because things may be moving. Ten seconds is for a busy machine. What's stuck stays stuck.
static void settle(BOOL home, double since, void (^then)(void)) {
  NSString *why = wrong(home);
  if (!why) return then();
  if (now() - since > 10) return finish(why);
  after(0.1, ^{ settle(home, since, then); });
}
static void round_(void);
static void leave(int left) {
  if (!left) return settle(YES, now(), ^{ went++; round_(); });
  escape();
  after(0.05 + below(4) * 0.1, ^{ leave(left - 1); });
}
static void some(int left) {
  if (!left) return after(0.1, ^{ settle(NO, now(), ^{
    if (rounds % 6) return round_();
    note(@"Esc twelve times");
    leave(12);
  }); });
  presses++;
  step();
  after((double[]){0.01, 0.04, 0.09, 0.15, 0.3, 0.7}[below(6)], ^{ some(left - 1); });
}
static void round_(void) {
  if (rounds-- <= 0) return finish(nil);
  // Most answers come. The ones that don't keep not coming for a few rounds.
  if (rounds % 3 == 0) atomic_store(&way, ((int[]){NOW, NOW, NOW, LATE, WRONG, NEVER}[below(getenv("WALK_NOW") ? 3 : 6)]));
  some(1 + below(4));
}

// MARK: One Esc is enough

/// Asks again until it's so. Ten seconds is for a book that opens slowly on a busy machine.
static void until(NSString *what, double since, BOOL (^so)(void), void (^then)(void)) {
  if (so()) return then();
  if (now() - since > 10) return finish(what);
  after(0.1, ^{ until(what, since, so, then); });
}
static BOOL press(NSArray<NSString *> *names) {
  for (Seen *it in look([NSMutableSet new])) for (NSString *name in names) if (it.reached && [it.says hasPrefix:name]) { note([@"press " stringByAppendingString:it.says]); click(it.at, NO); return YES; }
  return NO;
}
static BOOL reading(void) { NSMutableSet *names = [NSMutableSet new]; look(names); return reads(names); }
/// Turns past the end of a chapter and presses Esc once, while the last turn is still moving. The next chapter must not open in
/// place of the one that's closing. The walk presses Esc so often that it would never notice.
static void sail(void);
/// A view can go away with the keys, as a book does when it closes, and the window is left holding them. The next key has to work.
static void flick(void) {
  note(@"nobody has the keys, and Down");
  [front() makeFirstResponder:nil];
  key(125, [NSString stringWithFormat:@"%C", (unichar)NSDownArrowFunctionKey]);
  until(@"the keys were dead", now(), ^{ return (BOOL)(front().firstResponder != front()); }, ^{ sail(); });
}
static void sail(void) {
  // The series comes late, so "Read" is pressed before there's anything to read. It has to open all the same.
  atomic_store(&way, LATE);
  until(@"no series to open", now(), ^{ return press(@[@"series-"]); }, ^{
    until(@"the book wouldn’t open", now(), ^{ return press(@[@"begin ", @"carry "]); }, ^{
      // Every file it opens waits, and a series takes many. Any longer and Ferry rightly gives up on it.
      after(1.5, ^{ atomic_store(&way, NOW); });
      until(@"the book never came", now(), ^{ return reading(); }, ^{
        after(2.5, ^{
          note(@"right three times, and Esc");
          for (int n = 0; n < 3; n++) key(124, [NSString stringWithFormat:@"%C", (unichar)NSRightArrowFunctionKey]);
          after(0.06, ^{
            escape();
            // Long enough for a chapter that shouldn't have opened to have done so.
            after(2.5, ^{ until(@"one Esc didn’t leave the reader", now(), ^{ return (BOOL)!reading(); }, ^{ leave(12); }); });
          });
        });
      });
    });
  });
}

// MARK: Nothing leaves the window

static void put(Class on, SEL what, id block) { Method m = class_getInstanceMethod(on, what); if (m) class_replaceMethod(on, what, imp_implementationWithBlock(block), method_getTypeEncoding(m)); }
static void putClass(Class on, SEL what, id block) { put(object_getClass(on), what, block); }

static void contain(void) {
  for (Class c in @[NSSavePanel.class, NSOpenPanel.class]) {
    put(c, @selector(runModal), ^NSModalResponse(id _) { return NSModalResponseCancel; });
    put(c, @selector(beginWithCompletionHandler:), ^(id _, void (^done)(NSModalResponse)) { done(NSModalResponseCancel); });
    put(c, @selector(beginSheetModalForWindow:completionHandler:), ^(id _, id w, void (^done)(NSModalResponse)) { done(NSModalResponseCancel); });
  }
  put(NSWorkspace.class, @selector(openURL:), ^BOOL(id _, id url) { return YES; });
  put(NSWorkspace.class, @selector(openURL:configuration:completionHandler:), ^(id _, id url, id how, void (^done)(id, id)) { if (done) done(nil, nil); });
  put(NSWorkspace.class, @selector(activateFileViewerSelectingURLs:), ^(id _, id urls) {});
  put(NSSharingServicePicker.class, @selector(showRelativeToRect:ofView:preferredEdge:), ^(id _, NSRect r, id v, NSRectEdge e) {});
  put(NSMenu.class, @selector(popUpMenuPositioningItem:atLocation:inView:), ^BOOL(id _, id item, NSPoint at, id v) { return NO; });
  putClass(NSMenu.class, @selector(popUpContextMenu:withEvent:forView:), ^(id _, id menu, id event, id v) {});
  put(NSApplication.class, @selector(terminate:), ^(id _, id from) {});
  // As if somebody were using it, which puts the dark behind "Just the page". Not on your own Mac unless you ask, because you'd see it.
  if (getenv("WALK_USED")) {
    put(NSApplication.class, @selector(isActive), ^BOOL(id _) { return YES; });
    // A Mac spends the first click on a window behind the others on bringing it forward, and this one never comes forward.
    put(NSView.class, @selector(acceptsFirstMouse:), ^BOOL(id _, id event) { return YES; });
  }
  put(NSApplication.class, @selector(activateIgnoringOtherApps:), ^(id _, BOOL all) {});
  NSPasteboard *ours = [NSPasteboard pasteboardWithUniqueName];
  putClass(NSPasteboard.class, @selector(generalPasteboard), ^id(id _) { return ours; });
}

static void begin(double until) {
  atomic_store(&beat, now());
  NSWindow *w = nil;
  for (NSWindow *one in NSApp.windows) if ((one.styleMask & NSWindowStyleMaskTitled) && one.frame.size.height > 300) w = one;
  // A real window, behind everything, so nothing on the screen changes.
  if (w && !w.visible) [w orderBack:nil];
  if (w.visible && !wrong(YES)) {
    printf("window %.0f×%.0f\n", w.frame.size.width, w.frame.size.height);
    if (getenv("WALK_NOW")) return round_();
    // The window has only just come. Nobody is that quick.
    return after(1, ^{ flick(); });
  }
  if (now() > until) return finish([@"it never opened: " stringByAppendingString:w ? wrong(YES) ?: @"" : @"no window"]);
  after(0.3, ^{ begin(until); });
}

__attribute__((constructor)) static void start(void) {
  if (!getenv("WALK_SEED")) return;
  chance = strtoull(getenv("WALK_SEED"), NULL, 10);
  rounds = atoi(getenv("WALK_ROUNDS"));
  did = [NSMutableArray new];
  been = [NSCountedSet new];
  unsetenv("DYLD_INSERT_LIBRARIES");
  overhear();
  after(2, ^{
    contain();
    NSTimer *t = [NSTimer timerWithTimeInterval:0.2 repeats:YES block:^(NSTimer *_) { atomic_store(&beat, now()); }];
    [NSRunLoop.mainRunLoop addTimer:t forMode:NSRunLoopCommonModes];
    // In the background Exact never asks for events, so they're handed on here, the way AppKit does it. The window stays behind
    // everything, and is told it's the one being used. Otherwise nothing that goes away gives the keys back.
    [NSRunLoop.mainRunLoop addTimer:[NSTimer timerWithTimeInterval:0.005 repeats:YES block:^(NSTimer *_) {
      static __weak NSWindow *used;
      NSWindow *w = front();
      if (w.visible && w != used) { [used resignKeyWindow]; used = w; [w becomeKeyWindow]; }
      for (NSEvent *e; (e = [NSApp nextEventMatchingMask:NSEventMaskAny untilDate:nil inMode:NSDefaultRunLoopMode dequeue:YES]);) hand(e);
    }] forMode:NSDefaultRunLoopMode];
    begin(now() + 20);
    [NSThread detachNewThreadWithBlock:^{
      for (;;) {
        usleep(200 * 1000);
        if (now() - atomic_load(&beat) > 5) finish(@"the window stopped answering for five seconds");
      }
    }];
  });
}
