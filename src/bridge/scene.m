#import <UIKit/UIKit.h>

// Cutaway has one scene. UIKit connects it during launch, while winit 0.30
// creates the game window on resume. Either may be recreated independently.
@interface CutawaySceneDelegate : UIResponder <UIWindowSceneDelegate>
@property(nonatomic, strong) UIWindow *window;
@end

static __weak UIWindowScene *gameScene;
static __weak UIWindow *gameWindow;
static __weak UIView *gameView;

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
    gameView = view;
    gameWindow = view.window;
    attachWindow();
}

void cutaway_safe_area(float *left, float *top, float *right, float *bottom) {
    UIView *view = gameView;
    if (!view) view = gameWindow;
    if (!view) {
        *left = *top = *right = *bottom = 0;
        return;
    }
    UIEdgeInsets insets = view.safeAreaInsets;
    *left = (float)insets.left;
    *top = (float)insets.top;
    *right = (float)insets.right;
    // The guide tracks both hardware and software keyboard transitions and
    // shrinks back to the safe area when the on-screen keyboard goes away.
    CGFloat keyboard = view.keyboardLayoutGuide.layoutFrame.size.height;
    *bottom = (float)MAX(insets.bottom, keyboard);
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
