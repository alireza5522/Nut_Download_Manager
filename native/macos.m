#import <Cocoa/Cocoa.h>
#import <WebKit/WebKit.h>
#import <Security/Security.h>
#include "desktop.h"

static NSString *str(const char *text) { return [NSString stringWithUTF8String:text]; }
static char *copyString(NSString *text) { return text ? strdup(text.UTF8String) : NULL; }
static NSMutableDictionary<NSNumber *, NSWindow *> *windows;
static NSStatusItem *statusItem;
static BOOL pending;
static WKWebsiteDataStore *websiteData;

@interface NutWindow : NSWindow
@property(strong) NSEvent *dragStart;
@end
@implementation NutWindow
- (BOOL)canBecomeKeyWindow { return YES; }
- (void)sendEvent:(NSEvent *)event {
    if (event.type==NSEventTypeLeftMouseDown) self.dragStart=event;
    if (event.type==NSEventTypeLeftMouseUp) self.dragStart=nil;
    [super sendEvent:event];
}
@end

static void stopLoop(void) {
    [NSApp stop:nil];
    [NSApp postEvent:[NSEvent otherEventWithType:NSEventTypeApplicationDefined location:NSZeroPoint
        modifierFlags:0 timestamp:0 windowNumber:0 context:nil subtype:0 data1:0 data2:0] atStart:YES];
}

static void post(uint32_t ident,const char *json) {
    nut_post(ident,json);
    if (!pending) {
        pending=YES;
        dispatch_async(dispatch_get_main_queue(), ^{
            pending=NO;
            if (!nut_tick()) stopLoop();
        });
    }
}
@interface NutDelegate : NSObject <NSApplicationDelegate,NSWindowDelegate,WKScriptMessageHandler,WKNavigationDelegate>
@property(strong) NSFont *chosenFont;
@end
static NutDelegate *controller;

@implementation NutDelegate
- (void)userContentController:(WKUserContentController *)manager didReceiveScriptMessage:(WKScriptMessage *)message {
    if (message.frameInfo.mainFrame && [message.body isKindOfClass:NSString.class])
        post((uint32_t)message.webView.window.identifier.intValue,[message.body UTF8String]);
}
- (void)webView:(WKWebView *)view decidePolicyForNavigationAction:(WKNavigationAction *)action
       decisionHandler:(void (^)(WKNavigationActionPolicy))handler {
    BOOL allowed=action.targetFrame.mainFrame && [action.request.URL.absoluteString isEqualToString:@"about:blank"];
    handler(allowed ? WKNavigationActionPolicyAllow : WKNavigationActionPolicyCancel);
}
- (void)windowDidDeminiaturize:(NSNotification *)event {
    NSWindow *win=event.object;
    post((uint32_t)win.identifier.intValue,"{\"op\":\"restored\"}");
}
- (BOOL)windowShouldClose:(NSWindow *)sender {
    if (!sender.ignoresMouseEvents)
        post((uint32_t)sender.identifier.intValue,"{\"op\":\"close\",\"cancelled\":true}");
    return NO;
}
- (NSApplicationTerminateReply)applicationShouldTerminate:(NSApplication *)sender {
    post(1,"{\"op\":\"quit\"}");
    return NSTerminateCancel;
}
- (BOOL)applicationShouldHandleReopen:(NSApplication *)sender hasVisibleWindows:(BOOL)visible {
    post(1,"{\"op\":\"tray\"}");
    return YES;
}
- (void)selectCommand:(NSMenuItem *)item { post(1,[item.representedObject UTF8String]); }
- (void)changeFont:(NSFontManager *)sender {
    self.chosenFont=[sender convertFont:self.chosenFont];
    [NSApp stopModal];
}
@end

static void add(NSMenu *menu,NSString *name,NSString *json) {
    NSMenuItem *item=[menu addItemWithTitle:name action:@selector(selectCommand:) keyEquivalent:@""];
    item.representedObject=json;
    item.target=controller;
}
static void configureMenus(NSImage *icon) {
    NSMenu *bar=[NSMenu new];
    NSMenu *appMenu=[NSMenu new];
    [bar addItemWithTitle:@"Nut" action:nil keyEquivalent:@""].submenu=appMenu;
    [appMenu addItemWithTitle:@"Hide Nut" action:@selector(hide:) keyEquivalent:@"h"];
    [appMenu addItemWithTitle:@"Quit Nut" action:@selector(terminate:) keyEquivalent:@"q"];
    NSMenu *edit=[[NSMenu alloc] initWithTitle:@"Edit"];
    [bar addItemWithTitle:@"Edit" action:nil keyEquivalent:@""].submenu=edit;
    [edit addItemWithTitle:@"Undo" action:@selector(undo:) keyEquivalent:@"z"];
    [edit addItemWithTitle:@"Cut" action:@selector(cut:) keyEquivalent:@"x"];
    [edit addItemWithTitle:@"Copy" action:@selector(copy:) keyEquivalent:@"c"];
    [edit addItemWithTitle:@"Paste" action:@selector(paste:) keyEquivalent:@"v"];
    [edit addItemWithTitle:@"Select All" action:@selector(selectAll:) keyEquivalent:@"a"];
    NSApp.mainMenu=bar;
    statusItem=[NSStatusBar.systemStatusBar statusItemWithLength:NSSquareStatusItemLength];
    NSImage *small=[icon copy];
    small.size=NSMakeSize(18,18);
    statusItem.button.image=small;
    statusItem.button.toolTip=@"Nut Download Manager";
    NSMenu *menu=[NSMenu new];
    add(menu,@"Show Nut",@"{\"op\":\"tray\"}");
    add(menu,@"Add URL",@"{\"op\":\"tray\",\"command\":\"add\"}");
    add(menu,@"Speed limiter",@"{\"op\":\"tray\",\"command\":\"speed\"}");
    add(menu,@"Enable speed limit",@"{\"op\":\"tray\",\"command\":\"limit:on\"}");
    add(menu,@"Disable speed limit",@"{\"op\":\"tray\",\"command\":\"limit:off\"}");
    add(menu,@"Drop target",@"{\"op\":\"tray\",\"command\":\"drop\"}");
    add(menu,@"Help",@"{\"op\":\"tray\",\"command\":\"help\"}");
    add(menu,@"About Nut",@"{\"op\":\"tray\",\"command\":\"about\"}");
    add(menu,@"License",@"{\"op\":\"tray\",\"command\":\"license\"}");
    add(menu,@"Exit",@"{\"op\":\"quit\"}");
    statusItem.menu=menu;
}
int nut_init(const unsigned char *icon,size_t length) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyRegular];
        windows=[NSMutableDictionary new];
        websiteData=WKWebsiteDataStore.nonPersistentDataStore;
        controller=[NutDelegate new];
        NSApp.delegate=controller;
        NSImage *image=[[NSImage alloc] initWithData:[NSData dataWithBytes:icon length:length]];
        NSApp.applicationIconImage=image;
        configureMenus(image);
        return 1;
    }
}
void nut_tray(const unsigned char *icon,size_t length) {
    NSImage *image=[[NSImage alloc] initWithData:[NSData dataWithBytes:icon length:length]];
    if (image) {
        image.size=NSMakeSize(18,18);
        statusItem.button.image=image;
    }
}
void nut_loop(void) {
    @autoreleasepool {
        [NSTimer scheduledTimerWithTimeInterval:0.125 repeats:YES block:^(NSTimer *timer) {
            if (!nut_tick()) { [timer invalidate]; stopLoop(); }
        }];
        [NSApp run];
    }
}
void nut_window(uint32_t ident,uint32_t parent,const char *kind,const char *title,int w,int h,const char *html) {
    @autoreleasepool {
        BOOL drop=!strcmp(kind,"drop");
        NSWindowStyleMask style=(drop || !strcmp(kind,"progress")) ? NSWindowStyleMaskBorderless :
            NSWindowStyleMaskTitled|NSWindowStyleMaskClosable|NSWindowStyleMaskMiniaturizable|NSWindowStyleMaskResizable;
        if (!strcmp(kind,"complete")) style &= ~NSWindowStyleMaskResizable;
        NSRect rect=NSMakeRect(0,0,w,h);
        NSWindow *win=[[NutWindow alloc] initWithContentRect:rect styleMask:style backing:NSBackingStoreBuffered defer:NO];
        win.identifier=[@(ident) stringValue];
        win.title=str(title);
        win.releasedWhenClosed=NO;
        win.delegate=controller;
        if (drop) win.level=NSFloatingWindowLevel;
        windows[@(ident)]=win;
        [win center];
        NSWindow *owner=windows[@(parent)];
        if (owner) {
            owner.ignoresMouseEvents=YES;
            [owner addChildWindow:win ordered:NSWindowAbove];
            [win setFrameOrigin:NSMakePoint(NSMidX(owner.frame)-NSWidth(win.frame)/2,
                                            NSMidY(owner.frame)-NSHeight(win.frame)/2)];
        }
        WKWebViewConfiguration *config=[WKWebViewConfiguration new];
        config.websiteDataStore=websiteData;
        [config.userContentController addScriptMessageHandler:controller name:@"nut"];
        WKWebView *view=[[WKWebView alloc] initWithFrame:rect configuration:config];
        view.navigationDelegate=controller;
        view.autoresizingMask=NSViewWidthSizable|NSViewHeightSizable;
        win.contentView=view;
        [view loadHTMLString:str(html) baseURL:nil];
    }
}
void nut_script(uint32_t ident,const char *source) {
    WKWebView *view=(WKWebView *)windows[@(ident)].contentView;
    [view evaluateJavaScript:str(source) completionHandler:nil];
}
int nut_action(uint32_t ident,const char *op,const char *title,int w,int h) {
    NSWindow *win=windows[@(ident)];
    if (!win) return 0;
    if (!strcmp(op,"show")) {
        [NSApp activateIgnoringOtherApps:YES];
        [win deminiaturize:nil];
        [win makeKeyAndOrderFront:nil];
        [win makeFirstResponder:win.contentView];
    } else if (!strcmp(op,"close")) {
        NSWindow *owner=win.parentWindow;
        [owner removeChildWindow:win];
        owner.ignoresMouseEvents=NO;
        WKWebView *view=(WKWebView *)win.contentView;
        [view.configuration.userContentController removeScriptMessageHandlerForName:@"nut"];
        [windows removeObjectForKey:@(ident)];
        [win close];
        [owner makeKeyAndOrderFront:nil];
    } else if (!strcmp(op,"visible")) return win.visible && !win.miniaturized;
    else if (!strcmp(op,"hide")) [win orderOut:nil];
    else if (!strcmp(op,"min") || !strcmp(op,"tray")) {
        if (!win.visible) [win orderFront:nil];
        [win miniaturize:nil];
    }
    else if (!strcmp(op,"max")) [win zoom:nil];
    else if (!strcmp(op,"resize")) {
        win.title=str(title);
        [win setContentSize:NSMakeSize(w,h)];
    } else if (!strcmp(op,"move") && ((NutWindow *)win).dragStart)
        [win performWindowDragWithEvent:((NutWindow *)win).dragStart];
    else if (!strcmp(op,"beep")) NSBeep();
    return 1;
}
char *nut_dialog(uint32_t ident,const char *kind,const char *value) {
    @autoreleasepool {
        NSString *text=str(value);
        if (!strncmp(kind,"icon",4)) {
            CGFloat size=!strcmp(kind,"icon32")?32:16;
            NSImage *photo=[NSWorkspace.sharedWorkspace iconForFileType:text];
            NSImage *small=[[NSImage alloc] initWithSize:NSMakeSize(size,size)];
            [small lockFocus];
            [photo drawInRect:NSMakeRect(0,0,size,size)];
            [small unlockFocus];
            NSBitmapImageRep *rep=[NSBitmapImageRep imageRepWithData:small.TIFFRepresentation];
            NSData *png=[rep representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
            return copyString([png base64EncodedStringWithOptions:0]);
        }
        if (!strcmp(kind,"paste")) return copyString([NSPasteboard.generalPasteboard stringForType:NSPasteboardTypeString]);
        if (!strcmp(kind,"copy")) {
            [NSPasteboard.generalPasteboard clearContents];
            return [NSPasteboard.generalPasteboard setString:text forType:NSPasteboardTypeString]?strdup(""):NULL;
        }
        if (!strcmp(kind,"confirm") || !strcmp(kind,"alert")) {
            NSAlert *alert=[NSAlert new];
            alert.messageText=@"Nut Download Manager";
            alert.informativeText=text;
            if (!strcmp(kind,"confirm")) [alert addButtonWithTitle:@"Cancel"];
            [alert addButtonWithTitle:@"OK"];
            return [alert runModal]==NSAlertSecondButtonReturn?strdup("yes"):NULL;
        }
        if (!strcmp(kind,"openWith")) {
            NSOpenPanel *panel=NSOpenPanel.openPanel;
            panel.title=@"Open With";
            panel.message=text.lastPathComponent;
            panel.directoryURL=[NSURL fileURLWithPath:@"/Applications" isDirectory:YES];
            panel.allowedFileTypes=@[@"app"];
            panel.allowsOtherFileTypes=NO;
            panel.canChooseDirectories=NO;
            panel.treatsFilePackagesAsDirectories=NO;
            panel.allowsMultipleSelection=NO;
            return [panel runModal]==NSModalResponseOK ? copyString(panel.URL.path) : NULL;
        }
        if (!strcmp(kind,"font")) {
            NSFontManager *manager=NSFontManager.sharedFontManager;
            manager.target=controller;
            manager.action=@selector(changeFont:);
            controller.chosenFont=[NSFont systemFontOfSize:13];
            [manager setSelectedFont:controller.chosenFont isMultiple:NO];
            NSFontPanel *panel=[manager fontPanel:YES];
            [NSApp runModalForWindow:panel];
            [panel orderOut:nil];
            return copyString([NSString stringWithFormat:@"%.0f\n%@",controller.chosenFont.pointSize,controller.chosenFont.familyName]);
        }
        BOOL save=!strcmp(kind,"save");
        NSSavePanel *panel;
        if (save) {
            panel=NSSavePanel.savePanel;
            panel.nameFieldStringValue=text.lastPathComponent;
        } else {
            NSOpenPanel *open=NSOpenPanel.openPanel;
            open.canChooseDirectories=!strcmp(kind,"folder");
            open.canChooseFiles=!open.canChooseDirectories;
            open.allowsMultipleSelection=NO;
            panel=open;
        }
        if (text.isAbsolutePath) panel.directoryURL=[NSURL fileURLWithPath:save?text.stringByDeletingLastPathComponent:text];
        return [panel runModal]==NSModalResponseOK?copyString(panel.URL.path):NULL;
    }
}
char *nut_secret(const char *key,const char *value) {
    @autoreleasepool {
        NSMutableDictionary *query=[@{(__bridge id)kSecClass:(__bridge id)kSecClassGenericPassword,
            (__bridge id)kSecAttrService:@"app.nut.download",(__bridge id)kSecAttrAccount:str(key)} mutableCopy];
        if (value) {
            query[(__bridge id)kSecValueData]=[str(value) dataUsingEncoding:NSUTF8StringEncoding];
            return SecItemAdd((__bridge CFDictionaryRef)query,NULL)==errSecSuccess?strdup(""):NULL;
        }
        query[(__bridge id)kSecReturnData]=@YES;
        CFTypeRef result=NULL;
        if (SecItemCopyMatching((__bridge CFDictionaryRef)query,&result)!=errSecSuccess) return NULL;
        NSData *bytes=CFBridgingRelease(result);
        return copyString([[NSString alloc] initWithData:bytes encoding:NSUTF8StringEncoding]);
    }
}
