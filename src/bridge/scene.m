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
    // Launched while the phone is held upright, UIKit keeps the portrait insets
    // for our landscape window until the phone is next turned. Lay them on their side:
    // the cutout may be at either end, and the home indicator needs less room.
    CGSize size = view.bounds.size;
    if (UIDevice.currentDevice.userInterfaceIdiom == UIUserInterfaceIdiomPhone && size.width > size.height
        && insets.top > 0 && insets.left == 0 && insets.right == 0) {
        insets = UIEdgeInsetsMake(0, insets.top, insets.bottom > 0 ? 21 : 0, insets.top);
    }
    *left = (float)insets.left;
    *top = (float)insets.top;
    *right = (float)insets.right;
    *bottom = (float)insets.bottom;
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
