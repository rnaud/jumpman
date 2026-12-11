// Minimal simulator host for Sources/main.m. Model winit 0.30's initWithFrame: and drawRect:
// without needing a Rust build, imported data or a renderer.
#import <UIKit/UIKit.h>

@interface WinitUIWindow : UIWindow
@end
@implementation WinitUIWindow
@end

static UIWindow *game, *other;
static int draws;

@interface ProbeView : UIView
@end
@implementation ProbeView
- (void)drawRect:(CGRect)rect {
    ++draws;
    [UIColor.blueColor setFill];
    UIRectFill(rect);
}
@end

@interface TestDelegate : UIResponder <UIApplicationDelegate>
@end
@implementation TestDelegate
- (BOOL)application:(UIApplication *)app didFinishLaunchingWithOptions:(NSDictionary *)opts {
    // Both windows predate the scene. The bridge must only attach and show the game.
    other = [[UIWindow alloc] initWithFrame:CGRectMake(0, 0, 128, 128)];
    game = [[WinitUIWindow alloc] initWithFrame:CGRectMake(0, 0, 50, 50)];
    UIViewController *vc = [UIViewController new];
    vc.view = [ProbeView new];
    game.rootViewController = vc;
    [game makeKeyAndVisible];
    return YES;
}
@end

void main_rs(void) {
    __block int activations = 0;
    [NSNotificationCenter.defaultCenter addObserverForName:UIApplicationDidBecomeActiveNotification object:nil queue:nil usingBlock:^(NSNotification *note) {
        int step = ++activations;
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC), dispatch_get_main_queue(), ^{
            BOOL full = game.windowScene && CGRectEqualToRect(game.frame, game.windowScene.coordinateSpace.bounds);
            BOOL ok = full && !game.hidden && game.isKeyWindow && draws && other.hidden;
            NSString *report = [NSString stringWithFormat:@"%@ full=%d visible=%d key=%d draws=%d unrelatedHidden=%d\n",
                                ok ? @"PASS" : @"FAIL", full, !game.hidden, game.isKeyWindow, draws, other.hidden];
            if (step < 3) {
                game.hidden = YES;
                if (step == 2) game.windowScene = nil;
                draws = 0;
            }
            NSString *path = [NSHomeDirectory() stringByAppendingFormat:@"/tmp/step%d", step];
            [report writeToFile:path atomically:YES encoding:NSUTF8StringEncoding error:nil];
        });
    }];
    char *args[] = {"WindowTest", NULL};
    UIApplicationMain(1, args, nil, @"TestDelegate");
}
