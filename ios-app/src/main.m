#import <UIKit/UIKit.h>
#import <signal.h>
#import "AppDelegate.h"

int main(int argc, char * argv[]) {
    signal(SIGPIPE, SIG_IGN);
    @autoreleasepool {
        return UIApplicationMain(argc, argv, nil, NSStringFromClass([AppDelegate class]));
    }
}
