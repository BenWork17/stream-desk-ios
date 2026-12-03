#import "AppDelegate.h"
#import "DirectVideoBridge.h"
#import "UsbBridge.h"
#import <AVFoundation/AVFoundation.h>
#import <CoreMedia/CoreMedia.h>
#import <QuartzCore/QuartzCore.h>
#import <WebKit/WebKit.h>
#include <stdatomic.h>

static const uint32_t kNotReadyFlushThreshold = 3;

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

// Draggable Gear & Smart Auto-Wrapping Popover over Native 60 FPS Hardware Video
@property (nonatomic, strong) UIView *floatingBar;
@property (nonatomic, strong) UIView *floatingHeader;
@property (nonatomic, strong) UIView *floatingDivider;
@property (nonatomic, strong) UILabel *fpsPillLabel;
@property (nonatomic, strong) UIButton *closeBarBtn;
@property (nonatomic, strong) UIButton *deckBtn;
@property (nonatomic, strong) NSMutableArray<UIButton *> *monButtons;
@property (nonatomic, strong) UIButton *rclickBtn;
@property (nonatomic, strong) UIButton *dragBtn;
@property (nonatomic, strong) UIButton *showBarBtn;
@property (nonatomic, assign) BOOL barExpanded;
@property (nonatomic, assign) CGFloat gearRelX;
@property (nonatomic, assign) CGFloat gearRelY;
@property (nonatomic, assign) CGPoint gearDragStartCenter;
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
    NSLock *_decodeLock;
    CMTimebaseRef _controlTimebase;
    id _cachedVideoRenderer;
    BOOL _waitingForIdr;
    uint32_t _consecutiveNotReadyDrops;
    uint16_t _lastConfigWidth;
    uint16_t _lastConfigHeight;
}

- (void)dealloc {
    [[NSNotificationCenter defaultCenter] removeObserver:self];
    [self.fpsTimer invalidate];
    if (_controlTimebase != NULL) {
        CFRelease(_controlTimebase);
        _controlTimebase = NULL;
    }
}

- (BOOL)prefersStatusBarHidden { return YES; }
- (BOOL)prefersHomeIndicatorAutoHidden { return YES; }
- (UIStatusBarStyle)preferredStatusBarStyle { return UIStatusBarStyleLightContent; }

- (void)setupDisplayLayerTimebase {
    CMTimebaseRef tb = NULL;
    OSStatus st;
    if (@available(iOS 15.0, *)) {
        st = CMTimebaseCreateWithSourceClock(kCFAllocatorDefault, CMClockGetHostTimeClock(), &tb);
    } else {
        #pragma clang diagnostic push
        #pragma clang diagnostic ignored "-Wdeprecated-declarations"
        st = CMTimebaseCreateWithMasterClock(kCFAllocatorDefault, CMClockGetHostTimeClock(), &tb);
        #pragma clang diagnostic pop
    }
    if (st == noErr && tb != NULL) {
        CMTimebaseSetTime(tb, CMClockGetTime(CMClockGetHostTimeClock()));
        CMTimebaseSetRate(tb, 1.0);
        #pragma clang diagnostic push
        #pragma clang diagnostic ignored "-Wdeprecated-declarations"
        self.videoView.displayLayer.controlTimebase = tb;
        #pragma clang diagnostic pop
        if (_controlTimebase != NULL) {
            CFRelease(_controlTimebase);
        }
        _controlTimebase = tb;
    }
}

- (void)resyncTimebaseLocked {
    if (_controlTimebase != NULL) {
        CMTimebaseSetTime(_controlTimebase, CMClockGetTime(CMClockGetHostTimeClock()));
        CMTimebaseSetRate(_controlTimebase, 1.0);
    }
}

- (BOOL)isDisplayLayerFailedLocked:(AVSampleBufferDisplayLayer *)layer {
    if (@available(iOS 17.0, *)) {
        AVSampleBufferVideoRenderer *r = (AVSampleBufferVideoRenderer *)_cachedVideoRenderer;
        if (r != nil) {
            return (r.status == AVQueuedSampleBufferRenderingStatusFailed) || r.requiresFlushToResumeDecoding;
        }
    }
    if (@available(iOS 14.0, *)) {
        #pragma clang diagnostic push
        #pragma clang diagnostic ignored "-Wdeprecated-declarations"
        return (layer.status == AVQueuedSampleBufferRenderingStatusFailed) || layer.requiresFlushToResumeDecoding;
        #pragma clang diagnostic pop
    }
    #pragma clang diagnostic push
    #pragma clang diagnostic ignored "-Wdeprecated-declarations"
    return (layer.status == AVQueuedSampleBufferRenderingStatusFailed);
    #pragma clang diagnostic pop
}

- (BOOL)isDisplayLayerReadyLocked:(AVSampleBufferDisplayLayer *)layer {
    if (@available(iOS 17.0, *)) {
        AVSampleBufferVideoRenderer *r = (AVSampleBufferVideoRenderer *)_cachedVideoRenderer;
        if (r != nil) {
            return r.isReadyForMoreMediaData;
        }
    }
    #pragma clang diagnostic push
    #pragma clang diagnostic ignored "-Wdeprecated-declarations"
    return layer.isReadyForMoreMediaData;
    #pragma clang diagnostic pop
}

- (void)flushDisplayLayerLocked:(AVSampleBufferDisplayLayer *)layer {
    if (@available(iOS 17.0, *)) {
        AVSampleBufferVideoRenderer *r = (AVSampleBufferVideoRenderer *)_cachedVideoRenderer;
        if (r != nil) {
            [r flush];
            return;
        }
    }
    #pragma clang diagnostic push
    #pragma clang diagnostic ignored "-Wdeprecated-declarations"
    [layer flush];
    #pragma clang diagnostic pop
}

- (void)enqueueSampleBufferLocked:(CMSampleBufferRef)sb onLayer:(AVSampleBufferDisplayLayer *)layer {
    if (@available(iOS 17.0, *)) {
        AVSampleBufferVideoRenderer *r = (AVSampleBufferVideoRenderer *)_cachedVideoRenderer;
        if (r != nil) {
            [r enqueueSampleBuffer:sb];
            return;
        }
    }
    #pragma clang diagnostic push
    #pragma clang diagnostic ignored "-Wdeprecated-declarations"
    [layer enqueueSampleBuffer:sb];
    #pragma clang diagnostic pop
}

- (void)requestRefresh {
    AVSampleBufferDisplayLayer *layer = self.cachedDisplayLayer;
    [_decodeLock lock];
    _waitingForIdr = YES;
    _consecutiveNotReadyDrops = 0;
    [self resyncTimebaseLocked];
    if (layer != nil) {
        [self flushDisplayLayerLocked:layer];
    }
    [_decodeLock unlock];

    if (self.videoBridge.isConnected && !self.inDeckMode) {
        [self.videoBridge requestIdrFrame];
    }
}

- (void)handleAppDidBecomeActive:(NSNotification *)note {
    (void)note;
    if (self.videoBridge.isConnected && !self.inDeckMode) {
        [self requestRefresh];
    }
}

- (void)handleDisplayLayerFailedToDecode:(NSNotification *)note {
    (void)note;
    [self requestRefresh];
}

- (void)viewDidLoad {
    [super viewDidLoad];
    atomic_init(&_hwFramesThisSecond, 0);
    _decodeLock = [[NSLock alloc] init];
    _controlTimebase = NULL;
    _cachedVideoRenderer = nil;
    _waitingForIdr = YES;
    _consecutiveNotReadyDrops = 0;
    _lastConfigWidth = 0;
    _lastConfigHeight = 0;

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
    if (@available(iOS 17.0, *)) {
        _cachedVideoRenderer = self.videoView.displayLayer.sampleBufferRenderer;
    }
    [self setupDisplayLayerTimebase];
    self.videoView.hidden = YES;
    [self.view addSubview:self.videoView];
    [self setupNativeTouchGestures];

    // Observe app foreground resume and VideoToolbox decode failure notifications for IDR-gated recovery
    [[NSNotificationCenter defaultCenter] addObserver:self
                                             selector:@selector(handleAppDidBecomeActive:)
                                                 name:UIApplicationDidBecomeActiveNotification
                                               object:nil];
    #pragma clang diagnostic push
    #pragma clang diagnostic ignored "-Wdeprecated-declarations"
    [[NSNotificationCenter defaultCenter] addObserver:self
                                             selector:@selector(handleDisplayLayerFailedToDecode:)
                                                 name:AVSampleBufferDisplayLayerFailedToDecodeNotification
                                               object:self.videoView.displayLayer];
    #pragma clang diagnostic pop
    if (@available(iOS 17.0, *)) {
        if (_cachedVideoRenderer != nil) {
            [[NSNotificationCenter defaultCenter] addObserver:self
                                                     selector:@selector(handleDisplayLayerFailedToDecode:)
                                                         name:AVSampleBufferVideoRendererDidFailToDecodeNotification
                                                       object:_cachedVideoRenderer];
        }
    }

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

#pragma mark - Draggable Gear & Smart Auto-Wrapping Popover UI

- (UIEdgeInsets)safeOverlayInsets {
    UIEdgeInsets ins = UIEdgeInsetsZero;
    if (@available(iOS 11.0, *)) {
        ins = self.view.safeAreaInsets;
    }
    return UIEdgeInsetsMake(MAX(ins.top, 10.0), MAX(ins.left, 10.0), MAX(ins.bottom, 10.0), MAX(ins.right, 10.0));
}

- (UIButton *)makePillButton:(NSString *)title bg:(UIColor *)bg fg:(UIColor *)fg action:(SEL)sel {
    UIButton *b = [UIButton buttonWithType:UIButtonTypeSystem];
    [b setTitle:title forState:UIControlStateNormal];
    [b setTitleColor:fg forState:UIControlStateNormal];
    b.titleLabel.font = [UIFont systemFontOfSize:12.5 weight:UIFontWeightSemibold];
    b.titleLabel.lineBreakMode = NSLineBreakByClipping;
    b.backgroundColor = bg;
    b.layer.cornerRadius = 11.0;
    b.layer.borderWidth = 0.8;
    b.layer.borderColor = [UIColor colorWithWhite:1.0 alpha:0.14].CGColor;
    b.contentEdgeInsets = UIEdgeInsetsMake(7, 12, 7, 12);
    [b addTarget:self action:sel forControlEvents:UIControlEventTouchUpInside];
    return b;
}

- (void)buildFloatingBar {
    self.monButtons = [NSMutableArray array];
    NSUserDefaults *ud = [NSUserDefaults standardUserDefaults];
    if ([ud objectForKey:@"gear_rel_x"] != nil && [ud objectForKey:@"gear_rel_y"] != nil) {
        self.gearRelX = (CGFloat)[ud doubleForKey:@"gear_rel_x"];
        self.gearRelY = (CGFloat)[ud doubleForKey:@"gear_rel_y"];
    } else {
        // Default: upper-right with comfortable breathing room
        self.gearRelX = 0.98;
        self.gearRelY = 0.04;
    }

    // 1. Smart Auto-Wrapping Popover Card (Frame-managed so it NEVER clips off any edge!)
    self.floatingBar = [[UIView alloc] initWithFrame:CGRectMake(12, 64, 340, 120)];
    self.floatingBar.backgroundColor = [UIColor colorWithRed:0.08 green:0.09 blue:0.11 alpha:0.94];
    self.floatingBar.layer.cornerRadius = 18.0;
    self.floatingBar.layer.borderWidth = 1.0;
    self.floatingBar.layer.borderColor = [UIColor colorWithWhite:1.0 alpha:0.18].CGColor;
    self.floatingBar.layer.shadowColor = [UIColor blackColor].CGColor;
    self.floatingBar.layer.shadowOpacity = 0.45;
    self.floatingBar.layer.shadowRadius = 14.0;
    self.floatingBar.layer.shadowOffset = CGSizeMake(0, 6);
    self.floatingBar.hidden = YES;

    self.floatingHeader = [[UIView alloc] initWithFrame:CGRectZero];
    self.floatingHeader.backgroundColor = [UIColor clearColor];
    [self.floatingBar addSubview:self.floatingHeader];

    self.fpsPillLabel = [[UILabel alloc] initWithFrame:CGRectZero];
    self.fpsPillLabel.text = @"⚡ 60 FPS · H.264";
    self.fpsPillLabel.font = [UIFont monospacedDigitSystemFontOfSize:11.5 weight:UIFontWeightBold];
    self.fpsPillLabel.textColor = [UIColor colorWithRed:0.20 green:0.83 blue:0.60 alpha:1.0];
    [self.floatingHeader addSubview:self.fpsPillLabel];

    self.closeBarBtn = [UIButton buttonWithType:UIButtonTypeSystem];
    [self.closeBarBtn setTitle:@"✕" forState:UIControlStateNormal];
    [self.closeBarBtn setTitleColor:[UIColor colorWithWhite:0.88 alpha:1.0] forState:UIControlStateNormal];
    self.closeBarBtn.titleLabel.font = [UIFont systemFontOfSize:13.0 weight:UIFontWeightBold];
    self.closeBarBtn.backgroundColor = [UIColor colorWithWhite:1.0 alpha:0.12];
    self.closeBarBtn.layer.cornerRadius = 14.0;
    [self.closeBarBtn addTarget:self action:@selector(hideFloatingBar) forControlEvents:UIControlEventTouchUpInside];
    [self.floatingHeader addSubview:self.closeBarBtn];

    self.floatingDivider = [[UIView alloc] initWithFrame:CGRectZero];
    self.floatingDivider.backgroundColor = [UIColor colorWithWhite:1.0 alpha:0.10];
    [self.floatingBar addSubview:self.floatingDivider];

    self.deckBtn = [self makePillButton:@"Stream Deck"
                                     bg:[UIColor colorWithRed:0.976 green:0.451 blue:0.086 alpha:1.0]
                                     fg:[UIColor whiteColor]
                                 action:@selector(openStreamDeck)];
    self.deckBtn.layer.borderColor = [UIColor clearColor].CGColor;
    [self.floatingBar addSubview:self.deckBtn];

    self.rclickBtn = [self makePillButton:@"Chuột phải"
                                       bg:[UIColor colorWithWhite:1.0 alpha:0.11]
                                       fg:[UIColor whiteColor]
                                   action:@selector(toggleRightClick)];
    [self.floatingBar addSubview:self.rclickBtn];

    self.dragBtn = [self makePillButton:@"Kéo thả"
                                     bg:[UIColor colorWithWhite:1.0 alpha:0.11]
                                     fg:[UIColor whiteColor]
                                 action:@selector(toggleDragMode)];
    [self.floatingBar addSubview:self.dragBtn];

    [self.view addSubview:self.floatingBar];

    // 2. Freely Draggable Floating Gear Button (AssistiveTouch-grade, 44x44pt touch target)
    self.showBarBtn = [UIButton buttonWithType:UIButtonTypeSystem];
    self.showBarBtn.frame = CGRectMake(0, 0, 44.0, 44.0);
    [self.showBarBtn setTitle:@"⚙" forState:UIControlStateNormal];
    [self.showBarBtn setTitleColor:[UIColor whiteColor] forState:UIControlStateNormal];
    self.showBarBtn.titleLabel.font = [UIFont systemFontOfSize:21.0 weight:UIFontWeightBold];
    self.showBarBtn.backgroundColor = [UIColor colorWithRed:0.08 green:0.09 blue:0.11 alpha:0.80];
    self.showBarBtn.layer.cornerRadius = 22.0;
    self.showBarBtn.layer.borderWidth = 1.2;
    self.showBarBtn.layer.borderColor = [UIColor colorWithWhite:1.0 alpha:0.26].CGColor;
    self.showBarBtn.layer.shadowColor = [UIColor blackColor].CGColor;
    self.showBarBtn.layer.shadowOpacity = 0.42;
    self.showBarBtn.layer.shadowRadius = 8.0;
    self.showBarBtn.layer.shadowOffset = CGSizeMake(0, 3);
    self.showBarBtn.hidden = YES;
    [self.showBarBtn addTarget:self action:@selector(toggleFloatingBar) forControlEvents:UIControlEventTouchUpInside];

    UIPanGestureRecognizer *gearPan = [[UIPanGestureRecognizer alloc] initWithTarget:self action:@selector(handleGearPan:)];
    gearPan.maximumNumberOfTouches = 1;
    [self.showBarBtn addGestureRecognizer:gearPan];
    [self.view addSubview:self.showBarBtn];

    self.tapDot = [[UIView alloc] initWithFrame:CGRectMake(0, 0, 26, 26)];
    self.tapDot.layer.cornerRadius = 13.0;
    self.tapDot.layer.borderWidth = 2.0;
    self.tapDot.layer.borderColor = [UIColor colorWithRed:0.976 green:0.451 blue:0.086 alpha:1.0].CGColor;
    self.tapDot.backgroundColor = [UIColor colorWithRed:0.976 green:0.451 blue:0.086 alpha:0.25];
    self.tapDot.userInteractionEnabled = NO;
    self.tapDot.hidden = YES;
    [self.view addSubview:self.tapDot];

    [self rebuildMonitorButtons];
    [self applyGearPositionFromRelative];
    [self layoutFloatingBarAndPosition];
}

- (void)viewDidLayoutSubviews {
    [super viewDidLayoutSubviews];
    if (CGAffineTransformIsIdentity(self.showBarBtn.transform)) {
        [self applyGearPositionFromRelative];
    }
    if (self.barExpanded && !self.floatingBar.hidden) {
        self.floatingBar.transform = CGAffineTransformIdentity;
        [self layoutFloatingBarAndPosition];
    }
}

- (CGPoint)clampedGearCenter:(CGPoint)pt {
    UIEdgeInsets ins = [self safeOverlayInsets];
    CGFloat half = self.showBarBtn.bounds.size.width * 0.5;
    if (half < 16.0) half = 22.0;
    CGFloat minX = ins.left + half;
    CGFloat maxX = MAX(minX, self.view.bounds.size.width - ins.right - half);
    CGFloat minY = ins.top + half;
    CGFloat maxY = MAX(minY, self.view.bounds.size.height - ins.bottom - half);
    CGFloat cx = MAX(minX, MIN(maxX, pt.x));
    CGFloat cy = MAX(minY, MIN(maxY, pt.y));
    return CGPointMake(cx, cy);
}

- (void)applyGearPositionFromRelative {
    UIEdgeInsets ins = [self safeOverlayInsets];
    CGFloat half = 22.0;
    CGFloat minX = ins.left + half;
    CGFloat maxX = MAX(minX, self.view.bounds.size.width - ins.right - half);
    CGFloat minY = ins.top + half;
    CGFloat maxY = MAX(minY, self.view.bounds.size.height - ins.bottom - half);
    CGFloat rx = MAX(0.0, MIN(1.0, self.gearRelX));
    CGFloat ry = MAX(0.0, MIN(1.0, self.gearRelY));
    CGFloat cx = minX + (maxX - minX) * rx;
    CGFloat cy = minY + (maxY - minY) * ry;
    self.showBarBtn.bounds = CGRectMake(0, 0, 44.0, 44.0);
    self.showBarBtn.center = CGPointMake(cx, cy);
}

- (void)saveGearRelativeFromCenter:(CGPoint)center {
    UIEdgeInsets ins = [self safeOverlayInsets];
    CGFloat half = 22.0;
    CGFloat minX = ins.left + half;
    CGFloat maxX = MAX(minX + 1.0, self.view.bounds.size.width - ins.right - half);
    CGFloat minY = ins.top + half;
    CGFloat maxY = MAX(minY + 1.0, self.view.bounds.size.height - ins.bottom - half);
    self.gearRelX = MAX(0.0, MIN(1.0, (center.x - minX) / (maxX - minX)));
    self.gearRelY = MAX(0.0, MIN(1.0, (center.y - minY) / (maxY - minY)));
    NSUserDefaults *ud = [NSUserDefaults standardUserDefaults];
    [ud setDouble:(double)self.gearRelX forKey:@"gear_rel_x"];
    [ud setDouble:(double)self.gearRelY forKey:@"gear_rel_y"];
}

- (void)handleGearPan:(UIPanGestureRecognizer *)gr {
    if (gr.state == UIGestureRecognizerStateBegan) {
        self.gearDragStartCenter = self.showBarBtn.center;
        [UIView animateWithDuration:0.12 animations:^{
            self.showBarBtn.transform = CGAffineTransformMakeScale(1.08, 1.08);
            self.showBarBtn.alpha = 1.0;
        }];
    } else if (gr.state == UIGestureRecognizerStateChanged) {
        CGPoint t = [gr translationInView:self.view];
        CGPoint next = CGPointMake(self.gearDragStartCenter.x + t.x, self.gearDragStartCenter.y + t.y);
        self.showBarBtn.center = [self clampedGearCenter:next];
        if (self.barExpanded && !self.floatingBar.hidden) {
            [self layoutFloatingBarAndPosition];
        }
    } else if (gr.state == UIGestureRecognizerStateEnded || gr.state == UIGestureRecognizerStateCancelled) {
        CGPoint snapped = [self clampedGearCenter:self.showBarBtn.center];
        // Gentle magnetic snap only when dropped very close (< 22pt) to a screen edge
        UIEdgeInsets ins = [self safeOverlayInsets];
        CGFloat half = 22.0;
        CGFloat minX = ins.left + half;
        CGFloat maxX = MAX(minX, self.view.bounds.size.width - ins.right - half);
        CGFloat minY = ins.top + half;
        CGFloat maxY = MAX(minY, self.view.bounds.size.height - ins.bottom - half);
        if (fabs(snapped.x - minX) < 22.0) snapped.x = minX;
        else if (fabs(snapped.x - maxX) < 22.0) snapped.x = maxX;
        if (fabs(snapped.y - minY) < 22.0) snapped.y = minY;
        else if (fabs(snapped.y - maxY) < 22.0) snapped.y = maxY;

        [self saveGearRelativeFromCenter:snapped];
        [UIView animateWithDuration:0.22
                              delay:0
             usingSpringWithDamping:0.82
              initialSpringVelocity:0.4
                            options:UIViewAnimationOptionAllowUserInteraction
                         animations:^{
            self.showBarBtn.transform = CGAffineTransformIdentity;
            self.showBarBtn.center = snapped;
            if (self.barExpanded && !self.floatingBar.hidden) {
                [self layoutFloatingBarAndPosition];
            }
        } completion:nil];
    }
}

- (void)layoutFloatingBarAndPosition {
    UIEdgeInsets ins = [self safeOverlayInsets];
    CGFloat safeW = MAX(220.0, self.view.bounds.size.width - ins.left - ins.right);
    CGFloat safeH = MAX(180.0, self.view.bounds.size.height - ins.top - ins.bottom);

    CGFloat padX = 12.0;
    CGFloat padY = 10.0;
    CGFloat gapX = 7.0;
    CGFloat gapY = 7.0;
    CGFloat btnH = 34.0;
    CGFloat headerH = 28.0;

    // Compact, touch-friendly max panel width that wraps cleanly into neat rows on any orientation
    CGFloat maxPanelW = MIN(420.0, safeW - 8.0);
    CGFloat maxInnerW = MAX(196.0, maxPanelW - padX * 2.0);

    NSMutableArray<UIButton *> *items = [NSMutableArray array];
    if (self.deckBtn) [items addObject:self.deckBtn];
    [items addObjectsFromArray:self.monButtons];
    if (self.rclickBtn) [items addObject:self.rclickBtn];
    if (self.dragBtn) [items addObject:self.dragBtn];

    // Measure natural pill sizes & flow-wrap cleanly so zero buttons ever clip or truncate
    CGFloat curX = 0.0;
    CGFloat curY = 0.0;
    CGFloat maxRowW = 0.0;
    NSMutableArray<NSValue *> *frames = [NSMutableArray arrayWithCapacity:items.count];

    for (UIButton *b in items) {
        CGSize sz = [b sizeThatFits:CGSizeMake(maxInnerW, btnH)];
        CGFloat bw = MAX(66.0, MIN(maxInnerW, ceil(sz.width)));
        if (curX > 0.0 && (curX + bw) > maxInnerW) {
            curX = 0.0;
            curY += btnH + gapY;
        }
        CGRect f = CGRectMake(curX, curY, bw, btnH);
        [frames addObject:[NSValue valueWithCGRect:f]];
        curX += bw;
        if (curX > maxRowW) maxRowW = curX;
        curX += gapX;
    }

    // Header needs at least enough width for FPS label + Close button
    [self.fpsPillLabel sizeToFit];
    CGFloat minHeaderInnerW = ceil(self.fpsPillLabel.bounds.size.width) + 12.0 + 28.0;
    CGFloat innerW = MIN(maxInnerW, MAX(maxRowW, minHeaderInnerW));
    CGFloat panelW = innerW + padX * 2.0;

    CGFloat buttonsStartY = padY + headerH + 8.0 + 1.0 + 9.0;
    CGFloat buttonsTotalH = (items.count > 0) ? (curY + btnH) : 0.0;
    CGFloat panelH = buttonsStartY + buttonsTotalH + padY;

    // Apply internal frames
    self.floatingHeader.frame = CGRectMake(padX, padY, innerW, headerH);
    self.fpsPillLabel.frame = CGRectMake(0, 0, innerW - 34.0, headerH);
    self.closeBarBtn.frame = CGRectMake(innerW - 28.0, 0, 28.0, 28.0);
    self.floatingDivider.frame = CGRectMake(padX, padY + headerH + 8.0, innerW, 1.0);

    for (NSUInteger i = 0; i < items.count; i++) {
        CGRect rf = frames[i].CGRectValue;
        items[i].frame = CGRectMake(padX + rf.origin.x, buttonsStartY + rf.origin.y, rf.size.width, rf.size.height);
    }

    // Smart anchor next to the draggable gear button — auto-flips above/below & clamps inside safe bounds!
    CGPoint gc = self.showBarBtn.center;
    CGRect gearF = CGRectMake(gc.x - 22.0, gc.y - 22.0, 44.0, 44.0);
    CGFloat anchorGap = 10.0;
    CGFloat safeTop = ins.top;
    CGFloat safeBot = self.view.bounds.size.height - ins.bottom;
    CGFloat safeLeft = ins.left;
    CGFloat safeRight = self.view.bounds.size.width - ins.right;

    CGFloat y;
    if ((safeBot - (CGRectGetMaxY(gearF) + anchorGap)) >= panelH) {
        // Enough room below gear
        y = CGRectGetMaxY(gearF) + anchorGap;
    } else if (((CGRectGetMinY(gearF) - anchorGap) - safeTop) >= panelH) {
        // Flip above gear when gear is in lower part of screen
        y = CGRectGetMinY(gearF) - anchorGap - panelH;
    } else {
        // Fallback: clamp vertically inside safe area
        y = MAX(safeTop, MIN(safeBot - panelH, CGRectGetMidY(gearF) - panelH * 0.5));
    }

    // Align horizontally with gear side (left-aligned if gear is on left half, right-aligned on right half)
    CGFloat x;
    if (CGRectGetMidX(gearF) > self.view.bounds.size.width * 0.5) {
        x = CGRectGetMaxX(gearF) - panelW;
    } else {
        x = CGRectGetMinX(gearF);
    }
    x = MAX(safeLeft, MIN(safeRight - panelW, x));

    // Guarantee panel stays inside safe height too
    if (panelH > safeH) {
        y = safeTop;
    }
    self.floatingBar.frame = CGRectMake(round(x), round(y), round(panelW), round(panelH));
}

- (void)rebuildMonitorButtons {
    for (UIButton *v in self.monButtons) {
        [v removeFromSuperview];
    }
    [self.monButtons removeAllObjects];

    NSInteger cnt = MAX(1, MIN(4, self.monitorCount));
    for (NSInteger i = 0; i < cnt; i++) {
        BOOL active = (i == self.activeMonitor);
        UIButton *b = [self makePillButton:[NSString stringWithFormat:@"Màn %ld", (long)(i + 1)]
                                        bg:(active ? [UIColor colorWithRed:0.04 green:0.52 blue:1.0 alpha:1.0] : [UIColor colorWithWhite:1.0 alpha:0.11])
                                        fg:[UIColor whiteColor]
                                    action:@selector(didTapMonitorButton:)];
        if (active) b.layer.borderColor = [UIColor clearColor].CGColor;
        b.tag = i;
        [self.floatingBar addSubview:b];
        [self.monButtons addObject:b];
    }
    [self layoutFloatingBarAndPosition];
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

- (void)refreshGearButtonAppearance {
    if (self.barExpanded) {
        self.showBarBtn.backgroundColor = [UIColor colorWithRed:0.976 green:0.451 blue:0.086 alpha:0.95];
        self.showBarBtn.layer.borderColor = [UIColor colorWithWhite:1.0 alpha:0.45].CGColor;
    } else {
        self.showBarBtn.backgroundColor = [UIColor colorWithRed:0.08 green:0.09 blue:0.11 alpha:0.78];
        self.showBarBtn.layer.borderColor = [UIColor colorWithWhite:1.0 alpha:0.26].CGColor;
    }
}

- (void)toggleRightClick {
    self.rightClickNext = !self.rightClickNext;
    [self refreshToggleButtons];
}

- (void)toggleDragMode {
    self.dragMode = !self.dragMode;
    [self refreshToggleButtons];
}

- (void)toggleFloatingBar {
    if (self.barExpanded) {
        [self hideFloatingBar];
    } else {
        [self showFloatingBar];
    }
}

- (void)hideFloatingBar {
    self.barExpanded = NO;
    [self refreshGearButtonAppearance];
    [UIView animateWithDuration:0.16 animations:^{
        self.floatingBar.alpha = 0.0;
        self.floatingBar.transform = CGAffineTransformMakeScale(0.94, 0.94);
    } completion:^(BOOL finished) {
        if (!self.barExpanded) {
            self.floatingBar.hidden = YES;
            self.floatingBar.transform = CGAffineTransformIdentity;
        }
    }];
}

- (void)showFloatingBar {
    self.barExpanded = YES;
    [self refreshGearButtonAppearance];
    self.floatingBar.transform = CGAffineTransformIdentity;
    [self layoutFloatingBarAndPosition];
    self.floatingBar.alpha = 0.0;
    self.floatingBar.transform = CGAffineTransformMakeScale(0.94, 0.94);
    self.floatingBar.hidden = NO;
    [self.view bringSubviewToFront:self.floatingBar];
    [self.view bringSubviewToFront:self.showBarBtn];
    [UIView animateWithDuration:0.20
                          delay:0
         usingSpringWithDamping:0.84
          initialSpringVelocity:0.4
                        options:UIViewAnimationOptionAllowUserInteraction
                     animations:^{
        self.floatingBar.alpha = 1.0;
        self.floatingBar.transform = CGAffineTransformIdentity;
    } completion:nil];
}

- (void)openStreamDeck {
    self.inDeckMode = YES;
    self.barExpanded = NO;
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
    self.overlayView.hidden = YES;
    self.showBarBtn.hidden = NO;
    [self applyGearPositionFromRelative];
    [self showFloatingBar];

    AVSampleBufferDisplayLayer *layer = self.cachedDisplayLayer;
    [_decodeLock lock];
    _waitingForIdr = YES;
    _consecutiveNotReadyDrops = 0;
    [self resyncTimebaseLocked];
    if (layer != nil) {
        [self flushDisplayLayerLocked:layer];
    }
    [_decodeLock unlock];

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

- (void)directVideoWillStartSession {
    AVSampleBufferDisplayLayer *layer = self.cachedDisplayLayer;
    [_decodeLock lock];
    _waitingForIdr = YES;
    _consecutiveNotReadyDrops = 0;
    _lastConfigWidth = 0;
    _lastConfigHeight = 0;
    [self resyncTimebaseLocked];
    if (layer != nil) {
        [self flushDisplayLayerLocked:layer];
    }
    [_decodeLock unlock];
}

- (void)directVideoDidConnect {
    [self showNativeMonitorView];
}

- (void)directVideoDidDisconnect {
    AVSampleBufferDisplayLayer *layer = self.cachedDisplayLayer;
    [_decodeLock lock];
    _waitingForIdr = YES;
    _consecutiveNotReadyDrops = 0;
    if (layer != nil) {
        [self flushDisplayLayerLocked:layer];
    }
    [_decodeLock unlock];

    if (!self.inDeckMode) {
        self.barExpanded = NO;
        [self refreshGearButtonAppearance];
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
    AVSampleBufferDisplayLayer *layer = self.cachedDisplayLayer;
    [_decodeLock lock];
    _waitingForIdr = YES;
    _consecutiveNotReadyDrops = 0;
    if (_lastConfigWidth != width || _lastConfigHeight != height) {
        _lastConfigWidth = width;
        _lastConfigHeight = height;
        if (layer != nil) {
            [self flushDisplayLayerLocked:layer];
            [self resyncTimebaseLocked];
        }
    }
    [_decodeLock unlock];

    dispatch_async(dispatch_get_main_queue(), ^{
        self.videoWidth = (CGFloat)width;
        self.videoHeight = (CGFloat)height;
    });
}

- (void)directVideoDidReceiveSampleBuffer:(CMSampleBufferRef)sampleBuffer isIdr:(BOOL)isIdr {
    // Moonlight-iOS pattern: enqueue directly on the QOS_CLASS_USER_INTERACTIVE video receive thread!
    // Avoids 60 main-thread context switches/sec on dual-core Apple A7 -> zero UI/touch jitter!
    AVSampleBufferDisplayLayer *layer = self.cachedDisplayLayer;
    if (layer == nil) return;

    BOOL needRequestIdr = NO;
    BOOL enqueued = NO;

    [_decodeLock lock];

    // 1. Recover cleanly from AVQueuedSampleBufferRenderingStatusFailed / background invalidation
    if ([self isDisplayLayerFailedLocked:layer]) {
        [self flushDisplayLayerLocked:layer];
        [self resyncTimebaseLocked];
        _waitingForIdr = YES;
        _consecutiveNotReadyDrops = 0;
        if (!isIdr) {
            [_decodeLock unlock];
            [self.videoBridge requestIdrFrame];
            return;
        }
    }

    // 2. While waiting for an IDR keyframe, drop all non-IDR P-frames to eliminate smearing
    if (_waitingForIdr && !isIdr) {
        if (![self isDisplayLayerReadyLocked:layer]) {
            _consecutiveNotReadyDrops++;
            if (_consecutiveNotReadyDrops >= kNotReadyFlushThreshold) {
                [self flushDisplayLayerLocked:layer];
                [self resyncTimebaseLocked];
                _consecutiveNotReadyDrops = 0;
                needRequestIdr = YES;
            }
        } else {
            _consecutiveNotReadyDrops = 0;
        }
        [_decodeLock unlock];
        if (needRequestIdr) {
            [self.videoBridge requestIdrFrame];
        }
        return;
    }

    // 3. Backpressure guard: prevent saturating VideoToolbox queue on Apple A7
    if (![self isDisplayLayerReadyLocked:layer]) {
        _consecutiveNotReadyDrops++;
        if (isIdr) {
            [self flushDisplayLayerLocked:layer];
            [self resyncTimebaseLocked];
            _consecutiveNotReadyDrops = 0;
            _waitingForIdr = YES;
            if (![self isDisplayLayerReadyLocked:layer]) {
                [_decodeLock unlock];
                [self.videoBridge requestIdrFrame];
                return;
            }
        } else {
            // Dropping a P-frame breaks DPB reference continuity -> gate until fresh IDR arrives
            _waitingForIdr = YES;
            if (_consecutiveNotReadyDrops >= kNotReadyFlushThreshold) {
                [self flushDisplayLayerLocked:layer];
                [self resyncTimebaseLocked];
                _consecutiveNotReadyDrops = 0;
            }
            [_decodeLock unlock];
            [self.videoBridge requestIdrFrame];
            return;
        }
    }

    // 4. Ready to decode: reset hardware decoder atomically when opening gate on an IDR
    _consecutiveNotReadyDrops = 0;
    if (_waitingForIdr && isIdr) {
        CFArrayRef attachments = CMSampleBufferGetSampleAttachmentsArray(sampleBuffer, true);
        if (attachments != NULL && CFArrayGetCount(attachments) > 0) {
            CFMutableDictionaryRef dict = (CFMutableDictionaryRef)CFArrayGetValueAtIndex(attachments, 0);
            CFDictionarySetValue(dict, kCMSampleBufferAttachmentKey_ResetDecoderBeforeDecoding, kCFBooleanTrue);
        }
    }

    [self enqueueSampleBufferLocked:sampleBuffer onLayer:layer];
    enqueued = YES;
    if (_waitingForIdr && isIdr) {
        _waitingForIdr = NO;
    }

    if ([self isDisplayLayerFailedLocked:layer]) {
        [self flushDisplayLayerLocked:layer];
        [self resyncTimebaseLocked];
        _waitingForIdr = YES;
        _consecutiveNotReadyDrops = 0;
        needRequestIdr = YES;
    }

    [_decodeLock unlock];

    if (enqueued) {
        atomic_fetch_add(&self->_hwFramesThisSecond, 1);
    }
    if (needRequestIdr) {
        [self.videoBridge requestIdrFrame];
    }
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
    guideLbl.text = @"1. Cắm cáp Type-C to Lightning từ iPad vào máy tính Windows.\n2. Mở StreamDeskIOS.exe v5.0 trên PC.\n3. Giải mã phần cứng H.264 gốc 2048×1536 • 60 FPS tự chạy ngay!";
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
