#import <UIKit/UIKit.h>

// Cutaway has one scene. UIKit connects it during launch, while winit 0.30
// creates the game window on resume. Either may be recreated independently.
@interface CutawaySceneDelegate : UIResponder <UIWindowSceneDelegate>
@property(nonatomic, strong) UIWindow *window;
@end

static __weak UIWindowScene *gameScene;
static __weak UIWindow *gameWindow;

static void attachWindow(void) {
    UIWindowScene *scene = gameScene;
    UIWindow *window = gameWindow;
    if (!scene || !window) return;

    CutawaySceneDelegate *delegate = (CutawaySceneDelegate *)scene.delegate;
    delegate.window = window;
    window.windowScene = scene;
    window.frame = scene.coordinateSpace.bounds;
    [window makeKeyAndVisible];
}

void cutaway_set_game_view(UIView *view) {
    gameWindow = view.window;
    attachWindow();
}

@implementation CutawaySceneDelegate
- (void)scene:(UIScene *)scene willConnectToSession:(UISceneSession *)session
        options:(UISceneConnectionOptions *)options {
    gameScene = (UIWindowScene *)scene;
    attachWindow();
}

- (void)sceneDidDisconnect:(UIScene *)scene {
    if (gameScene == scene) {
        gameScene = nil;
        self.window.windowScene = nil;
        self.window = nil;
    }
}
@end
