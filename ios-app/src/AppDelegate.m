#import "AppDelegate.h"
#import "UsbBridge.h"
#import <WebKit/WebKit.h>

@interface StreamDeskViewController : UIViewController <UsbBridgeDelegate, WKNavigationDelegate>
@property (nonatomic, strong) UsbBridge *bridge;
@property (nonatomic, strong) WKWebView *webView;
@property (nonatomic, strong) UIView *overlayView;
@property (nonatomic, strong) UILabel *statusLabel;
@property (nonatomic, strong) UIView *dotView;
@property (nonatomic, assign) BOOL loadedUsbSession;
@end

@implementation StreamDeskViewController

- (BOOL)prefersStatusBarHidden {
    return YES;
}

- (BOOL)prefersHomeIndicatorAutoHidden {
    return YES;
}

- (UIStatusBarStyle)preferredStatusBarStyle {
    return UIStatusBarStyleLightContent;
}

- (void)viewDidLoad {
    [super viewDidLoad];
    self.view.backgroundColor = [UIColor colorWithRed:0.067 green:0.071 blue:0.078 alpha:1.0];

    // Full-screen WKWebView
    WKWebViewConfiguration *cfg = [[WKWebViewConfiguration alloc] init];
    cfg.allowsInlineMediaPlayback = YES;
    self.webView = [[WKWebView alloc] initWithFrame:self.view.bounds configuration:cfg];
    self.webView.autoresizingMask = UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight;
    self.webView.navigationDelegate = self;
    self.webView.opaque = YES;
    self.webView.backgroundColor = self.view.backgroundColor;
    self.webView.scrollView.backgroundColor = self.view.backgroundColor;
    self.webView.scrollView.bounces = NO;
    self.webView.allowsBackForwardNavigationGestures = NO;
    if (@available(iOS 11.0, *)) {
        self.webView.scrollView.contentInsetAdjustmentBehavior = UIScrollViewContentInsetAdjustmentNever;
    }
    [self.view addSubview:self.webView];

    [self buildWaitingOverlay];

    self.bridge = [[UsbBridge alloc] init];
    self.bridge.delegate = self;
    [self.bridge start];
}

- (void)buildWaitingOverlay {
    self.overlayView = [[UIView alloc] initWithFrame:self.view.bounds];
    self.overlayView.autoresizingMask = UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight;
    self.overlayView.backgroundColor = [UIColor colorWithRed:0.067 green:0.071 blue:0.078 alpha:1.0];

    UIView *card = [[UIView alloc] init];
    card.translatesAutoresizingMaskIntoConstraints = NO;
    card.backgroundColor = [UIColor colorWithRed:0.094 green:0.102 blue:0.118 alpha:1.0];
    card.layer.cornerRadius = 24.0;
    card.layer.borderWidth = 1.0;
    card.layer.borderColor = [UIColor colorWithWhite:1.0 alpha:0.10].CGColor;
    [self.overlayView addSubview:card];

    self.dotView = [[UIView alloc] init];
    self.dotView.translatesAutoresizingMaskIntoConstraints = NO;
    self.dotView.backgroundColor = [UIColor colorWithRed:0.976 green:0.451 blue:0.086 alpha:1.0];
    self.dotView.layer.cornerRadius = 6.0;
    [card addSubview:self.dotView];

    UILabel *titleLbl = [[UILabel alloc] init];
    titleLbl.translatesAutoresizingMaskIntoConstraints = NO;
    titleLbl.text = @"StreamDesk USB";
    titleLbl.font = [UIFont systemFontOfSize:26.0 weight:UIFontWeightBold];
    titleLbl.textColor = [UIColor colorWithWhite:0.96 alpha:1.0];
    [card addSubview:titleLbl];

    self.statusLabel = [[UILabel alloc] init];
    self.statusLabel.translatesAutoresizingMaskIntoConstraints = NO;
    self.statusLabel.text = @"Đang chờ kết nối cáp Type-C to Lightning...";
    self.statusLabel.font = [UIFont systemFontOfSize:15.0 weight:UIFontWeightSemibold];
    self.statusLabel.textColor = [UIColor colorWithRed:0.976 green:0.451 blue:0.086 alpha:1.0];
    self.statusLabel.numberOfLines = 0;
    [card addSubview:self.statusLabel];

    UILabel *guideLbl = [[UILabel alloc] init];
    guideLbl.translatesAutoresizingMaskIntoConstraints = NO;
    guideLbl.text = @"1. Cắm cáp Type-C to Lightning từ iPad vào máy tính Windows.\n2. Mở StreamDeskIOS.exe trên PC (chế độ USB hoặc bất kỳ chế độ nào).\n3. Màn hình 4:4:4 và Stream Deck sẽ tự mở ngay không cần nhập PIN.";
    guideLbl.font = [UIFont systemFontOfSize:14.0 weight:UIFontWeightRegular];
    guideLbl.textColor = [UIColor colorWithRed:0.61 green:0.64 blue:0.69 alpha:1.0];
    guideLbl.numberOfLines = 0;
    [card addSubview:guideLbl];

    UIButton *manualBtn = [UIButton buttonWithType:UIButtonTypeSystem];
    manualBtn.translatesAutoresizingMaskIntoConstraints = NO;
    [manualBtn setTitle:@"Hoặc mở địa chỉ Wi-Fi / LAN thủ công" forState:UIControlStateNormal];
    [manualBtn setTitleColor:[UIColor colorWithWhite:0.92 alpha:1.0] forState:UIControlStateNormal];
    manualBtn.titleLabel.font = [UIFont systemFontOfSize:14.0 weight:UIFontWeightSemibold];
    manualBtn.backgroundColor = [UIColor colorWithRed:0.137 green:0.149 blue:0.173 alpha:1.0];
    manualBtn.layer.cornerRadius = 12.0;
    manualBtn.layer.borderWidth = 1.0;
    manualBtn.layer.borderColor = [UIColor colorWithWhite:1.0 alpha:0.12].CGColor;
    [manualBtn addTarget:self action:@selector(promptManualUrl) forControlEvents:UIControlEventTouchUpInside];
    [card addSubview:manualBtn];

    [NSLayoutConstraint activateConstraints:@[
        [card.centerXAnchor constraintEqualToAnchor:self.overlayView.centerXAnchor],
        [card.centerYAnchor constraintEqualToAnchor:self.overlayView.centerYAnchor],
        [card.widthAnchor constraintLessThanOrEqualToConstant:480.0],
        [card.leadingAnchor constraintGreaterThanOrEqualToAnchor:self.overlayView.leadingAnchor constant:24.0],
        [card.trailingAnchor constraintLessThanOrEqualToAnchor:self.overlayView.trailingAnchor constant:-24.0],

        [self.dotView.leadingAnchor constraintEqualToAnchor:card.leadingAnchor constant:28.0],
        [self.dotView.centerYAnchor constraintEqualToAnchor:titleLbl.centerYAnchor],
        [self.dotView.widthAnchor constraintEqualToConstant:12.0],
        [self.dotView.heightAnchor constraintEqualToConstant:12.0],

        [titleLbl.topAnchor constraintEqualToAnchor:card.topAnchor constant:28.0],
        [titleLbl.leadingAnchor constraintEqualToAnchor:self.dotView.trailingAnchor constant:12.0],
        [titleLbl.trailingAnchor constraintEqualToAnchor:card.trailingAnchor constant:-28.0],

        [self.statusLabel.topAnchor constraintEqualToAnchor:titleLbl.bottomAnchor constant:14.0],
        [self.statusLabel.leadingAnchor constraintEqualToAnchor:card.leadingAnchor constant:28.0],
        [self.statusLabel.trailingAnchor constraintEqualToAnchor:card.trailingAnchor constant:-28.0],

        [guideLbl.topAnchor constraintEqualToAnchor:self.statusLabel.bottomAnchor constant:16.0],
        [guideLbl.leadingAnchor constraintEqualToAnchor:card.leadingAnchor constant:28.0],
        [guideLbl.trailingAnchor constraintEqualToAnchor:card.trailingAnchor constant:-28.0],

        [manualBtn.topAnchor constraintEqualToAnchor:guideLbl.bottomAnchor constant:22.0],
        [manualBtn.leadingAnchor constraintEqualToAnchor:card.leadingAnchor constant:28.0],
        [manualBtn.trailingAnchor constraintEqualToAnchor:card.trailingAnchor constant:-28.0],
        [manualBtn.heightAnchor constraintEqualToConstant:44.0],
        [manualBtn.bottomAnchor constraintEqualToAnchor:card.bottomAnchor constant:-28.0],
    ]];

    [self.view addSubview:self.overlayView];
}

- (void)loadLocalUsbUrl {
    NSURL *url = [NSURL URLWithString:@"http://127.0.0.1:8585/?usb=1"];
    NSMutableURLRequest *req = [NSMutableURLRequest requestWithURL:url
                                                       cachePolicy:NSURLRequestReloadIgnoringLocalCacheData
                                                   timeoutInterval:6.0];
    [self.webView loadRequest:req];
}

- (void)usbBridgeDidConnect {
    self.loadedUsbSession = YES;
    self.dotView.backgroundColor = [UIColor colorWithRed:0.133 green:0.773 blue:0.369 alpha:1.0];
    self.statusLabel.textColor = [UIColor colorWithRed:0.133 green:0.773 blue:0.369 alpha:1.0];
    self.statusLabel.text = @"Đã kết nối USB (< 2 ms)! Đang tải giao diện...";
    [self loadLocalUsbUrl];
}

- (void)usbBridgeDidDisconnect {
    self.loadedUsbSession = NO;
    self.dotView.backgroundColor = [UIColor colorWithRed:0.976 green:0.451 blue:0.086 alpha:1.0];
    self.statusLabel.textColor = [UIColor colorWithRed:0.976 green:0.451 blue:0.086 alpha:1.0];
    self.statusLabel.text = @"Mất kết nối cáp USB — đang chờ cắm lại...";
    self.overlayView.hidden = NO;
    self.overlayView.alpha = 1.0;
}

- (void)webView:(WKWebView *)webView didFinishNavigation:(WKNavigation *)navigation {
    [UIView animateWithDuration:0.22 animations:^{
        self.overlayView.alpha = 0.0;
    } completion:^(BOOL finished) {
        if (self.overlayView.alpha == 0.0) {
            self.overlayView.hidden = YES;
        }
    }];
}

- (void)webView:(WKWebView *)webView didFailProvisionalNavigation:(WKNavigation *)navigation withError:(NSError *)error {
    if (self.bridge.isConnected) {
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(0.6 * NSEC_PER_SEC)), dispatch_get_main_queue(), ^{
            if (self.bridge.isConnected) {
                [self loadLocalUsbUrl];
            }
        });
    }
}

- (void)promptManualUrl {
    UIAlertController *ac = [UIAlertController alertControllerWithTitle:@"Mở địa chỉ StreamDesk"
                                                                message:@"Nhập link LAN hoặc Cloudflare kèm mã PIN:"
                                                         preferredStyle:UIAlertControllerStyleAlert];
    [ac addTextFieldWithConfigurationHandler:^(UITextField *tf) {
        tf.placeholder = @"http://BaoHoanHao.local:8585/?pin=...";
        tf.keyboardType = UIKeyboardTypeURL;
        tf.autocorrectionType = UITextAutocorrectionTypeNo;
        tf.autocapitalizationType = UITextAutocapitalizationTypeNone;
        NSString *saved = [[NSUserDefaults standardUserDefaults] stringForKey:@"manual_url"];
        if (saved.length > 0) tf.text = saved;
    }];
    [ac addAction:[UIAlertAction actionWithTitle:@"Hủy" style:UIAlertActionStyleCancel handler:nil]];
    [ac addAction:[UIAlertAction actionWithTitle:@"Kết nối" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a) {
        NSString *raw = [ac.textFields.firstObject.text stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]];
        if (raw.length == 0) return;
        if (![raw hasPrefix:@"http://"] && ![raw hasPrefix:@"https://"]) {
            raw = [@"http://" stringByAppendingString:raw];
        }
        [[NSUserDefaults standardUserDefaults] setObject:raw forKey:@"manual_url"];
        NSURL *u = [NSURL URLWithString:raw];
        if (u) {
            [self.webView loadRequest:[NSURLRequest requestWithURL:u]];
        }
    }]];
    [self presentViewController:ac animated:YES completion:nil];
}

@end

@implementation AppDelegate

- (BOOL)application:(UIApplication *)application didFinishLaunchingWithOptions:(NSDictionary *)launchOptions {
    application.idleTimerDisabled = YES;
    self.window = [[UIWindow alloc] initWithFrame:[UIScreen mainScreen].bounds];
    self.window.backgroundColor = [UIColor colorWithRed:0.067 green:0.071 blue:0.078 alpha:1.0];
    self.window.rootViewController = [[StreamDeskViewController alloc] init];
    [self.window makeKeyAndVisible];
    return YES;
}

- (void)applicationDidBecomeActive:(UIApplication *)application {
    application.idleTimerDisabled = YES;
}

@end
