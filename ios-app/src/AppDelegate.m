#import "AppDelegate.h"
#import "DirectVideoBridge.h"
#import "UsbBridge.h"
#import <AVFoundation/AVFoundation.h>
#import <QuartzCore/QuartzCore.h>
#import <WebKit/WebKit.h>
#include <stdatomic.h>

@interface NativeVideoHostView : UIView
@property (nonatomic, readonly) AVSampleBufferDisplayLayer *displayLayer;
@end

@implementation NativeVideoHostView
+ (Class)layerClass {
    return [AVSampleBufferDisplayLayer class];
}
- (AVSampleBufferDisplayLayer *)displayLayer {
    return (AVSampleBufferDisplayLayer *)self.layer;
}
@end

@interface StreamDeskViewController : UIViewController <UsbBridgeDelegate, DirectVideoBridgeDelegate, WKNavigationDelegate, WKScriptMessageHandler>
@property (nonatomic, strong) UsbBridge *usbBridge;
@property (nonatomic, strong) DirectVideoBridge *videoBridge;
@property (nonatomic, strong) NativeVideoHostView *videoView;
@property (nonatomic, strong) AVSampleBufferDisplayLayer *cachedDisplayLayer;
@property (nonatomic, strong) WKWebView *webView;
@property (nonatomic, assign) BOOL deckLoaded;
@property (nonatomic, strong) UIView *overlayView;
@property (nonatomic, strong) UILabel *statusLabel;
@property (nonatomic, strong) UIView *dotView;

// Floating Studio Toolbar over Native 60 FPS Hardware Video
@property (nonatomic, strong) UIView *floatingBar;
@property (nonatomic, strong) UILabel *fpsPillLabel;
@property (nonatomic, strong) UIStackView *monStack;
@property (nonatomic, strong) UIButton *rclickBtn;
@property (nonatomic, strong) UIButton *dragBtn;
@property (nonatomic, strong) UIButton *showBarBtn;
@property (nonatomic, strong) UIView *tapDot;

@property (nonatomic, assign) CGFloat videoWidth;
@property (nonatomic, assign) CGFloat videoHeight;
@property (nonatomic, assign) BOOL inDeckMode;
@property (nonatomic, assign) BOOL rightClickNext;
@property (nonatomic, assign) BOOL dragMode;
@property (nonatomic, assign) CGPoint lastPanPoint;
@property (nonatomic, assign) NSInteger monitorCount;
@property (nonatomic, assign) NSInteger activeMonitor;
@property (nonatomic, strong) NSTimer *fpsTimer;
@end

@implementation StreamDeskViewController {
    _Atomic uint32_t _hwFramesThisSecond;
}

- (BOOL)prefersStatusBarHidden { return YES; }
- (BOOL)prefersHomeIndicatorAutoHidden { return YES; }
- (UIStatusBarStyle)preferredStatusBarStyle { return UIStatusBarStyleLightContent; }

- (void)viewDidLoad {
    [super viewDidLoad];
    atomic_init(&_hwFramesThisSecond, 0);
    self.videoWidth = 2048.0;
    self.videoHeight = 1536.0;
    self.monitorCount = 3;
    self.activeMonitor = 2;
    self.view.backgroundColor = [UIColor blackColor];

    // 1. Native Hardware H.264 Video Layer (AVSampleBufferDisplayLayer — 60 FPS on Apple A7!)
    self.videoView = [[NativeVideoHostView alloc] initWithFrame:self.view.bounds];
    self.videoView.autoresizingMask = UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight;
    self.videoView.backgroundColor = [UIColor blackColor];
    self.videoView.displayLayer.videoGravity = AVLayerVideoGravityResizeAspect;
    self.videoView.displayLayer.backgroundColor = [UIColor blackColor].CGColor;
    self.cachedDisplayLayer = self.videoView.displayLayer;
    self.videoView.hidden = YES;
    [self.view addSubview:self.videoView];
    [self setupNativeTouchGestures];

    // 2. WKWebView for 2-page Swipeable Stream Deck & Wi-Fi Fallback
    WKWebViewConfiguration *cfg = [[WKWebViewConfiguration alloc] init];
    cfg.allowsInlineMediaPlayback = YES;
    [cfg.userContentController addScriptMessageHandler:self name:@"streamdesk"];

    self.webView = [[WKWebView alloc] initWithFrame:self.view.bounds configuration:cfg];
    self.webView.autoresizingMask = UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight;
    self.webView.navigationDelegate = self;
    self.webView.opaque = YES;
    self.webView.backgroundColor = [UIColor colorWithRed:0.067 green:0.071 blue:0.078 alpha:1.0];
    self.webView.scrollView.backgroundColor = self.webView.backgroundColor;
    self.webView.scrollView.bounces = NO;
    self.webView.allowsBackForwardNavigationGestures = NO;
    if (@available(iOS 11.0, *)) {
        self.webView.scrollView.contentInsetAdjustmentBehavior = UIScrollViewContentInsetAdjustmentNever;
    }
    [self.view addSubview:self.webView];

    // 3. Floating Studio Bar over Native Video
    [self buildFloatingBar];

    // 4. Waiting Overlay
    [self buildWaitingOverlay];

    // 5. Start BOTH USB Bridges (8586 = HTTP/WS Stream Deck, 8587 = Direct Raw H.264 60FPS Video!)
    self.usbBridge = [[UsbBridge alloc] init];
    self.usbBridge.delegate = self;
    [self.usbBridge start];

    self.videoBridge = [[DirectVideoBridge alloc] init];
    self.videoBridge.delegate = self;
    [self.videoBridge start];

    self.fpsTimer = [NSTimer scheduledTimerWithTimeInterval:1.0
                                                     target:self
                                                   selector:@selector(updateHardwareFpsBadge)
                                                   userInfo:nil
                                                    repeats:YES];
}

- (void)updateHardwareFpsBadge {
    uint32_t fps = atomic_exchange(&_hwFramesThisSecond, 0);
    if (self.videoBridge.isConnected && !self.inDeckMode) {
        self.fpsPillLabel.text = [NSString stringWithFormat:@"⚡ %u FPS · H.264", fps];
    }
}

#pragma mark - Native Touch Mapping onto Aspect-Fitted H.264 Video

- (void)setupNativeTouchGestures {
    UITapGestureRecognizer *dblTap = [[UITapGestureRecognizer alloc] initWithTarget:self action:@selector(handleDoubleTap:)];
    dblTap.numberOfTapsRequired = 2;
    [self.videoView addGestureRecognizer:dblTap];

    UITapGestureRecognizer *singleTap = [[UITapGestureRecognizer alloc] initWithTarget:self action:@selector(handleSingleTap:)];
    singleTap.numberOfTapsRequired = 1;
    [singleTap requireGestureRecognizerToFail:dblTap];
    [self.videoView addGestureRecognizer:singleTap];

    UITapGestureRecognizer *twoFingerTap = [[UITapGestureRecognizer alloc] initWithTarget:self action:@selector(handleTwoFingerTap:)];
    twoFingerTap.numberOfTouchesRequired = 2;
    [self.videoView addGestureRecognizer:twoFingerTap];

    UIPanGestureRecognizer *pan = [[UIPanGestureRecognizer alloc] initWithTarget:self action:@selector(handlePan:)];
    pan.maximumNumberOfTouches = 1;
    [self.videoView addGestureRecognizer:pan];
}

- (CGPoint)normalizedPointFromViewPoint:(CGPoint)pt {
    CGRect bounds = self.videoView.bounds;
    CGFloat vw = bounds.size.width;
    CGFloat vh = bounds.size.height;
    CGFloat aspect = (self.videoHeight > 0) ? (self.videoWidth / self.videoHeight) : (4.0 / 3.0);
    CGRect vrect;
    if (vw / MAX(vh, 1.0) > aspect) {
        CGFloat w = vh * aspect;
        vrect = CGRectMake((vw - w) * 0.5, 0, w, vh);
    } else {
        CGFloat h = vw / aspect;
        vrect = CGRectMake(0, (vh - h) * 0.5, vw, h);
    }
    CGFloat nx = (pt.x - vrect.origin.x) / MAX(vrect.size.width, 1.0);
    CGFloat ny = (pt.y - vrect.origin.y) / MAX(vrect.size.height, 1.0);
    if (nx < 0.0) nx = 0.0;
    if (nx > 1.0) nx = 1.0;
    if (ny < 0.0) ny = 0.0;
    if (ny > 1.0) ny = 1.0;
    return CGPointMake(nx, ny);
}

- (void)flashTapDotAt:(CGPoint)pt {
    self.tapDot.center = pt;
    self.tapDot.hidden = NO;
    self.tapDot.alpha = 1.0;
    [UIView animateWithDuration:0.18 animations:^{
        self.tapDot.alpha = 0.0;
    } completion:^(BOOL finished) {
        self.tapDot.hidden = YES;
    }];
}

- (void)handleSingleTap:(UITapGestureRecognizer *)gr {
    CGPoint pt = [gr locationInView:self.videoView];
    CGPoint n = [self normalizedPointFromViewPoint:pt];
    [self flashTapDotAt:pt];
    NSString *type = self.rightClickNext ? @"rightclick" : @"click";
    if (self.rightClickNext) {
        self.rightClickNext = NO;
        [self refreshToggleButtons];
    }
    [self.videoBridge sendTouchPayload:@{ @"type": type, @"x": @(n.x), @"y": @(n.y) }];
}

- (void)handleDoubleTap:(UITapGestureRecognizer *)gr {
    CGPoint pt = [gr locationInView:self.videoView];
    CGPoint n = [self normalizedPointFromViewPoint:pt];
    [self flashTapDotAt:pt];
    [self.videoBridge sendTouchPayload:@{ @"type": @"dblclick", @"x": @(n.x), @"y": @(n.y) }];
}

- (void)handleTwoFingerTap:(UITapGestureRecognizer *)gr {
    CGPoint pt = [gr locationInView:self.videoView];
    CGPoint n = [self normalizedPointFromViewPoint:pt];
    [self flashTapDotAt:pt];
    [self.videoBridge sendTouchPayload:@{ @"type": @"rightclick", @"x": @(n.x), @"y": @(n.y) }];
}

- (void)handlePan:(UIPanGestureRecognizer *)gr {
    CGPoint pt = [gr locationInView:self.videoView];
    CGPoint n = [self normalizedPointFromViewPoint:pt];
    if (gr.state == UIGestureRecognizerStateBegan) {
        self.lastPanPoint = pt;
        if (self.dragMode) {
            [self.videoBridge sendTouchPayload:@{ @"type": @"mousedown", @"x": @(n.x), @"y": @(n.y) }];
        }
    } else if (gr.state == UIGestureRecognizerStateChanged) {
        if (self.dragMode) {
            [self.videoBridge sendTouchPayload:@{ @"type": @"move", @"x": @(n.x), @"y": @(n.y) }];
        } else {
            CGFloat dy = pt.y - self.lastPanPoint.y;
            if (fabs(dy) >= 4.0) {
                self.lastPanPoint = pt;
                [self.videoBridge sendTouchPayload:@{ @"type": @"scroll", @"x": @(n.x), @"y": @(n.y), @"delta": @((NSInteger)(dy * 5.0)) }];
            }
        }
    } else if (gr.state == UIGestureRecognizerStateEnded || gr.state == UIGestureRecognizerStateCancelled) {
        if (self.dragMode) {
            [self.videoBridge sendTouchPayload:@{ @"type": @"mouseup", @"x": @(n.x), @"y": @(n.y) }];
        }
    }
}

#pragma mark - Floating Studio Bar UI

- (UIButton *)makePillButton:(NSString *)title bg:(UIColor *)bg fg:(UIColor *)fg action:(SEL)sel {
    UIButton *b = [UIButton buttonWithType:UIButtonTypeSystem];
    [b setTitle:title forState:UIControlStateNormal];
    [b setTitleColor:fg forState:UIControlStateNormal];
    b.titleLabel.font = [UIFont systemFontOfSize:12.0 weight:UIFontWeightSemibold];
    b.backgroundColor = bg;
    b.layer.cornerRadius = 10.0;
    b.contentEdgeInsets = UIEdgeInsetsMake(6, 11, 6, 11);
    [b addTarget:self action:sel forControlEvents:UIControlEventTouchUpInside];
    return b;
}

- (void)buildFloatingBar {
    self.floatingBar = [[UIView alloc] init];
    self.floatingBar.translatesAutoresizingMaskIntoConstraints = NO;
    self.floatingBar.backgroundColor = [UIColor colorWithRed:0.08 green:0.09 blue:0.11 alpha:0.90];
    self.floatingBar.layer.cornerRadius = 17.0;
    self.floatingBar.layer.borderWidth = 1.0;
    self.floatingBar.layer.borderColor = [UIColor colorWithWhite:1.0 alpha:0.16].CGColor;
    self.floatingBar.hidden = YES;

    UIStackView *row = [[UIStackView alloc] init];
    row.translatesAutoresizingMaskIntoConstraints = NO;
    row.axis = UILayoutConstraintAxisHorizontal;
    row.alignment = UIStackViewAlignmentCenter;
    row.spacing = 6.0;
    [self.floatingBar addSubview:row];

    self.fpsPillLabel = [[UILabel alloc] init];
    self.fpsPillLabel.text = @"⚡ 60 FPS · H.264";
    self.fpsPillLabel.font = [UIFont monospacedDigitSystemFontOfSize:11.5 weight:UIFontWeightBold];
    self.fpsPillLabel.textColor = [UIColor colorWithRed:0.20 green:0.83 blue:0.60 alpha:1.0];
    [row addArrangedSubview:self.fpsPillLabel];

    UIButton *deckBtn = [self makePillButton:@"Stream Deck"
                                          bg:[UIColor colorWithRed:0.976 green:0.451 blue:0.086 alpha:1.0]
                                          fg:[UIColor whiteColor]
                                      action:@selector(openStreamDeck)];
    [row addArrangedSubview:deckBtn];

    self.monStack = [[UIStackView alloc] init];
    self.monStack.axis = UILayoutConstraintAxisHorizontal;
    self.monStack.spacing = 4.0;
    [row addArrangedSubview:self.monStack];

    self.rclickBtn = [self makePillButton:@"Chuột phải"
                                       bg:[UIColor colorWithWhite:1.0 alpha:0.11]
                                       fg:[UIColor whiteColor]
                                   action:@selector(toggleRightClick)];
    [row addArrangedSubview:self.rclickBtn];

    self.dragBtn = [self makePillButton:@"Kéo thả"
                                     bg:[UIColor colorWithWhite:1.0 alpha:0.11]
                                     fg:[UIColor whiteColor]
                                 action:@selector(toggleDragMode)];
    [row addArrangedSubview:self.dragBtn];

    UIButton *hideBtn = [self makePillButton:@"Ẩn"
                                          bg:[UIColor colorWithWhite:1.0 alpha:0.11]
                                          fg:[UIColor colorWithWhite:0.85 alpha:1.0]
                                      action:@selector(hideFloatingBar)];
    [row addArrangedSubview:hideBtn];

    [self.view addSubview:self.floatingBar];

    self.showBarBtn = [UIButton buttonWithType:UIButtonTypeSystem];
    self.showBarBtn.translatesAutoresizingMaskIntoConstraints = NO;
    [self.showBarBtn setTitle:@"⚙" forState:UIControlStateNormal];
    [self.showBarBtn setTitleColor:[UIColor whiteColor] forState:UIControlStateNormal];
    self.showBarBtn.titleLabel.font = [UIFont systemFontOfSize:18.0 weight:UIFontWeightBold];
    self.showBarBtn.backgroundColor = [UIColor colorWithRed:0.08 green:0.09 blue:0.11 alpha:0.70];
    self.showBarBtn.layer.cornerRadius = 19.0;
    self.showBarBtn.layer.borderWidth = 1.0;
    self.showBarBtn.layer.borderColor = [UIColor colorWithWhite:1.0 alpha:0.20].CGColor;
    self.showBarBtn.hidden = YES;
    [self.showBarBtn addTarget:self action:@selector(showFloatingBar) forControlEvents:UIControlEventTouchUpInside];
    [self.view addSubview:self.showBarBtn];

    self.tapDot = [[UIView alloc] initWithFrame:CGRectMake(0, 0, 26, 26)];
    self.tapDot.layer.cornerRadius = 13.0;
    self.tapDot.layer.borderWidth = 2.0;
    self.tapDot.layer.borderColor = [UIColor colorWithRed:0.976 green:0.451 blue:0.086 alpha:1.0].CGColor;
    self.tapDot.backgroundColor = [UIColor colorWithRed:0.976 green:0.451 blue:0.086 alpha:0.25];
    self.tapDot.userInteractionEnabled = NO;
    self.tapDot.hidden = YES;
    [self.view addSubview:self.tapDot];

    [NSLayoutConstraint activateConstraints:@[
        [self.floatingBar.topAnchor constraintEqualToAnchor:self.view.topAnchor constant:12.0],
        [self.floatingBar.centerXAnchor constraintEqualToAnchor:self.view.centerXAnchor],
        [row.topAnchor constraintEqualToAnchor:self.floatingBar.topAnchor constant:6.0],
        [row.bottomAnchor constraintEqualToAnchor:self.floatingBar.bottomAnchor constant:-6.0],
        [row.leadingAnchor constraintEqualToAnchor:self.floatingBar.leadingAnchor constant:12.0],
        [row.trailingAnchor constraintEqualToAnchor:self.floatingBar.trailingAnchor constant:-10.0],

        [self.showBarBtn.topAnchor constraintEqualToAnchor:self.view.topAnchor constant:12.0],
        [self.showBarBtn.trailingAnchor constraintEqualToAnchor:self.view.trailingAnchor constant:-12.0],
        [self.showBarBtn.widthAnchor constraintEqualToConstant:38.0],
        [self.showBarBtn.heightAnchor constraintEqualToConstant:38.0],
    ]];

    [self rebuildMonitorButtons];
}

- (void)rebuildMonitorButtons {
    for (UIView *v in self.monStack.arrangedSubviews) {
        [self.monStack removeArrangedSubview:v];
        [v removeFromSuperview];
    }
    NSInteger cnt = MAX(1, MIN(4, self.monitorCount));
    for (NSInteger i = 0; i < cnt; i++) {
        BOOL active = (i == self.activeMonitor);
        UIButton *b = [self makePillButton:[NSString stringWithFormat:@"Màn %ld", (long)(i + 1)]
                                        bg:(active ? [UIColor colorWithRed:0.04 green:0.52 blue:1.0 alpha:1.0] : [UIColor colorWithWhite:1.0 alpha:0.11])
                                        fg:[UIColor whiteColor]
                                    action:@selector(didTapMonitorButton:)];
        b.tag = i;
        [self.monStack addArrangedSubview:b];
    }
}

- (void)didTapMonitorButton:(UIButton *)sender {
    self.activeMonitor = sender.tag;
    [self rebuildMonitorButtons];
    [self.videoBridge sendSwitchMonitor:(uint8_t)sender.tag];
}

- (void)refreshToggleButtons {
    self.rclickBtn.backgroundColor = self.rightClickNext
        ? [UIColor colorWithRed:0.96 green:0.62 blue:0.04 alpha:1.0]
        : [UIColor colorWithWhite:1.0 alpha:0.11];
    self.dragBtn.backgroundColor = self.dragMode
        ? [UIColor colorWithRed:0.96 green:0.62 blue:0.04 alpha:1.0]
        : [UIColor colorWithWhite:1.0 alpha:0.11];
}

- (void)toggleRightClick {
    self.rightClickNext = !self.rightClickNext;
    [self refreshToggleButtons];
}

- (void)toggleDragMode {
    self.dragMode = !self.dragMode;
    [self refreshToggleButtons];
}

- (void)hideFloatingBar {
    self.floatingBar.hidden = YES;
    self.showBarBtn.hidden = NO;
}

- (void)showFloatingBar {
    self.floatingBar.hidden = NO;
    self.showBarBtn.hidden = YES;
}

- (void)openStreamDeck {
    self.inDeckMode = YES;
    [self.videoBridge sendPaused:YES];
    self.videoView.hidden = YES;
    self.floatingBar.hidden = YES;
    self.showBarBtn.hidden = YES;
    self.webView.hidden = NO;
    if (!self.deckLoaded) {
        [self loadLocalDeckUrl];
    } else {
        [self.webView evaluateJavaScript:@"if(typeof switchTab==='function'){switchTab('deck');}" completionHandler:nil];
    }
}

- (void)showNativeMonitorView {
    self.inDeckMode = NO;
    self.webView.hidden = YES;
    self.videoView.hidden = NO;
    self.floatingBar.hidden = NO;
    self.showBarBtn.hidden = YES;
    self.overlayView.hidden = YES;
    [self.videoBridge sendPaused:NO];
}

#pragma mark - WKScriptMessageHandler

- (void)userContentController:(WKUserContentController *)userContentController didReceiveScriptMessage:(WKScriptMessage *)message {
    if ([message.body isKindOfClass:[NSDictionary class]]) {
        NSString *act = message.body[@"action"];
        if ([act isEqualToString:@"show_native_video"] && self.videoBridge.isConnected) {
            [self showNativeMonitorView];
        }
    }
}

#pragma mark - DirectVideoBridgeDelegate (Apple A7 Hardware H.264 60 FPS!)

- (void)directVideoDidConnect {
    [self showNativeMonitorView];
}

- (void)directVideoDidDisconnect {
    if (!self.inDeckMode) {
        self.videoView.hidden = YES;
        self.floatingBar.hidden = YES;
        self.showBarBtn.hidden = YES;
        if (!self.usbBridge.isConnected) {
            self.overlayView.hidden = NO;
            self.overlayView.alpha = 1.0;
            self.statusLabel.text = @"Mất kết nối cáp USB — đang chờ cắm lại...";
        } else {
            self.webView.hidden = NO;
        }
    }
}

- (void)directVideoDidReceiveConfigWidth:(uint16_t)width height:(uint16_t)height formatDesc:(CMVideoFormatDescriptionRef)formatDesc {
    (void)formatDesc;
    dispatch_async(dispatch_get_main_queue(), ^{
        if (self.videoWidth != (CGFloat)width || self.videoHeight != (CGFloat)height) {
            self.videoWidth = (CGFloat)width;
            self.videoHeight = (CGFloat)height;
            [self.videoView.displayLayer flush];
        }
    });
}

- (void)directVideoDidReceiveSampleBuffer:(CMSampleBufferRef)sampleBuffer {
    // Moonlight-iOS pattern: enqueue directly on the QOS_CLASS_USER_INTERACTIVE video receive thread!
    // Avoids 60 main-thread context switches/sec on dual-core Apple A7 -> zero UI/touch jitter!
    AVSampleBufferDisplayLayer *layer = self.cachedDisplayLayer;
    if (layer == nil) return;
    if (layer.status == AVQueuedSampleBufferRenderingStatusFailed) {
        [layer flush];
    }
    [layer enqueueSampleBuffer:sampleBuffer];
    atomic_fetch_add(&self->_hwFramesThisSecond, 1);
}

- (void)directVideoDidReceiveMonitorCount:(NSInteger)count activeIndex:(NSInteger)activeIndex {
    self.monitorCount = count;
    self.activeMonitor = activeIndex;
    [self rebuildMonitorButtons];
}

#pragma mark - UsbBridgeDelegate (HTTP/WS Stream Deck on port 8586)

- (void)loadLocalDeckUrl {
    self.deckLoaded = YES;
    NSURL *url = [NSURL URLWithString:@"http://127.0.0.1:8585/?usb=1&native=1"];
    NSMutableURLRequest *req = [NSMutableURLRequest requestWithURL:url
                                                       cachePolicy:NSURLRequestReloadIgnoringLocalCacheData
                                                   timeoutInterval:6.0];
    [self.webView loadRequest:req];
}

- (void)usbBridgeDidConnect {
    self.dotView.backgroundColor = [UIColor colorWithRed:0.133 green:0.773 blue:0.369 alpha:1.0];
    self.statusLabel.textColor = [UIColor colorWithRed:0.133 green:0.773 blue:0.369 alpha:1.0];
    self.statusLabel.text = @"Đã kết nối USB H.264 60 FPS! Đang tải...";
    // Keep WKWebView idle during native H.264 video (saves 100% of Apple A7 CPU/RAM!);
    // auto-load WebView only if native video port 8587 doesn't connect within 1.5s.
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(1.5 * NSEC_PER_SEC)), dispatch_get_main_queue(), ^{
        if (self.usbBridge.isConnected && !self.videoBridge.isConnected && !self.deckLoaded) {
            [self loadLocalDeckUrl];
        }
    });
}

- (void)usbBridgeDidDisconnect {
    self.deckLoaded = NO;
    if (!self.videoBridge.isConnected) {
        self.dotView.backgroundColor = [UIColor colorWithRed:0.976 green:0.451 blue:0.086 alpha:1.0];
        self.statusLabel.textColor = [UIColor colorWithRed:0.976 green:0.451 blue:0.086 alpha:1.0];
        self.statusLabel.text = @"Mất kết nối cáp USB — đang chờ cắm lại...";
        self.overlayView.hidden = NO;
        self.overlayView.alpha = 1.0;
    }
}

- (void)webView:(WKWebView *)webView didFinishNavigation:(WKNavigation *)navigation {
    if (self.inDeckMode) {
        [webView evaluateJavaScript:@"if(typeof switchTab==='function'){switchTab('deck');}" completionHandler:nil];
    }
    if (!self.videoBridge.isConnected || self.inDeckMode) {
        [UIView animateWithDuration:0.20 animations:^{
            self.overlayView.alpha = 0.0;
        } completion:^(BOOL finished) {
            if (self.overlayView.alpha == 0.0) self.overlayView.hidden = YES;
        }];
    }
}

- (void)webView:(WKWebView *)webView didFailProvisionalNavigation:(WKNavigation *)navigation withError:(NSError *)error {
    if (self.usbBridge.isConnected) {
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(0.6 * NSEC_PER_SEC)), dispatch_get_main_queue(), ^{
            if (self.usbBridge.isConnected) [self loadLocalDeckUrl];
        });
    }
}

#pragma mark - Waiting Overlay & Manual Wi-Fi Fallback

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
    titleLbl.text = @"StreamDesk USB Pro";
    titleLbl.font = [UIFont systemFontOfSize:26.0 weight:UIFontWeightBold];
    titleLbl.textColor = [UIColor colorWithWhite:0.96 alpha:1.0];
    [card addSubview:titleLbl];

    self.statusLabel = [[UILabel alloc] init];
    self.statusLabel.translatesAutoresizingMaskIntoConstraints = NO;
    self.statusLabel.text = @"Đang chờ cáp Type-C to Lightning (H.264 60 FPS)...";
    self.statusLabel.font = [UIFont systemFontOfSize:15.0 weight:UIFontWeightSemibold];
    self.statusLabel.textColor = [UIColor colorWithRed:0.976 green:0.451 blue:0.086 alpha:1.0];
    self.statusLabel.numberOfLines = 0;
    [card addSubview:self.statusLabel];

    UILabel *guideLbl = [[UILabel alloc] init];
    guideLbl.translatesAutoresizingMaskIntoConstraints = NO;
    guideLbl.text = @"1. Cắm cáp Type-C to Lightning từ iPad vào máy tính Windows.\n2. Mở StreamDeskIOS.exe v4.0 trên PC.\n3. Giải mã phần cứng H.264 gốc 2048×1536 • 60 FPS tự chạy ngay!";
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
            self.inDeckMode = YES;
            self.videoView.hidden = YES;
            self.webView.hidden = NO;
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
    self.window.backgroundColor = [UIColor blackColor];
    self.window.rootViewController = [[StreamDeskViewController alloc] init];
    [self.window makeKeyAndVisible];
    return YES;
}

- (void)applicationDidBecomeActive:(UIApplication *)application {
    application.idleTimerDisabled = YES;
}

@end
