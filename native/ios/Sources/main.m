// iOS entry point. The game is a Rust static library (`jumpman_game`); `main_rs` (exported from
// lib.rs) starts Bevy/winit, and winit then runs UIApplicationMain itself.
#import <UIKit/UIKit.h>
#import <AVFoundation/AVFoundation.h>
#import <objc/runtime.h>

extern void main_rs(void);

// Courier directions use a local system voice. Keep the game's audio session, and
// discard stale directions instead of queuing speech across turns or pauses.
void jm_courier_direction(const char *text, float pitch) {
    NSString *line = text ? [NSString stringWithUTF8String:text] : nil;
    dispatch_async(dispatch_get_main_queue(), ^{
        static AVSpeechSynthesizer *speaker;
        if (!line || UIApplication.sharedApplication.applicationState != UIApplicationStateActive) {
            [speaker stopSpeakingAtBoundary:AVSpeechBoundaryImmediate];
            return;
        }
        if (!speaker) speaker = [AVSpeechSynthesizer new];
        if (speaker.isSpeaking) return;
        AVSpeechUtterance *cue = [AVSpeechUtterance speechUtteranceWithString:line];
        cue.voice = [AVSpeechSynthesisVoice voiceWithLanguage:@"en-US"];
        cue.pitchMultiplier = pitch;
        cue.rate = 0.54;
        cue.volume = 0.68;
        [speaker speakUtterance:cue];
    });
}

// winit owns the single game window. Keep a weak reference even when it was created with a
// scene: UIKit can disconnect the scene while the process is still alive.
static NSHashTable<UIWindow *> *gameWindows;

static UIWindowScene *JMGameScene(void) {
    UIWindowScene *inactive = nil;
    for (UIScene *scene in UIApplication.sharedApplication.connectedScenes) {
        if (![scene isKindOfClass:UIWindowScene.class] ||
            ![scene.session.role isEqualToString:UIWindowSceneSessionRoleApplication]) continue;
        if (scene.activationState == UISceneActivationStateForegroundActive) return (UIWindowScene *)scene;
        if (scene.activationState == UISceneActivationStateForegroundInactive) inactive = (UIWindowScene *)scene;
    }
    return inactive;
}

// Run after UIKit and winit finish their activation callbacks. Either can run first. A non-nil
// windowScene alone doesn't tell us the game is visible, attached to the current scene, or sized
// for its display. winit needs a drawRect: callback to advance Bevy past its first update.
static void JMRefreshGameWindow(void) {
    UIWindow *window = gameWindows.anyObject;
    UIWindowScene *scene = JMGameScene();
    if (!window.rootViewController || !scene) return;

    BOOL moved = window.windowScene != scene;
    if (moved) window.windowScene = scene;
    CGRect bounds = scene.coordinateSpace.bounds;
    if (!CGRectIsEmpty(bounds) && !CGRectEqualToRect(window.frame, bounds)) window.frame = bounds;
    if (moved || window.hidden || !scene.keyWindow) [window makeKeyAndVisible];
    [window setNeedsLayout];
    [window.rootViewController.view setNeedsLayout];
    [window.rootViewController.view setNeedsDisplay];
}

// winit 0.30 creates WinitUIWindow with initWithFrame:, even in a scene-based app. Leave
// UIKit's own windows alone (in particular, never unhide them or make them key).
@implementation UIWindow (JumpmanScene)
- (instancetype)jm_initWithFrame:(CGRect)frame {
    static __thread BOOL inScene = NO;
    if (inScene || object_getClass(self) != NSClassFromString(@"WinitUIWindow")) {
        return [self jm_initWithFrame:frame]; // original implementation after the swap
    }
    UIWindowScene *scene = JMGameScene();
    if (scene) {
        inScene = YES;
        self = [self initWithWindowScene:scene];
        inScene = NO;
    } else {
        self = [self jm_initWithFrame:frame];
    }
    if (self) {
        self.backgroundColor = [UIColor colorNamed:@"LaunchBlue"];
        [gameWindows addObject:self];
        dispatch_async(dispatch_get_main_queue(), ^{ JMRefreshGameWindow(); });
    }
    return self;
}
@end

int main(int argc, char *argv[]) {
    @autoreleasepool {
        gameWindows = [NSHashTable weakObjectsHashTable];
        for (NSString *name in @[UISceneWillConnectNotification, UISceneDidActivateNotification,
                                 UIApplicationDidBecomeActiveNotification]) {
            [NSNotificationCenter.defaultCenter addObserverForName:name object:nil queue:nil usingBlock:^(NSNotification *note) {
                dispatch_async(dispatch_get_main_queue(), ^{ JMRefreshGameWindow(); });
            }];
        }
        method_exchangeImplementations(class_getInstanceMethod(UIWindow.class, @selector(initWithFrame:)),
                                       class_getInstanceMethod(UIWindow.class, @selector(jm_initWithFrame:)));
        main_rs();
    }
    return 0;
}

// Safe-area insets of the game window, in points: left, right, bottom, top. Main thread only.
void jm_safe_insets(float *out) {
    UIWindow *window = gameWindows.anyObject;
    UIEdgeInsets i = window ? window.safeAreaInsets : UIEdgeInsetsZero;
    out[0] = (float)i.left;
    out[1] = (float)i.right;
    out[2] = (float)i.bottom;
    out[3] = (float)i.top;
}
