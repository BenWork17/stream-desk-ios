#import "AppDelegate.h"
#import "DirectVideoBridge.h"
#import "UsbBridge.h"
#import <AVFoundation/AVFoundation.h>
#import <CoreMedia/CoreMedia.h>
#import <QuartzCore/QuartzCore.h>
#import <WebKit/WebKit.h>
#include <math.h>
#include <stdatomic.h>

static const uint32_t kNotReadyFlushThreshold = 3;

@interface SDWeakScriptMessageHandler : NSObject <WKScriptMessageHandler>
@property (nonatomic, weak) id<WKScriptMessageHandler> target;
- (instancetype)initWithTarget:(id<WKScriptMessageHandler>)target;
@end

@implementation SDWeakScriptMessageHandler
- (instancetype)initWithTarget:(id<WKScriptMessageHandler>)target {
    self = [super init];
    if (self) {
        _target = target;
    }
    return self;
}
- (void)userContentController:(WKUserContentController *)userContentController
      didReceiveScriptMessage:(WKScriptMessage *)message {
    [self.target userContentController:userContentController didReceiveScriptMessage:message];
}
@end

#pragma mark - NativeVideoHostView (Hardware AVSampleBufferDisplayLayer)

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

#pragma mark - SDTouchOverlayView (Apple Pencil Direct Drag Isolation)

@interface SDTouchOverlayView : UIView
@property (nonatomic, copy) void (^onPencilBegan)(CGPoint pt);
@property (nonatomic, copy) void (^onPencilMoved)(CGPoint pt);
@property (nonatomic, copy) void (^onPencilEnded)(CGPoint pt);
@end

@implementation SDTouchOverlayView {
    BOOL _pencilActive;
}

- (void)touchesBegan:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    for (UITouch *t in touches) {
        if (t.type == UITouchTypePencil) {
            _pencilActive = YES;
            if (self.onPencilBegan) {
                self.onPencilBegan([t locationInView:self]);
            }
            return;
        }
    }
    [super touchesBegan:touches withEvent:event];
}

- (void)touchesMoved:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    if (_pencilActive) {
        for (UITouch *t in touches) {
            if (t.type == UITouchTypePencil) {
                if (self.onPencilMoved) {
                    self.onPencilMoved([t locationInView:self]);
                }
                return;
            }
        }
    }
    [super touchesMoved:touches withEvent:event];
}

- (void)touchesEnded:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    if (_pencilActive) {
        for (UITouch *t in touches) {
            if (t.type == UITouchTypePencil) {
                _pencilActive = NO;
                if (self.onPencilEnded) {
                    self.onPencilEnded([t locationInView:self]);
                }
                return;
            }
        }
    }
    [super touchesEnded:touches withEvent:event];
}

- (void)touchesCancelled:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    if (_pencilActive) {
        for (UITouch *t in touches) {
            if (t.type == UITouchTypePencil) {
                _pencilActive = NO;
                if (self.onPencilEnded) {
                    self.onPencilEnded([t locationInView:self]);
                }
                return;
            }
        }
    }
    [super touchesCancelled:touches withEvent:event];
}
@end

#pragma mark - SDKeyInputTextField (Forward Empty Backspace + Vietnamese IME)

@interface SDKeyInputTextField : UITextField
@property (nonatomic, copy) void (^onEmptyBackspace)(void);
@end

@implementation SDKeyInputTextField
- (void)deleteBackward {
    BOOL wasEmpty = (self.text.length == 0);
    [super deleteBackward];
    if (wasEmpty && self.onEmptyBackspace) {
        self.onEmptyBackspace();
    }
}
@end

#pragma mark - StreamDeskViewController

@interface StreamDeskViewController : UIViewController <
    UsbBridgeDelegate,
    DirectVideoBridgeDelegate,
    WKNavigationDelegate,
    WKScriptMessageHandler,
    UIGestureRecognizerDelegate,
    UITextFieldDelegate
>
@property (nonatomic, strong) UsbBridge *usbBridge;
@property (nonatomic, strong) DirectVideoBridge *videoBridge;
@property (nonatomic, strong) UIView *videoContainer;
@property (nonatomic, strong) NativeVideoHostView *videoView;
@property (nonatomic, strong) SDTouchOverlayView *touchOverlay;
@property (nonatomic, strong) AVSampleBufferDisplayLayer *cachedDisplayLayer;
@property (nonatomic, strong) WKWebView *webView;
@property (nonatomic, assign) BOOL deckLoaded;
@property (nonatomic, strong) UIScrollView *overlayScrollView;
@property (nonatomic, strong) UILabel *statusLabel;
@property (nonatomic, strong) UIView *dotView;

// Draggable Gear & Smart Auto-Wrapping Popover over Native 60/120 FPS Hardware Video
@property (nonatomic, strong) UIView *floatingBar;
@property (nonatomic, strong) UIView *floatingHeader;
@property (nonatomic, strong) UIView *floatingDivider;
@property (nonatomic, strong) UILabel *fpsPillLabel;
@property (nonatomic, strong) UIButton *refreshBarBtn;
@property (nonatomic, strong) UIButton *closeBarBtn;
@property (nonatomic, strong) UIButton *deckBtn;
@property (nonatomic, strong) UIButton *connectBtn;
@property (nonatomic, strong) NSMutableArray<UIButton *> *monButtons;
@property (nonatomic, strong) NSMutableArray<UIButton *> *qualityButtons;
@property (nonatomic, strong) UIButton *rclickBtn;
@property (nonatomic, strong) UIButton *dragBtn;
@property (nonatomic, strong) UIButton *trackpadBtn;
@property (nonatomic, strong) UIButton *fillBtn;
@property (nonatomic, strong) UIButton *safeFitBtn;
@property (nonatomic, strong) UIButton *kbdBtn;
@property (nonatomic, strong) UIButton *showBarBtn;
@property (nonatomic, assign) BOOL barExpanded;
@property (nonatomic, assign) CGFloat gearRelX;
@property (nonatomic, assign) CGFloat gearRelY;
@property (nonatomic, assign) CGPoint gearDragStartCenter;
@property (nonatomic, strong) UIView *tapDot;

// Native Soft-Keyboard Dock (Vietnamese Telex/VNI IME + PC Shortcut Strip)
@property (nonatomic, strong) UIView *kbdBar;
@property (nonatomic, strong) UIScrollView *kbdQuickScroll;
@property (nonatomic, strong) SDKeyInputTextField *kbdField;
@property (nonatomic, strong) UIButton *kbdSendBtn;
@property (nonatomic, strong) UIButton *kbdBkspBtn;
@property (nonatomic, strong) UIButton *kbdCloseBtn;
@property (nonatomic, assign) CGFloat keyboardVisibleHeight;

// Video geometry, Zoom/Pan, Trackpad & Session State
@property (nonatomic, assign) CGFloat videoWidth;
@property (nonatomic, assign) CGFloat videoHeight;
@property (nonatomic, assign) CGRect baseVideoRect;
@property (nonatomic, assign) CGFloat zoomScale;
@property (nonatomic, assign) CGFloat panX;
@property (nonatomic, assign) CGFloat panY;
@property (nonatomic, assign) CGFloat pinchStartScale;
@property (nonatomic, assign) CGPoint lastTwoFingerPoint;
@property (nonatomic, assign) CGFloat cursorNx;
@property (nonatomic, assign) CGFloat cursorNy;
@property (nonatomic, assign) BOOL inDeckMode;
@property (nonatomic, assign) BOOL rightClickNext;
@property (nonatomic, assign) BOOL dragMode;
@property (nonatomic, assign) BOOL trackpadMode;
@property (nonatomic, assign) BOOL fillMode;
@property (nonatomic, assign) BOOL safeAreaFit;
@property (nonatomic, copy) NSString *activeProfile;
@property (nonatomic, copy) NSString *wifiHost;
@property (nonatomic, copy) NSString *manualWebHost;
@property (nonatomic, assign) uint16_t wifiHttpPort;
@property (nonatomic, assign) uint16_t wifiVideoPort;
@property (nonatomic, copy) NSString *wifiPin;
@property (nonatomic, assign) NSInteger lastRttMs;
@property (nonatomic, assign) CGPoint lastPanPoint;
@property (nonatomic, assign) NSInteger monitorCount;
@property (nonatomic, assign) NSInteger activeMonitor;
@property (nonatomic, strong) NSTimer *fpsTimer;

@property (nonatomic, strong) UIPinchGestureRecognizer *pinchGR;
@property (nonatomic, strong) UIPanGestureRecognizer *twoFingerPanGR;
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

- (BOOL)canBecomeFirstResponder { return YES; }
- (BOOL)prefersStatusBarHidden { return YES; }
- (BOOL)prefersHomeIndicatorAutoHidden { return YES; }
- (UIRectEdge)preferredScreenEdgesDeferringSystemGestures { return UIRectEdgeAll; }
- (UIStatusBarStyle)preferredStatusBarStyle { return UIStatusBarStyleLightContent; }

#pragma mark - Hardware DisplayLayer Timebase & iOS 12-18+ Compatibility Helpers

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

#pragma mark - View Lifecycle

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

    NSUserDefaults *ud = [NSUserDefaults standardUserDefaults];
    BOOL isPhone = ([UIDevice currentDevice].userInterfaceIdiom == UIUserInterfaceIdiomPhone);
    self.trackpadMode = ([ud objectForKey:@"trackpad_mode"] != nil) ? [ud boolForKey:@"trackpad_mode"] : isPhone;
    self.fillMode = [ud boolForKey:@"fill_mode"];
    self.safeAreaFit = [ud boolForKey:@"safe_area_fit"];
    NSString *savedProf = [ud stringForKey:@"video_profile"];
    self.activeProfile = (savedProf.length > 0) ? savedProf : @"ultra_60";
    self.wifiHost = [ud stringForKey:@"wifi_host"] ?: @"";
    self.wifiPin = [ud stringForKey:@"wifi_pin"] ?: @"";
    NSInteger savedHttp = [ud integerForKey:@"wifi_http_port"];
    NSInteger savedVid = [ud integerForKey:@"wifi_vid_port"];
    self.wifiHttpPort = (savedHttp > 0 && savedHttp <= 65535) ? (uint16_t)savedHttp : 8585;
    self.wifiVideoPort = (savedVid > 0 && savedVid <= 65535) ? (uint16_t)savedVid : 8587;

    self.videoWidth = 2048.0;
    self.videoHeight = 1536.0;
    self.zoomScale = 1.0;
    self.panX = 0.0;
    self.panY = 0.0;
    self.cursorNx = 0.5;
    self.cursorNy = 0.5;
    self.lastRttMs = -1;
    self.monitorCount = 3;
    self.activeMonitor = 2;
    self.view.backgroundColor = [UIColor blackColor];

    // 1. Native Hardware H.264 Video Container + Layer + Touch/Pencil/Hover Overlay
    self.videoContainer = [[UIView alloc] initWithFrame:self.view.bounds];
    self.videoContainer.backgroundColor = [UIColor blackColor];
    self.videoContainer.clipsToBounds = YES;
    self.videoContainer.hidden = YES;
    [self.view addSubview:self.videoContainer];

    self.videoView = [[NativeVideoHostView alloc] initWithFrame:self.videoContainer.bounds];
    self.videoView.backgroundColor = [UIColor blackColor];
    self.videoView.displayLayer.videoGravity = AVLayerVideoGravityResizeAspect;
    self.videoView.displayLayer.backgroundColor = [UIColor blackColor].CGColor;
    self.videoView.userInteractionEnabled = NO;
    self.cachedDisplayLayer = self.videoView.displayLayer;
    if (@available(iOS 17.0, *)) {
        _cachedVideoRenderer = self.videoView.displayLayer.sampleBufferRenderer;
    }
    [self setupDisplayLayerTimebase];
    [self.videoContainer addSubview:self.videoView];

    self.touchOverlay = [[SDTouchOverlayView alloc] initWithFrame:self.videoContainer.bounds];
    self.touchOverlay.autoresizingMask = UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight;
    self.touchOverlay.backgroundColor = [UIColor clearColor];
    self.touchOverlay.multipleTouchEnabled = YES;
    [self.videoContainer addSubview:self.touchOverlay];
    [self setupNativeTouchAndPencilGestures];

    // Observe app foreground resume, decode errors & soft keyboard frames
    [[NSNotificationCenter defaultCenter] addObserver:self
                                             selector:@selector(handleAppDidBecomeActive:)
                                                 name:UIApplicationDidBecomeActiveNotification
                                               object:nil];
    [[NSNotificationCenter defaultCenter] addObserver:self
                                             selector:@selector(handleKeyboardWillChangeFrame:)
                                                 name:UIKeyboardWillChangeFrameNotification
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

    // 2. WKWebView for 2-page Swipeable Stream Deck & Web Fallback
    WKWebViewConfiguration *cfg = [[WKWebViewConfiguration alloc] init];
    cfg.allowsInlineMediaPlayback = YES;
    SDWeakScriptMessageHandler *weakHandler = [[SDWeakScriptMessageHandler alloc] initWithTarget:self];
    [cfg.userContentController addScriptMessageHandler:weakHandler name:@"streamdesk"];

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
    self.webView.hidden = YES;
    [self.view addSubview:self.webView];

    // 3. Floating Studio Bar & Draggable Gear over Native Video
    [self buildFloatingBar];

    // 4. Native Soft-Keyboard Dock (Vietnamese IME + PC Hotkey Strip)
    [self buildKeyboardBar];

    // 5. Waiting Overlay (Scroll-safe for all iPhone & iPad orientations)
    [self buildWaitingOverlay];

    // 6. Start USB & Dual-Mode Video Bridges (8586 HTTP/WS USB mux, 8587 USB + Wi-Fi H.264)
    self.usbBridge = [[UsbBridge alloc] init];
    self.usbBridge.delegate = self;
    [self.usbBridge start];

    self.videoBridge = [[DirectVideoBridge alloc] init];
    self.videoBridge.delegate = self;
    [self.videoBridge start];

    // Auto-reconnect last Wi-Fi host if user preferred Wi-Fi previously
    if ([ud boolForKey:@"prefer_wifi_mode"] && self.wifiHost.length > 0) {
        self.statusLabel.text = [NSString stringWithFormat:@"Đang kết nối Wi-Fi tới %@:%u (hoặc cắm cáp USB)...", self.wifiHost, self.wifiVideoPort];
        [self.videoBridge connectToWifiHost:self.wifiHost videoPort:self.wifiVideoPort pin:self.wifiPin];
    }

    self.fpsTimer = [NSTimer scheduledTimerWithTimeInterval:1.0
                                                     target:self
                                                   selector:@selector(updateHardwareFpsBadge)
                                                   userInfo:nil
                                                    repeats:YES];
}

- (void)viewDidAppear:(BOOL)animated {
    [super viewDidAppear:animated];
    [self becomeFirstResponder];
}

- (void)updateHardwareFpsBadge {
    uint32_t fps = atomic_exchange(&_hwFramesThisSecond, 0);
    if (self.videoBridge.isConnected && !self.inDeckMode) {
        NSString *transport = self.videoBridge.isUsbSession ? @"USB" : @"Wi-Fi";
        if (self.lastRttMs >= 0) {
            self.fpsPillLabel.text = [NSString stringWithFormat:@"⚡ %u FPS · %@ · %ldms", fps, transport, (long)self.lastRttMs];
        } else {
            self.fpsPillLabel.text = [NSString stringWithFormat:@"⚡ %u FPS · H.264 · %@", fps, transport];
        }
    }
}

#pragma mark - Video Layout, Safe Area Fit / Full Bleed & Zoom/Pan Math

- (void)updateVideoContainerAndLayout {
    CGRect targetFrame = self.view.bounds;
    if (self.safeAreaFit) {
        if (@available(iOS 11.0, *)) {
            UIEdgeInsets ins = self.view.safeAreaInsets;
            targetFrame = UIEdgeInsetsInsetRect(self.view.bounds, ins);
        }
    }
    if (!CGRectEqualToRect(self.videoContainer.frame, targetFrame)) {
        self.videoContainer.frame = targetFrame;
    }

    CGFloat cw = self.videoContainer.bounds.size.width;
    CGFloat ch = self.videoContainer.bounds.size.height;
    if (cw <= 1.0 || ch <= 1.0) return;

    CGFloat aspect = (self.videoHeight > 0.0) ? (self.videoWidth / self.videoHeight) : (4.0 / 3.0);
    CGFloat viewAspect = cw / ch;
    CGFloat drawW, drawH;

    if (self.fillMode) {
        if (viewAspect > aspect) {
            drawW = cw;
            drawH = cw / aspect;
        } else {
            drawH = ch;
            drawW = ch * aspect;
        }
    } else {
        if (viewAspect > aspect) {
            drawH = ch;
            drawW = ch * aspect;
        } else {
            drawW = cw;
            drawH = cw / aspect;
        }
    }

    self.baseVideoRect = CGRectMake((cw - drawW) * 0.5, (ch - drawH) * 0.5, drawW, drawH);
    self.videoView.transform = CGAffineTransformIdentity;
    self.videoView.frame = self.baseVideoRect;
    [self applyZoomAndPanTransforms];
}

- (void)applyZoomAndPanTransforms {
    CGFloat cw = self.videoContainer.bounds.size.width;
    CGFloat ch = self.videoContainer.bounds.size.height;
    CGFloat scaledW = self.baseVideoRect.size.width * self.zoomScale;
    CGFloat scaledH = self.baseVideoRect.size.height * self.zoomScale;
    CGFloat maxPanX = MAX(0.0, (scaledW - cw) * 0.5);
    CGFloat maxPanY = MAX(0.0, (scaledH - ch) * 0.5);
    self.panX = MAX(-maxPanX, MIN(maxPanX, self.panX));
    self.panY = MAX(-maxPanY, MIN(maxPanY, self.panY));

    CGAffineTransform scaleT = CGAffineTransformMakeScale(self.zoomScale, self.zoomScale);
    CGAffineTransform transT = CGAffineTransformMakeTranslation(self.panX, self.panY);
    self.videoView.transform = CGAffineTransformConcat(scaleT, transT);
}

- (CGPoint)normalizedPointFromContainerPoint:(CGPoint)pt {
    CGFloat centerX = CGRectGetMidX(self.baseVideoRect) + self.panX;
    CGFloat centerY = CGRectGetMidY(self.baseVideoRect) + self.panY;
    CGFloat scaledW = MAX(self.baseVideoRect.size.width * self.zoomScale, 1.0);
    CGFloat scaledH = MAX(self.baseVideoRect.size.height * self.zoomScale, 1.0);
    CGFloat left = centerX - scaledW * 0.5;
    CGFloat top = centerY - scaledH * 0.5;
    CGFloat nx = (pt.x - left) / scaledW;
    CGFloat ny = (pt.y - top) / scaledH;
    if (nx < 0.0) nx = 0.0;
    if (nx > 1.0) nx = 1.0;
    if (ny < 0.0) ny = 0.0;
    if (ny > 1.0) ny = 1.0;
    return CGPointMake(nx, ny);
}

#pragma mark - Native Touch, Pinch Zoom, Trackpad, Apple Pencil & Hover

- (void)setupNativeTouchAndPencilGestures {
    __weak typeof(self) weakSelf = self;
    self.touchOverlay.onPencilBegan = ^(CGPoint pt) {
        __strong typeof(weakSelf) s = weakSelf;
        if (!s) return;
        CGPoint n = [s normalizedPointFromContainerPoint:pt];
        s.cursorNx = n.x;
        s.cursorNy = n.y;
        [s flashTapDotAt:pt];
        if (s.rightClickNext) {
            s.rightClickNext = NO;
            [s refreshToggleButtons];
            [s.videoBridge sendTouchPayload:@{ @"type": @"rightclick", @"x": @(n.x), @"y": @(n.y) }];
        } else {
            [s.videoBridge sendTouchPayload:@{ @"type": @"mousedown", @"x": @(n.x), @"y": @(n.y) }];
        }
    };
    self.touchOverlay.onPencilMoved = ^(CGPoint pt) {
        __strong typeof(weakSelf) s = weakSelf;
        if (!s) return;
        CGPoint n = [s normalizedPointFromContainerPoint:pt];
        s.cursorNx = n.x;
        s.cursorNy = n.y;
        [s.videoBridge sendTouchPayload:@{ @"type": @"move", @"x": @(n.x), @"y": @(n.y) }];
    };
    self.touchOverlay.onPencilEnded = ^(CGPoint pt) {
        __strong typeof(weakSelf) s = weakSelf;
        if (!s) return;
        CGPoint n = [s normalizedPointFromContainerPoint:pt];
        s.cursorNx = n.x;
        s.cursorNy = n.y;
        [s.videoBridge sendTouchPayload:@{ @"type": @"mouseup", @"x": @(n.x), @"y": @(n.y) }];
    };

    UITapGestureRecognizer *dblTap = [[UITapGestureRecognizer alloc] initWithTarget:self action:@selector(handleDoubleTap:)];
    dblTap.numberOfTapsRequired = 2;
    dblTap.delegate = self;
    [self.touchOverlay addGestureRecognizer:dblTap];

    UITapGestureRecognizer *singleTap = [[UITapGestureRecognizer alloc] initWithTarget:self action:@selector(handleSingleTap:)];
    singleTap.numberOfTapsRequired = 1;
    singleTap.delegate = self;
    [singleTap requireGestureRecognizerToFail:dblTap];
    [self.touchOverlay addGestureRecognizer:singleTap];

    UITapGestureRecognizer *twoFingerTap = [[UITapGestureRecognizer alloc] initWithTarget:self action:@selector(handleTwoFingerTap:)];
    twoFingerTap.numberOfTouchesRequired = 2;
    twoFingerTap.delegate = self;
    [self.touchOverlay addGestureRecognizer:twoFingerTap];

    UIPanGestureRecognizer *pan = [[UIPanGestureRecognizer alloc] initWithTarget:self action:@selector(handleSinglePan:)];
    pan.minimumNumberOfTouches = 1;
    pan.maximumNumberOfTouches = 1;
    pan.delegate = self;
    [self.touchOverlay addGestureRecognizer:pan];

    self.twoFingerPanGR = [[UIPanGestureRecognizer alloc] initWithTarget:self action:@selector(handleTwoFingerPan:)];
    self.twoFingerPanGR.minimumNumberOfTouches = 2;
    self.twoFingerPanGR.maximumNumberOfTouches = 2;
    self.twoFingerPanGR.delegate = self;
    [self.touchOverlay addGestureRecognizer:self.twoFingerPanGR];

    self.pinchGR = [[UIPinchGestureRecognizer alloc] initWithTarget:self action:@selector(handlePinch:)];
    self.pinchGR.delegate = self;
    [self.touchOverlay addGestureRecognizer:self.pinchGR];

    if (@available(iOS 13.0, *)) {
        UIHoverGestureRecognizer *hover = [[UIHoverGestureRecognizer alloc] initWithTarget:self action:@selector(handleHover:)];
        [self.touchOverlay addGestureRecognizer:hover];
    }
}

- (BOOL)gestureRecognizer:(UIGestureRecognizer *)gestureRecognizer shouldReceiveTouch:(UITouch *)touch {
    // Let Apple Pencil bypass finger gestures and drive direct pencil drag cleanly
    if (touch.type == UITouchTypePencil) {
        return NO;
    }
    return YES;
}

- (BOOL)gestureRecognizer:(UIGestureRecognizer *)gestureRecognizer shouldRecognizeSimultaneouslyWithGestureRecognizer:(UIGestureRecognizer *)otherGestureRecognizer {
    if ((gestureRecognizer == self.pinchGR && otherGestureRecognizer == self.twoFingerPanGR) ||
        (gestureRecognizer == self.twoFingerPanGR && otherGestureRecognizer == self.pinchGR)) {
        return YES;
    }
    return NO;
}

- (void)handleHover:(UIGestureRecognizer *)gr {
    if (gr.state == UIGestureRecognizerStateBegan || gr.state == UIGestureRecognizerStateChanged) {
        CGPoint pt = [gr locationInView:self.touchOverlay];
        CGPoint n = [self normalizedPointFromContainerPoint:pt];
        self.cursorNx = n.x;
        self.cursorNy = n.y;
        [self.videoBridge sendTouchPayload:@{ @"type": @"move", @"x": @(n.x), @"y": @(n.y) }];
    }
}

- (void)flashTapDotAt:(CGPoint)ptInContainer {
    CGPoint ptInRoot = [self.videoContainer convertPoint:ptInContainer toView:self.view];
    self.tapDot.center = ptInRoot;
    self.tapDot.hidden = NO;
    self.tapDot.alpha = 1.0;
    [UIView animateWithDuration:0.18 animations:^{
        self.tapDot.alpha = 0.0;
    } completion:^(BOOL finished) {
        self.tapDot.hidden = YES;
    }];
}

- (void)handleSingleTap:(UITapGestureRecognizer *)gr {
    if (self.barExpanded) {
        [self hideFloatingBar];
        return;
    }
    CGPoint pt = [gr locationInView:self.touchOverlay];
    CGPoint n;
    if (self.trackpadMode) {
        n = CGPointMake(self.cursorNx, self.cursorNy);
    } else {
        n = [self normalizedPointFromContainerPoint:pt];
        self.cursorNx = n.x;
        self.cursorNy = n.y;
    }
    [self flashTapDotAt:pt];
    NSString *type = self.rightClickNext ? @"rightclick" : @"click";
    if (self.rightClickNext) {
        self.rightClickNext = NO;
        [self refreshToggleButtons];
    }
    [self.videoBridge sendTouchPayload:@{ @"type": type, @"x": @(n.x), @"y": @(n.y) }];
}

- (void)handleDoubleTap:(UITapGestureRecognizer *)gr {
    CGPoint pt = [gr locationInView:self.touchOverlay];
    CGPoint n;
    if (self.trackpadMode) {
        n = CGPointMake(self.cursorNx, self.cursorNy);
    } else {
        n = [self normalizedPointFromContainerPoint:pt];
        self.cursorNx = n.x;
        self.cursorNy = n.y;
    }
    [self flashTapDotAt:pt];
    [self.videoBridge sendTouchPayload:@{ @"type": @"dblclick", @"x": @(n.x), @"y": @(n.y) }];
}

- (void)handleTwoFingerTap:(UITapGestureRecognizer *)gr {
    CGPoint pt = [gr locationInView:self.touchOverlay];
    CGPoint n;
    if (self.trackpadMode) {
        n = CGPointMake(self.cursorNx, self.cursorNy);
    } else {
        n = [self normalizedPointFromContainerPoint:pt];
        self.cursorNx = n.x;
        self.cursorNy = n.y;
    }
    [self flashTapDotAt:pt];
    [self.videoBridge sendTouchPayload:@{ @"type": @"rightclick", @"x": @(n.x), @"y": @(n.y) }];
}

- (void)handleSinglePan:(UIPanGestureRecognizer *)gr {
    CGPoint pt = [gr locationInView:self.touchOverlay];
    if (gr.state == UIGestureRecognizerStateBegan) {
        self.lastPanPoint = pt;
        if (self.dragMode) {
            CGPoint n = self.trackpadMode
                ? CGPointMake(self.cursorNx, self.cursorNy)
                : [self normalizedPointFromContainerPoint:pt];
            self.cursorNx = n.x;
            self.cursorNy = n.y;
            [self.videoBridge sendTouchPayload:@{ @"type": @"mousedown", @"x": @(n.x), @"y": @(n.y) }];
        }
    } else if (gr.state == UIGestureRecognizerStateChanged) {
        CGFloat dx = pt.x - self.lastPanPoint.x;
        CGFloat dy = pt.y - self.lastPanPoint.y;
        CGFloat dist = hypot(dx, dy);
        if (self.trackpadMode) {
            if (dist >= 1.5) {
                self.lastPanPoint = pt;
                CGFloat accel = (dist > 14.0) ? 1.85 : 1.30;
                CGFloat vw = MAX(self.baseVideoRect.size.width, 1.0);
                CGFloat vh = MAX(self.baseVideoRect.size.height, 1.0);
                self.cursorNx = MAX(0.0, MIN(1.0, self.cursorNx + (dx * accel) / vw));
                self.cursorNy = MAX(0.0, MIN(1.0, self.cursorNy + (dy * accel) / vh));
                [self.videoBridge sendTouchPayload:@{ @"type": @"move", @"x": @(self.cursorNx), @"y": @(self.cursorNy) }];
            }
        } else if (self.dragMode) {
            CGPoint n = [self normalizedPointFromContainerPoint:pt];
            self.cursorNx = n.x;
            self.cursorNy = n.y;
            [self.videoBridge sendTouchPayload:@{ @"type": @"move", @"x": @(n.x), @"y": @(n.y) }];
        } else {
            CGPoint n = [self normalizedPointFromContainerPoint:pt];
            if (fabs(dy) >= 4.0) {
                self.lastPanPoint = pt;
                [self.videoBridge sendTouchPayload:@{ @"type": @"scroll", @"x": @(n.x), @"y": @(n.y), @"delta": @((NSInteger)(dy * 5.0)) }];
            } else if (fabs(dx) >= 6.0) {
                self.lastPanPoint = pt;
                [self.videoBridge sendTouchPayload:@{ @"type": @"hscroll", @"x": @(n.x), @"y": @(n.y), @"delta": @((NSInteger)(-dx * 4.5)) }];
            }
        }
    } else if (gr.state == UIGestureRecognizerStateEnded || gr.state == UIGestureRecognizerStateCancelled) {
        if (self.dragMode) {
            CGPoint n = self.trackpadMode
                ? CGPointMake(self.cursorNx, self.cursorNy)
                : [self normalizedPointFromContainerPoint:pt];
            [self.videoBridge sendTouchPayload:@{ @"type": @"mouseup", @"x": @(n.x), @"y": @(n.y) }];
        }
    }
}

- (void)handlePinch:(UIPinchGestureRecognizer *)gr {
    if (gr.state == UIGestureRecognizerStateBegan) {
        self.pinchStartScale = self.zoomScale;
    } else if (gr.state == UIGestureRecognizerStateChanged) {
        CGFloat prevScale = self.zoomScale;
        CGFloat nextScale = MAX(1.0, MIN(4.0, self.pinchStartScale * gr.scale));
        if (nextScale <= 1.02) {
            self.zoomScale = 1.0;
            self.panX = 0.0;
            self.panY = 0.0;
        } else {
            self.zoomScale = nextScale;
            if (prevScale > 0.0) {
                CGPoint focus = [gr locationInView:self.touchOverlay];
                CGFloat factor = self.zoomScale / prevScale;
                CGFloat cx = self.videoContainer.bounds.size.width * 0.5;
                CGFloat cy = self.videoContainer.bounds.size.height * 0.5;
                self.panX = (self.panX - (focus.x - cx)) * factor + (focus.x - cx);
                self.panY = (self.panY - (focus.y - cy)) * factor + (focus.y - cy);
            }
        }
        [self applyZoomAndPanTransforms];
    }
}

- (void)handleTwoFingerPan:(UIPanGestureRecognizer *)gr {
    CGPoint pt = [gr locationInView:self.touchOverlay];
    if (gr.state == UIGestureRecognizerStateBegan) {
        self.lastTwoFingerPoint = pt;
    } else if (gr.state == UIGestureRecognizerStateChanged) {
        CGFloat dx = pt.x - self.lastTwoFingerPoint.x;
        CGFloat dy = pt.y - self.lastTwoFingerPoint.y;
        self.lastTwoFingerPoint = pt;
        if (self.zoomScale > 1.02) {
            self.panX += dx;
            self.panY += dy;
            [self applyZoomAndPanTransforms];
        } else if (fabs(dy) >= 4.0) {
            CGPoint n = self.trackpadMode
                ? CGPointMake(self.cursorNx, self.cursorNy)
                : [self normalizedPointFromContainerPoint:pt];
            [self.videoBridge sendTouchPayload:@{ @"type": @"scroll", @"x": @(n.x), @"y": @(n.y), @"delta": @((NSInteger)(dy * 5.0)) }];
        }
    }
}

#pragma mark - Native Soft Keyboard (Vietnamese IME) & iOS 13.4+ Hardware Keyboard

- (void)buildKeyboardBar {
    self.kbdBar = [[UIView alloc] initWithFrame:CGRectZero];
    self.kbdBar.backgroundColor = [UIColor colorWithRed:0.08 green:0.09 blue:0.11 alpha:0.96];
    self.kbdBar.layer.cornerRadius = 16.0;
    self.kbdBar.layer.borderWidth = 1.0;
    self.kbdBar.layer.borderColor = [UIColor colorWithWhite:1.0 alpha:0.20].CGColor;
    self.kbdBar.hidden = YES;

    self.kbdQuickScroll = [[UIScrollView alloc] initWithFrame:CGRectZero];
    self.kbdQuickScroll.showsHorizontalScrollIndicator = NO;
    [self.kbdBar addSubview:self.kbdQuickScroll];

    NSArray<NSArray<NSString *> *> *keys = @[
        @[@"Esc", @"key:esc"],
        @[@"Tab", @"key:tab"],
        @[@"Ctrl+C", @"hotkey:CTRL+C"],
        @[@"Ctrl+V", @"hotkey:CTRL+V"],
        @[@"Ctrl+Z", @"hotkey:CTRL+Z"],
        @[@"Win", @"hotkey:WIN"],
        @[@"Alt+Tab", @"hotkey:ALT+TAB"],
        @[@"←", @"hotkey:LEFT"],
        @[@"↑", @"hotkey:UP"],
        @[@"↓", @"hotkey:DOWN"],
        @[@"→", @"hotkey:RIGHT"],
        @[@"Del", @"hotkey:DEL"],
    ];
    CGFloat qx = 0.0;
    for (NSUInteger i = 0; i < keys.count; i++) {
        UIButton *kb = [self makePillButton:keys[i][0]
                                         bg:[UIColor colorWithWhite:1.0 alpha:0.12]
                                         fg:[UIColor whiteColor]
                                     action:@selector(didTapQuickKey:)];
        kb.tag = (NSInteger)i;
        kb.accessibilityIdentifier = keys[i][1];
        CGSize sz = [kb sizeThatFits:CGSizeMake(140.0, 30.0)];
        CGFloat bw = MAX(42.0, ceil(sz.width));
        kb.frame = CGRectMake(qx, 0.0, bw, 30.0);
        [self.kbdQuickScroll addSubview:kb];
        qx += bw + 6.0;
    }
    self.kbdQuickScroll.contentSize = CGSizeMake(MAX(qx - 6.0, 1.0), 30.0);

    self.kbdField = [[SDKeyInputTextField alloc] initWithFrame:CGRectZero];
    self.kbdField.delegate = self;
    self.kbdField.backgroundColor = [UIColor colorWithRed:0.05 green:0.055 blue:0.067 alpha:1.0];
    self.kbdField.textColor = [UIColor whiteColor];
    self.kbdField.font = [UIFont systemFontOfSize:14.0];
    self.kbdField.layer.cornerRadius = 10.0;
    self.kbdField.layer.borderWidth = 1.0;
    self.kbdField.layer.borderColor = [UIColor colorWithWhite:1.0 alpha:0.16].CGColor;
    self.kbdField.attributedPlaceholder = [[NSAttributedString alloc] initWithString:@"Nhập tiếng Việt hoặc văn bản gửi tới Windows..."
                                                                          attributes:@{ NSForegroundColorAttributeName: [UIColor colorWithWhite:0.55 alpha:1.0] }];
    self.kbdField.leftView = [[UIView alloc] initWithFrame:CGRectMake(0, 0, 10, 36)];
    self.kbdField.leftViewMode = UITextFieldViewModeAlways;
    self.kbdField.returnKeyType = UIReturnKeySend;
    self.kbdField.autocorrectionType = UITextAutocorrectionTypeDefault;
    __weak typeof(self) weakSelf = self;
    self.kbdField.onEmptyBackspace = ^{
        [weakSelf.videoBridge sendTouchPayload:@{ @"type": @"key", @"key": @"backspace" }];
    };
    [self.kbdBar addSubview:self.kbdField];

    self.kbdSendBtn = [self makePillButton:@"Gửi"
                                        bg:[UIColor colorWithRed:0.976 green:0.451 blue:0.086 alpha:1.0]
                                        fg:[UIColor whiteColor]
                                    action:@selector(didTapSendKbdText)];
    [self.kbdBar addSubview:self.kbdSendBtn];

    self.kbdBkspBtn = [self makePillButton:@"⌫"
                                        bg:[UIColor colorWithWhite:1.0 alpha:0.12]
                                        fg:[UIColor whiteColor]
                                    action:@selector(didTapKbdBackspace)];
    [self.kbdBar addSubview:self.kbdBkspBtn];

    self.kbdCloseBtn = [UIButton buttonWithType:UIButtonTypeSystem];
    [self.kbdCloseBtn setTitle:@"✕" forState:UIControlStateNormal];
    [self.kbdCloseBtn setTitleColor:[UIColor colorWithWhite:0.90 alpha:1.0] forState:UIControlStateNormal];
    self.kbdCloseBtn.titleLabel.font = [UIFont systemFontOfSize:13.0 weight:UIFontWeightBold];
    self.kbdCloseBtn.backgroundColor = [UIColor colorWithWhite:1.0 alpha:0.12];
    self.kbdCloseBtn.layer.cornerRadius = 15.0;
    [self.kbdCloseBtn addTarget:self action:@selector(hideKeyboardBar) forControlEvents:UIControlEventTouchUpInside];
    [self.kbdBar addSubview:self.kbdCloseBtn];

    [self.view addSubview:self.kbdBar];
}

- (void)layoutKeyboardBar {
    UIEdgeInsets ins = [self safeOverlayInsets];
    CGFloat barH = 94.0;
    CGFloat w = MAX(260.0, self.view.bounds.size.width - ins.left - ins.right);
    CGFloat bottomInset = MAX(ins.bottom, self.keyboardVisibleHeight + 8.0);
    CGFloat y = MAX(ins.top, self.view.bounds.size.height - bottomInset - barH);
    self.kbdBar.frame = CGRectMake(ins.left, y, w, barH);

    CGFloat innerW = w - 20.0;
    self.kbdQuickScroll.frame = CGRectMake(10.0, 10.0, innerW, 30.0);

    CGFloat rowY = 48.0;
    CGFloat closeW = 30.0;
    CGFloat bkspW = 44.0;
    CGFloat sendW = 54.0;
    CGFloat fieldW = MAX(100.0, innerW - sendW - bkspW - closeW - 18.0);
    self.kbdField.frame = CGRectMake(10.0, rowY, fieldW, 36.0);
    self.kbdSendBtn.frame = CGRectMake(10.0 + fieldW + 6.0, rowY, sendW, 36.0);
    self.kbdBkspBtn.frame = CGRectMake(10.0 + fieldW + 6.0 + sendW + 6.0, rowY, bkspW, 36.0);
    self.kbdCloseBtn.frame = CGRectMake(10.0 + innerW - closeW, rowY + 3.0, closeW, 30.0);
}

- (void)showKeyboardBar {
    [self hideFloatingBar];
    self.kbdBar.hidden = NO;
    [self.view bringSubviewToFront:self.kbdBar];
    [self layoutKeyboardBar];
    [self.kbdField becomeFirstResponder];
}

- (void)hideKeyboardBar {
    [self.kbdField resignFirstResponder];
    self.kbdBar.hidden = YES;
    [self becomeFirstResponder];
}

- (void)handleKeyboardWillChangeFrame:(NSNotification *)note {
    CGRect endFrame = [note.userInfo[UIKeyboardFrameEndUserInfoKey] CGRectValue];
    CGRect inView = [self.view convertRect:endFrame fromView:nil];
    CGFloat overlap = MAX(0.0, CGRectGetMaxY(self.view.bounds) - CGRectGetMinY(inView));
    self.keyboardVisibleHeight = overlap;
    if (!self.kbdBar.hidden) {
        [UIView animateWithDuration:0.20 animations:^{
            [self layoutKeyboardBar];
        }];
    }
}

- (void)didTapQuickKey:(UIButton *)sender {
    NSString *spec = sender.accessibilityIdentifier;
    if ([spec hasPrefix:@"key:"]) {
        NSString *k = [spec substringFromIndex:4];
        [self.videoBridge sendTouchPayload:@{ @"type": @"key", @"key": k }];
    } else if ([spec hasPrefix:@"hotkey:"]) {
        NSString *c = [spec substringFromIndex:7];
        [self.videoBridge sendTouchPayload:@{ @"type": @"hotkey", @"combo": c }];
    }
}

- (void)didTapSendKbdText {
    NSString *txt = self.kbdField.text;
    if (txt.length > 0) {
        [self.videoBridge sendTouchPayload:@{ @"type": @"text", @"text": txt }];
        self.kbdField.text = @"";
    }
}

- (void)didTapKbdBackspace {
    if (self.kbdField.text.length > 0) {
        [self.kbdField deleteBackward];
    } else {
        [self.videoBridge sendTouchPayload:@{ @"type": @"key", @"key": @"backspace" }];
    }
}

- (BOOL)textFieldShouldReturn:(UITextField *)textField {
    NSString *txt = textField.text;
    if (txt.length > 0) {
        [self.videoBridge sendTouchPayload:@{ @"type": @"text", @"text": txt }];
        textField.text = @"";
    }
    [self.videoBridge sendTouchPayload:@{ @"type": @"key", @"key": @"enter" }];
    return NO;
}

- (void)pressesBegan:(NSSet<UIPress *> *)presses withEvent:(UIPressesEvent *)event {
    if (@available(iOS 13.4, *)) {
        if (self.videoBridge.isConnected && !self.inDeckMode && !self.kbdField.isFirstResponder) {
            BOOL handled = NO;
            for (UIPress *press in presses) {
                UIKey *key = press.key;
                if (key == nil) continue;
                NSInteger hid = (NSInteger)key.keyCode;
                // Ignore bare modifier keys (USB HID 0xE0..0xE7)
                if (hid >= 0xE0 && hid <= 0xE7) continue;

                UIKeyModifierFlags mods = key.modifierFlags;
                BOOL hasCtrl  = (mods & UIKeyModifierControl) != 0;
                BOOL hasAlt   = (mods & UIKeyModifierAlternate) != 0;
                BOOL hasCmd   = (mods & UIKeyModifierCommand) != 0;
                BOOL hasShift = (mods & UIKeyModifierShift) != 0;

                NSString *specialTok = nil;
                switch (hid) {
                    case 0x28: case 0x58: specialTok = @"ENTER"; break;
                    case 0x29: specialTok = @"ESC"; break;
                    case 0x2A: specialTok = @"BACKSPACE"; break;
                    case 0x2B: specialTok = @"TAB"; break;
                    case 0x2C: specialTok = @"SPACE"; break;
                    case 0x4A: specialTok = @"HOME"; break;
                    case 0x4B: specialTok = @"PGUP"; break;
                    case 0x4C: specialTok = @"DEL"; break;
                    case 0x4D: specialTok = @"END"; break;
                    case 0x4E: specialTok = @"PGDN"; break;
                    case 0x4F: specialTok = @"RIGHT"; break;
                    case 0x50: specialTok = @"LEFT"; break;
                    case 0x51: specialTok = @"DOWN"; break;
                    case 0x52: specialTok = @"UP"; break;
                    default:
                        if (hid >= 0x3A && hid <= 0x45) {
                            specialTok = [NSString stringWithFormat:@"F%ld", (long)(hid - 0x3A + 1)];
                        }
                        break;
                }

                if (hasCtrl || hasAlt || hasCmd) {
                    NSMutableArray<NSString *> *parts = [NSMutableArray array];
                    if (hasCtrl)  [parts addObject:@"CTRL"];
                    if (hasAlt)   [parts addObject:@"ALT"];
                    if (hasCmd)   [parts addObject:@"WIN"];
                    if (hasShift) [parts addObject:@"SHIFT"];
                    NSString *tok = specialTok;
                    if (!tok) {
                        if (hid >= 0x04 && hid <= 0x1D) {
                            unichar ch = (unichar)('A' + (hid - 0x04));
                            tok = [NSString stringWithCharacters:&ch length:1];
                        } else if (hid >= 0x1E && hid <= 0x26) {
                            unichar ch = (unichar)('1' + (hid - 0x1E));
                            tok = [NSString stringWithCharacters:&ch length:1];
                        } else if (hid == 0x27) {
                            tok = @"0";
                        }
                    }
                    if (tok) {
                        [parts addObject:tok];
                        [self.videoBridge sendTouchPayload:@{ @"type": @"hotkey", @"combo": [parts componentsJoinedByString:@"+"] }];
                        handled = YES;
                        continue;
                    }
                }

                if (hid == 0x28 || hid == 0x58) {
                    [self.videoBridge sendTouchPayload:@{ @"type": @"key", @"key": @"enter" }];
                    handled = YES;
                } else if (hid == 0x2A) {
                    [self.videoBridge sendTouchPayload:@{ @"type": @"key", @"key": @"backspace" }];
                    handled = YES;
                } else if (hid == 0x29) {
                    [self.videoBridge sendTouchPayload:@{ @"type": @"key", @"key": @"esc" }];
                    handled = YES;
                } else if (hid == 0x2B) {
                    [self.videoBridge sendTouchPayload:@{ @"type": @"key", @"key": @"tab" }];
                    handled = YES;
                } else if (hid == 0x2C) {
                    [self.videoBridge sendTouchPayload:@{ @"type": @"key", @"key": @"space" }];
                    handled = YES;
                } else if (specialTok) {
                    [self.videoBridge sendTouchPayload:@{ @"type": @"hotkey", @"combo": specialTok }];
                    handled = YES;
                } else if (key.characters.length > 0) {
                    [self.videoBridge sendTouchPayload:@{ @"type": @"text", @"text": key.characters }];
                    handled = YES;
                }
            }
            if (handled) return;
        }
    }
    [super pressesBegan:presses withEvent:event];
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
    #pragma clang diagnostic push
    #pragma clang diagnostic ignored "-Wdeprecated-declarations"
    b.contentEdgeInsets = UIEdgeInsetsMake(7, 12, 7, 12);
    #pragma clang diagnostic pop
    [b addTarget:self action:sel forControlEvents:UIControlEventTouchUpInside];
    return b;
}

- (void)buildFloatingBar {
    self.monButtons = [NSMutableArray array];
    self.qualityButtons = [NSMutableArray array];
    NSUserDefaults *ud = [NSUserDefaults standardUserDefaults];
    if ([ud objectForKey:@"gear_rel_x"] != nil && [ud objectForKey:@"gear_rel_y"] != nil) {
        self.gearRelX = (CGFloat)[ud doubleForKey:@"gear_rel_x"];
        self.gearRelY = (CGFloat)[ud doubleForKey:@"gear_rel_y"];
    } else {
        self.gearRelX = 0.98;
        self.gearRelY = 0.04;
    }

    // 1. Smart Auto-Wrapping Popover Card
    self.floatingBar = [[UIView alloc] initWithFrame:CGRectMake(12, 64, 340, 140)];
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

    self.refreshBarBtn = [UIButton buttonWithType:UIButtonTypeSystem];
    [self.refreshBarBtn setTitle:@"↻" forState:UIControlStateNormal];
    [self.refreshBarBtn setTitleColor:[UIColor colorWithWhite:0.88 alpha:1.0] forState:UIControlStateNormal];
    self.refreshBarBtn.titleLabel.font = [UIFont systemFontOfSize:14.0 weight:UIFontWeightBold];
    self.refreshBarBtn.backgroundColor = [UIColor colorWithWhite:1.0 alpha:0.12];
    self.refreshBarBtn.layer.cornerRadius = 14.0;
    [self.refreshBarBtn addTarget:self action:@selector(requestRefresh) forControlEvents:UIControlEventTouchUpInside];
    [self.floatingHeader addSubview:self.refreshBarBtn];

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

    self.connectBtn = [self makePillButton:@"Kết nối"
                                        bg:[UIColor colorWithWhite:1.0 alpha:0.12]
                                        fg:[UIColor whiteColor]
                                    action:@selector(showHostPicker)];
    [self.floatingBar addSubview:self.connectBtn];

    NSArray<NSArray<NSString *> *> *profs = @[
        @[@"Ultra", @"ultra_60"],
        @[@"Balanced", @"balanced_60"],
        @[@"Eco", @"eco_30"],
    ];
    for (NSArray<NSString *> *p in profs) {
        UIButton *qb = [self makePillButton:p[0]
                                         bg:[UIColor colorWithWhite:1.0 alpha:0.11]
                                         fg:[UIColor whiteColor]
                                     action:@selector(didTapQualityButton:)];
        qb.accessibilityIdentifier = p[1];
        [self.floatingBar addSubview:qb];
        [self.qualityButtons addObject:qb];
    }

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

    self.trackpadBtn = [self makePillButton:@"Trackpad"
                                         bg:[UIColor colorWithWhite:1.0 alpha:0.11]
                                         fg:[UIColor whiteColor]
                                     action:@selector(toggleTrackpadMode)];
    [self.floatingBar addSubview:self.trackpadBtn];

    self.fillBtn = [self makePillButton:@"Vừa khung"
                                     bg:[UIColor colorWithWhite:1.0 alpha:0.11]
                                     fg:[UIColor whiteColor]
                                 action:@selector(toggleFillMode)];
    [self.floatingBar addSubview:self.fillBtn];

    self.safeFitBtn = [self makePillButton:@"Tránh tai thỏ"
                                        bg:[UIColor colorWithWhite:1.0 alpha:0.11]
                                        fg:[UIColor whiteColor]
                                    action:@selector(toggleSafeAreaFit)];
    [self.floatingBar addSubview:self.safeFitBtn];

    self.kbdBtn = [self makePillButton:@"Bàn phím"
                                    bg:[UIColor colorWithWhite:1.0 alpha:0.11]
                                    fg:[UIColor whiteColor]
                                action:@selector(showKeyboardBar)];
    [self.floatingBar addSubview:self.kbdBtn];

    [self.view addSubview:self.floatingBar];

    // 2. Freely Draggable Floating Gear Button (44x44pt AssistiveTouch-grade)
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

    [self refreshToggleButtons];
    [self rebuildMonitorButtons];
    [self applyGearPositionFromRelative];
    [self layoutFloatingBarAndPosition];
}

- (void)viewDidLayoutSubviews {
    [super viewDidLayoutSubviews];
    [self updateVideoContainerAndLayout];
    if (CGAffineTransformIsIdentity(self.showBarBtn.transform)) {
        [self applyGearPositionFromRelative];
    }
    if (self.barExpanded && !self.floatingBar.hidden) {
        self.floatingBar.transform = CGAffineTransformIdentity;
        [self layoutFloatingBarAndPosition];
    }
    if (!self.kbdBar.hidden) {
        [self layoutKeyboardBar];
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

    CGFloat maxPanelW = MIN(430.0, safeW - 8.0);
    CGFloat maxInnerW = MAX(196.0, maxPanelW - padX * 2.0);

    NSMutableArray<UIButton *> *items = [NSMutableArray array];
    if (self.deckBtn) [items addObject:self.deckBtn];
    if (self.connectBtn) [items addObject:self.connectBtn];
    [items addObjectsFromArray:self.monButtons];
    [items addObjectsFromArray:self.qualityButtons];
    if (self.rclickBtn) [items addObject:self.rclickBtn];
    if (self.dragBtn) [items addObject:self.dragBtn];
    if (self.trackpadBtn) [items addObject:self.trackpadBtn];
    if (self.fillBtn) [items addObject:self.fillBtn];
    if (self.safeFitBtn) [items addObject:self.safeFitBtn];
    if (self.kbdBtn) [items addObject:self.kbdBtn];

    CGFloat curX = 0.0;
    CGFloat curY = 0.0;
    CGFloat maxRowW = 0.0;
    NSMutableArray<NSValue *> *frames = [NSMutableArray arrayWithCapacity:items.count];

    for (UIButton *b in items) {
        CGSize sz = [b sizeThatFits:CGSizeMake(maxInnerW, btnH)];
        CGFloat bw = MAX(62.0, MIN(maxInnerW, ceil(sz.width)));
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

    [self.fpsPillLabel sizeToFit];
    CGFloat minHeaderInnerW = ceil(self.fpsPillLabel.bounds.size.width) + 12.0 + 64.0;
    CGFloat innerW = MIN(maxInnerW, MAX(maxRowW, minHeaderInnerW));
    CGFloat panelW = innerW + padX * 2.0;

    CGFloat buttonsStartY = padY + headerH + 8.0 + 1.0 + 9.0;
    CGFloat buttonsTotalH = (items.count > 0) ? (curY + btnH) : 0.0;
    CGFloat panelH = buttonsStartY + buttonsTotalH + padY;

    self.floatingHeader.frame = CGRectMake(padX, padY, innerW, headerH);
    self.fpsPillLabel.frame = CGRectMake(0, 0, innerW - 68.0, headerH);
    self.refreshBarBtn.frame = CGRectMake(innerW - 62.0, 0, 28.0, 28.0);
    self.closeBarBtn.frame = CGRectMake(innerW - 28.0, 0, 28.0, 28.0);
    self.floatingDivider.frame = CGRectMake(padX, padY + headerH + 8.0, innerW, 1.0);

    for (NSUInteger i = 0; i < items.count; i++) {
        CGRect rf = frames[i].CGRectValue;
        items[i].frame = CGRectMake(padX + rf.origin.x, buttonsStartY + rf.origin.y, rf.size.width, rf.size.height);
    }

    CGPoint gc = self.showBarBtn.center;
    CGRect gearF = CGRectMake(gc.x - 22.0, gc.y - 22.0, 44.0, 44.0);
    CGFloat anchorGap = 10.0;
    CGFloat safeTop = ins.top;
    CGFloat safeBot = self.view.bounds.size.height - ins.bottom;
    CGFloat safeLeft = ins.left;
    CGFloat safeRight = self.view.bounds.size.width - ins.right;

    CGFloat y;
    if ((safeBot - (CGRectGetMaxY(gearF) + anchorGap)) >= panelH) {
        y = CGRectGetMaxY(gearF) + anchorGap;
    } else if (((CGRectGetMinY(gearF) - anchorGap) - safeTop) >= panelH) {
        y = CGRectGetMinY(gearF) - anchorGap - panelH;
    } else {
        y = MAX(safeTop, MIN(safeBot - panelH, CGRectGetMidY(gearF) - panelH * 0.5));
    }

    CGFloat x;
    if (CGRectGetMidX(gearF) > self.view.bounds.size.width * 0.5) {
        x = CGRectGetMaxX(gearF) - panelW;
    } else {
        x = CGRectGetMinX(gearF);
    }
    x = MAX(safeLeft, MIN(safeRight - panelW, x));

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

    NSInteger cnt = MAX(1, MIN(6, self.monitorCount));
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
    [self switchTargetDisplay:sender.tag];
}

- (void)switchTargetDisplay:(NSInteger)idx {
    self.activeMonitor = MAX(0, idx);
    [self rebuildMonitorButtons];
    [self.videoBridge sendSwitchMonitor:(uint8_t)self.activeMonitor];
}

- (void)didTapQualityButton:(UIButton *)sender {
    NSString *pid = sender.accessibilityIdentifier;
    if (pid.length > 0) {
        [self selectVideoProfile:pid];
    }
}

- (void)selectVideoProfile:(NSString *)profileId {
    self.activeProfile = profileId;
    [[NSUserDefaults standardUserDefaults] setObject:profileId forKey:@"video_profile"];
    [self refreshToggleButtons];
    if (self.videoBridge.isConnected) {
        [self sendCurrentClientCaps];
    }
}

- (void)sendCurrentClientCaps {
    UIScreen *scr = [UIScreen mainScreen];
    CGRect nb = scr.nativeBounds;
    NSInteger w = (NSInteger)llround(MAX(nb.size.width, nb.size.height));
    NSInteger h = (NSInteger)llround(MIN(nb.size.width, nb.size.height));
    NSInteger hz = MAX(30, MIN(240, scr.maximumFramesPerSecond));
    NSString *devName = [UIDevice currentDevice].model ?: @"iOS";
    [self.videoBridge sendClientCapsWidth:w height:h hz:hz profile:self.activeProfile deviceName:devName];
}

- (void)refreshToggleButtons {
    UIColor *idleBg = [UIColor colorWithWhite:1.0 alpha:0.11];
    UIColor *amberBg = [UIColor colorWithRed:0.96 green:0.62 blue:0.04 alpha:1.0];
    UIColor *blueBg = [UIColor colorWithRed:0.04 green:0.52 blue:1.0 alpha:1.0];
    UIColor *greenBg = [UIColor colorWithRed:0.06 green:0.73 blue:0.51 alpha:1.0];

    self.rclickBtn.backgroundColor = self.rightClickNext ? amberBg : idleBg;
    self.dragBtn.backgroundColor = self.dragMode ? amberBg : idleBg;

    [self.trackpadBtn setTitle:(self.trackpadMode ? @"Trackpad ✓" : @"Chạm trực tiếp") forState:UIControlStateNormal];
    self.trackpadBtn.backgroundColor = self.trackpadMode ? greenBg : idleBg;

    [self.fillBtn setTitle:(self.fillMode ? @"Tràn màn" : @"Vừa khung") forState:UIControlStateNormal];
    self.fillBtn.backgroundColor = self.fillMode ? blueBg : idleBg;

    [self.safeFitBtn setTitle:(self.safeAreaFit ? @"Tránh tai thỏ ✓" : @"Tràn viền") forState:UIControlStateNormal];
    self.safeFitBtn.backgroundColor = self.safeAreaFit ? blueBg : idleBg;

    for (UIButton *qb in self.qualityButtons) {
        BOOL active = [qb.accessibilityIdentifier isEqualToString:self.activeProfile];
        qb.backgroundColor = active ? blueBg : idleBg;
    }

    if (self.barExpanded) {
        [self layoutFloatingBarAndPosition];
    }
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

- (void)toggleTrackpadMode {
    self.trackpadMode = !self.trackpadMode;
    [[NSUserDefaults standardUserDefaults] setBool:self.trackpadMode forKey:@"trackpad_mode"];
    [self refreshToggleButtons];
}

- (void)toggleFillMode {
    self.fillMode = !self.fillMode;
    self.zoomScale = 1.0;
    self.panX = 0.0;
    self.panY = 0.0;
    [[NSUserDefaults standardUserDefaults] setBool:self.fillMode forKey:@"fill_mode"];
    [self updateVideoContainerAndLayout];
    [self refreshToggleButtons];
}

- (void)toggleSafeAreaFit {
    self.safeAreaFit = !self.safeAreaFit;
    self.zoomScale = 1.0;
    self.panX = 0.0;
    self.panY = 0.0;
    [[NSUserDefaults standardUserDefaults] setBool:self.safeAreaFit forKey:@"safe_area_fit"];
    [self updateVideoContainerAndLayout];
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
    [self hideKeyboardBar];
    [self.videoBridge sendPaused:YES];
    self.videoContainer.hidden = YES;
    self.floatingBar.hidden = YES;
    self.showBarBtn.hidden = YES;
    self.overlayScrollView.hidden = YES;
    self.webView.hidden = NO;
    if (!self.deckLoaded) {
        [self loadDeckUrl];
    } else {
        [self.webView evaluateJavaScript:@"if(typeof switchTab==='function'){switchTab('deck');}" completionHandler:nil];
    }
}

- (void)showNativeMonitorView {
    self.inDeckMode = NO;
    self.webView.hidden = YES;
    self.videoContainer.hidden = NO;
    self.overlayScrollView.hidden = YES;
    self.showBarBtn.hidden = NO;
    [self updateVideoContainerAndLayout];
    [self applyGearPositionFromRelative];
    [self showFloatingBar];
    [self becomeFirstResponder];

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

- (BOOL)isAllowedWebHost:(NSString *)host {
    if (host.length == 0) return NO;
    NSString *h = host.lowercaseString;
    if ([h isEqualToString:@"127.0.0.1"] || [h isEqualToString:@"localhost"] || [h isEqualToString:@"::1"]) {
        return YES;
    }
    if (self.wifiHost.length > 0 && [h isEqualToString:self.wifiHost.lowercaseString]) {
        return YES;
    }
    if (self.manualWebHost.length > 0 && [h isEqualToString:self.manualWebHost.lowercaseString]) {
        return YES;
    }
    return NO;
}

- (void)userContentController:(WKUserContentController *)userContentController didReceiveScriptMessage:(WKScriptMessage *)message {
    if (![self isAllowedWebHost:message.frameInfo.securityOrigin.host]) {
        return;
    }
    if ([message.body isKindOfClass:[NSDictionary class]]) {
        NSDictionary *body = (NSDictionary *)message.body;
        NSString *act = body[@"action"];
        if ([act isEqualToString:@"show_native_video"] && self.videoBridge.isConnected) {
            [self showNativeMonitorView];
        } else if ([act isEqualToString:@"set_video_profile"]) {
            NSString *pid = body[@"profile"];
            if ([pid isKindOfClass:[NSString class]] && pid.length > 0) {
                [self selectVideoProfile:pid];
            }
        } else if ([act isEqualToString:@"set_target_display"]) {
            NSNumber *idx = body[@"monitor"];
            if ([idx isKindOfClass:[NSNumber class]]) {
                [self switchTargetDisplay:idx.integerValue];
            }
        } else if ([act isEqualToString:@"request_refresh"]) {
            [self requestRefresh];
        } else if ([act isEqualToString:@"connect_host"]) {
            NSString *ip = body[@"ip"];
            NSString *pin = body[@"pin"];
            if ([ip isKindOfClass:[NSString class]] && ip.length > 0) {
                [self connectToWifiHost:ip httpPort:8585 videoPort:8587 pin:[pin isKindOfClass:[NSString class]] ? pin : @""];
            }
        }
    }
}

#pragma mark - DirectVideoBridgeDelegate (Hardware H.264 60/120 FPS!)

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

- (void)directVideoDidConnectViaUsb:(BOOL)isUsb hostLabel:(NSString *)hostLabel {
    self.lastRttMs = -1;
    self.deckLoaded = NO;
    [self sendCurrentClientCaps];
    self.dotView.backgroundColor = [UIColor colorWithRed:0.133 green:0.773 blue:0.369 alpha:1.0];
    self.statusLabel.textColor = [UIColor colorWithRed:0.133 green:0.773 blue:0.369 alpha:1.0];
    self.statusLabel.text = isUsb
        ? @"Đã kết nối cáp USB H.264 60 FPS!"
        : [NSString stringWithFormat:@"Đã kết nối Wi-Fi (%@) H.264 60 FPS!", hostLabel];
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

    self.lastRttMs = -1;
    if (!self.inDeckMode) {
        self.barExpanded = NO;
        [self hideKeyboardBar];
        [self refreshGearButtonAppearance];
        self.videoContainer.hidden = YES;
        self.floatingBar.hidden = YES;
        self.showBarBtn.hidden = YES;
        if (!self.usbBridge.isConnected) {
            self.overlayScrollView.hidden = NO;
            self.overlayScrollView.alpha = 1.0;
            self.dotView.backgroundColor = [UIColor colorWithRed:0.976 green:0.451 blue:0.086 alpha:1.0];
            self.statusLabel.textColor = [UIColor colorWithRed:0.976 green:0.451 blue:0.086 alpha:1.0];
            self.statusLabel.text = @"Mất kết nối — đang chờ cắm lại cáp USB hoặc Wi-Fi...";
        } else {
            self.webView.hidden = NO;
        }
    }
}

- (void)directVideoDidFailAuthWithMessage:(NSString *)message {
    self.barExpanded = NO;
    [self hideKeyboardBar];
    self.videoContainer.hidden = YES;
    self.floatingBar.hidden = YES;
    self.showBarBtn.hidden = YES;
    self.overlayScrollView.hidden = NO;
    self.overlayScrollView.alpha = 1.0;
    self.dotView.backgroundColor = [UIColor colorWithRed:0.94 green:0.27 blue:0.27 alpha:1.0];
    self.statusLabel.textColor = [UIColor colorWithRed:0.97 green:0.44 blue:0.44 alpha:1.0];
    self.statusLabel.text = message ?: @"Sai mã PIN 6 số.";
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
        [self updateVideoContainerAndLayout];
    });
}

- (void)directVideoDidReceiveSampleBuffer:(CMSampleBufferRef)sampleBuffer isIdr:(BOOL)isIdr {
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

- (void)directVideoDidMeasureRttMs:(NSInteger)rttMs {
    self.lastRttMs = rttMs;
}

#pragma mark - UsbBridgeDelegate (HTTP/WS Stream Deck on port 8586 / Wi-Fi 8585)

- (void)loadDeckRequestUrl:(NSURL *)url {
    if (!url) return;
    NSMutableURLRequest *req = [NSMutableURLRequest requestWithURL:url
                                                       cachePolicy:NSURLRequestReloadIgnoringLocalCacheData
                                                   timeoutInterval:6.0];
    [self.webView loadRequest:req];
}

- (void)loadDeckUrl {
    self.deckLoaded = YES;
    if (self.videoBridge.isConnected && !self.videoBridge.isUsbSession && self.wifiHost.length > 0) {
        NSString *host = [self.wifiHost copy];
        uint16_t httpPort = self.wifiHttpPort;
        NSString *pin = [self.wifiPin copy] ?: @"";
        NSURL *deckUrl = [NSURL URLWithString:[NSString stringWithFormat:@"http://%@:%u/?native=1", host, httpPort]];
        if (!deckUrl) return;

        if (pin.length > 0) {
            NSURL *authUrl = [NSURL URLWithString:[NSString stringWithFormat:@"http://%@:%u/api/auth", host, httpPort]];
            if (authUrl) {
                NSMutableURLRequest *authReq = [NSMutableURLRequest requestWithURL:authUrl
                                                                       cachePolicy:NSURLRequestReloadIgnoringLocalCacheData
                                                                   timeoutInterval:4.0];
                authReq.HTTPMethod = @"POST";
                [authReq setValue:@"application/json" forHTTPHeaderField:@"Content-Type"];
                authReq.HTTPBody = [NSJSONSerialization dataWithJSONObject:@{@"pin": pin} options:0 error:nil];

                __weak typeof(self) weakSelf = self;
                NSURLSessionDataTask *task = [[NSURLSession sharedSession] dataTaskWithRequest:authReq
                                                                             completionHandler:^(NSData *data, NSURLResponse *response, NSError *error) {
                    (void)data;
                    (void)error;
                    NSArray<NSHTTPCookie *> *cookies = nil;
                    if ([response isKindOfClass:[NSHTTPURLResponse class]]) {
                        NSHTTPURLResponse *httpResp = (NSHTTPURLResponse *)response;
                        NSDictionary *hdrs = httpResp.allHeaderFields;
                        if (hdrs) {
                            cookies = [NSHTTPCookie cookiesWithResponseHeaderFields:hdrs forURL:authUrl];
                        }
                    }
                    dispatch_async(dispatch_get_main_queue(), ^{
                        __strong typeof(weakSelf) strongSelf = weakSelf;
                        if (!strongSelf) return;
                        if (@available(iOS 11.0, *)) {
                            if (cookies.count > 0) {
                                WKHTTPCookieStore *store = strongSelf.webView.configuration.websiteDataStore.httpCookieStore;
                                dispatch_group_t grp = dispatch_group_create();
                                for (NSHTTPCookie *c in cookies) {
                                    dispatch_group_enter(grp);
                                    [store setCookie:c completionHandler:^{
                                        dispatch_group_leave(grp);
                                    }];
                                }
                                dispatch_group_notify(grp, dispatch_get_main_queue(), ^{
                                    [strongSelf loadDeckRequestUrl:deckUrl];
                                });
                                return;
                            }
                        }
                        [strongSelf loadDeckRequestUrl:deckUrl];
                    });
                }];
                [task resume];
                return;
            }
        }
        [self loadDeckRequestUrl:deckUrl];
        return;
    }

    NSURL *usbUrl = [NSURL URLWithString:@"http://127.0.0.1:8585/?usb=1&native=1"];
    [self loadDeckRequestUrl:usbUrl];
}

- (void)usbBridgeDidConnect {
    self.dotView.backgroundColor = [UIColor colorWithRed:0.133 green:0.773 blue:0.369 alpha:1.0];
    self.statusLabel.textColor = [UIColor colorWithRed:0.133 green:0.773 blue:0.369 alpha:1.0];
    self.statusLabel.text = @"Đã kết nối USB H.264 60 FPS! Đang tải...";
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(1.5 * NSEC_PER_SEC)), dispatch_get_main_queue(), ^{
        if (self.usbBridge.isConnected && !self.videoBridge.isConnected && !self.deckLoaded) {
            self.webView.hidden = NO;
            [self loadDeckUrl];
        }
    });
}

- (void)usbBridgeDidDisconnect {
    self.deckLoaded = NO;
    if (!self.videoBridge.isConnected) {
        self.dotView.backgroundColor = [UIColor colorWithRed:0.976 green:0.451 blue:0.086 alpha:1.0];
        self.statusLabel.textColor = [UIColor colorWithRed:0.976 green:0.451 blue:0.086 alpha:1.0];
        self.statusLabel.text = @"Mất kết nối cáp USB — đang chờ cắm lại hoặc chọn Wi-Fi...";
        self.overlayScrollView.hidden = NO;
        self.overlayScrollView.alpha = 1.0;
    }
}

- (void)webView:(WKWebView *)webView
decidePolicyForNavigationAction:(WKNavigationAction *)navigationAction
decisionHandler:(void (^)(WKNavigationActionPolicy))decisionHandler {
    NSURL *url = navigationAction.request.URL;
    NSString *scheme = url.scheme.lowercaseString;
    if ([scheme isEqualToString:@"about"]) {
        decisionHandler(WKNavigationActionPolicyAllow);
        return;
    }
    if (([scheme isEqualToString:@"http"] || [scheme isEqualToString:@"https"])
        && [self isAllowedWebHost:url.host]) {
        decisionHandler(WKNavigationActionPolicyAllow);
        return;
    }
    decisionHandler(WKNavigationActionPolicyCancel);
}

- (void)webView:(WKWebView *)webView didFinishNavigation:(WKNavigation *)navigation {
    if (self.inDeckMode) {
        [webView evaluateJavaScript:@"if(typeof switchTab==='function'){switchTab('deck');}" completionHandler:nil];
    }
    if (!self.videoBridge.isConnected || self.inDeckMode) {
        [UIView animateWithDuration:0.20 animations:^{
            self.overlayScrollView.alpha = 0.0;
        } completion:^(BOOL finished) {
            if (self.overlayScrollView.alpha == 0.0) self.overlayScrollView.hidden = YES;
        }];
    }
}

- (void)webView:(WKWebView *)webView didFailProvisionalNavigation:(WKNavigation *)navigation withError:(NSError *)error {
    if (self.usbBridge.isConnected || (self.videoBridge.isConnected && self.inDeckMode)) {
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(0.8 * NSEC_PER_SEC)), dispatch_get_main_queue(), ^{
            if (self.inDeckMode) [self loadDeckUrl];
        });
    }
}

#pragma mark - Waiting Overlay, UDP 8588 Discovery & Host Picker

- (void)buildWaitingOverlay {
    self.overlayScrollView = [[UIScrollView alloc] initWithFrame:self.view.bounds];
    self.overlayScrollView.autoresizingMask = UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight;
    self.overlayScrollView.backgroundColor = [UIColor colorWithRed:0.067 green:0.071 blue:0.078 alpha:1.0];
    self.overlayScrollView.alwaysBounceVertical = YES;

    UIView *content = [[UIView alloc] init];
    content.translatesAutoresizingMaskIntoConstraints = NO;
    [self.overlayScrollView addSubview:content];

    UIView *card = [[UIView alloc] init];
    card.translatesAutoresizingMaskIntoConstraints = NO;
    card.backgroundColor = [UIColor colorWithRed:0.094 green:0.102 blue:0.118 alpha:1.0];
    card.layer.cornerRadius = 24.0;
    card.layer.borderWidth = 1.0;
    card.layer.borderColor = [UIColor colorWithWhite:1.0 alpha:0.10].CGColor;
    [content addSubview:card];

    self.dotView = [[UIView alloc] init];
    self.dotView.translatesAutoresizingMaskIntoConstraints = NO;
    self.dotView.backgroundColor = [UIColor colorWithRed:0.976 green:0.451 blue:0.086 alpha:1.0];
    self.dotView.layer.cornerRadius = 6.0;
    [card addSubview:self.dotView];

    UILabel *titleLbl = [[UILabel alloc] init];
    titleLbl.translatesAutoresizingMaskIntoConstraints = NO;
    titleLbl.text = @"StreamDesk Pro";
    titleLbl.font = [UIFont systemFontOfSize:25.0 weight:UIFontWeightBold];
    titleLbl.textColor = [UIColor colorWithWhite:0.96 alpha:1.0];
    [card addSubview:titleLbl];

    self.statusLabel = [[UILabel alloc] init];
    self.statusLabel.translatesAutoresizingMaskIntoConstraints = NO;
    self.statusLabel.text = @"Đang chờ cáp USB (Lightning / USB-C) hoặc Wi-Fi H.264...";
    self.statusLabel.font = [UIFont systemFontOfSize:15.0 weight:UIFontWeightSemibold];
    self.statusLabel.textColor = [UIColor colorWithRed:0.976 green:0.451 blue:0.086 alpha:1.0];
    self.statusLabel.numberOfLines = 0;
    [card addSubview:self.statusLabel];

    UILabel *guideLbl = [[UILabel alloc] init];
    guideLbl.translatesAutoresizingMaskIntoConstraints = NO;
    guideLbl.text = @"1. Cắm cáp USB (Lightning / USB-C) từ iPhone / iPad vào máy tính Windows.\n2. Mở StreamDeskIOS.exe v6.0 trên PC (tự truyền H.264 phần cứng < 2 ms).\n3. Hoặc chọn 'Tìm PC Wi-Fi / Nhập IP' để truyền H.264 60/120 FPS không dây!";
    guideLbl.font = [UIFont systemFontOfSize:13.5 weight:UIFontWeightRegular];
    guideLbl.textColor = [UIColor colorWithRed:0.61 green:0.64 blue:0.69 alpha:1.0];
    guideLbl.numberOfLines = 0;
    [card addSubview:guideLbl];

    UIButton *wifiBtn = [UIButton buttonWithType:UIButtonTypeSystem];
    wifiBtn.translatesAutoresizingMaskIntoConstraints = NO;
    [wifiBtn setTitle:@"Tìm PC Wi-Fi / Nhập IP (H.264 60 FPS)" forState:UIControlStateNormal];
    [wifiBtn setTitleColor:[UIColor whiteColor] forState:UIControlStateNormal];
    wifiBtn.titleLabel.font = [UIFont systemFontOfSize:14.0 weight:UIFontWeightBold];
    wifiBtn.backgroundColor = [UIColor colorWithRed:0.976 green:0.451 blue:0.086 alpha:1.0];
    wifiBtn.layer.cornerRadius = 12.0;
    [wifiBtn addTarget:self action:@selector(showHostPicker) forControlEvents:UIControlEventTouchUpInside];
    [card addSubview:wifiBtn];

    UIButton *manualBtn = [UIButton buttonWithType:UIButtonTypeSystem];
    manualBtn.translatesAutoresizingMaskIntoConstraints = NO;
    [manualBtn setTitle:@"Mở link Web / Cloudflare thủ công" forState:UIControlStateNormal];
    [manualBtn setTitleColor:[UIColor colorWithWhite:0.90 alpha:1.0] forState:UIControlStateNormal];
    manualBtn.titleLabel.font = [UIFont systemFontOfSize:13.5 weight:UIFontWeightSemibold];
    manualBtn.backgroundColor = [UIColor colorWithRed:0.137 green:0.149 blue:0.173 alpha:1.0];
    manualBtn.layer.cornerRadius = 12.0;
    manualBtn.layer.borderWidth = 1.0;
    manualBtn.layer.borderColor = [UIColor colorWithWhite:1.0 alpha:0.12].CGColor;
    [manualBtn addTarget:self action:@selector(promptManualWebUrl) forControlEvents:UIControlEventTouchUpInside];
    [card addSubview:manualBtn];

    UILayoutGuide *frameG = self.overlayScrollView.frameLayoutGuide;
    UILayoutGuide *contentG = self.overlayScrollView.contentLayoutGuide;

    [NSLayoutConstraint activateConstraints:@[
        [content.topAnchor constraintEqualToAnchor:contentG.topAnchor],
        [content.bottomAnchor constraintEqualToAnchor:contentG.bottomAnchor],
        [content.leadingAnchor constraintEqualToAnchor:contentG.leadingAnchor],
        [content.trailingAnchor constraintEqualToAnchor:contentG.trailingAnchor],
        [content.widthAnchor constraintEqualToAnchor:frameG.widthAnchor],
        [content.heightAnchor constraintGreaterThanOrEqualToAnchor:frameG.heightAnchor],

        [card.centerXAnchor constraintEqualToAnchor:content.centerXAnchor],
        [card.centerYAnchor constraintEqualToAnchor:content.centerYAnchor],
        [card.widthAnchor constraintLessThanOrEqualToConstant:480.0],
        [card.leadingAnchor constraintGreaterThanOrEqualToAnchor:content.leadingAnchor constant:20.0],
        [card.trailingAnchor constraintLessThanOrEqualToAnchor:content.trailingAnchor constant:-20.0],
        [card.topAnchor constraintGreaterThanOrEqualToAnchor:content.topAnchor constant:24.0],
        [card.bottomAnchor constraintLessThanOrEqualToAnchor:content.bottomAnchor constant:-24.0],

        [self.dotView.leadingAnchor constraintEqualToAnchor:card.leadingAnchor constant:24.0],
        [self.dotView.centerYAnchor constraintEqualToAnchor:titleLbl.centerYAnchor],
        [self.dotView.widthAnchor constraintEqualToConstant:12.0],
        [self.dotView.heightAnchor constraintEqualToConstant:12.0],

        [titleLbl.topAnchor constraintEqualToAnchor:card.topAnchor constant:24.0],
        [titleLbl.leadingAnchor constraintEqualToAnchor:self.dotView.trailingAnchor constant:12.0],
        [titleLbl.trailingAnchor constraintEqualToAnchor:card.trailingAnchor constant:-24.0],

        [self.statusLabel.topAnchor constraintEqualToAnchor:titleLbl.bottomAnchor constant:12.0],
        [self.statusLabel.leadingAnchor constraintEqualToAnchor:card.leadingAnchor constant:24.0],
        [self.statusLabel.trailingAnchor constraintEqualToAnchor:card.trailingAnchor constant:-24.0],

        [guideLbl.topAnchor constraintEqualToAnchor:self.statusLabel.bottomAnchor constant:14.0],
        [guideLbl.leadingAnchor constraintEqualToAnchor:card.leadingAnchor constant:24.0],
        [guideLbl.trailingAnchor constraintEqualToAnchor:card.trailingAnchor constant:-24.0],

        [wifiBtn.topAnchor constraintEqualToAnchor:guideLbl.bottomAnchor constant:20.0],
        [wifiBtn.leadingAnchor constraintEqualToAnchor:card.leadingAnchor constant:24.0],
        [wifiBtn.trailingAnchor constraintEqualToAnchor:card.trailingAnchor constant:-24.0],
        [wifiBtn.heightAnchor constraintEqualToConstant:44.0],

        [manualBtn.topAnchor constraintEqualToAnchor:wifiBtn.bottomAnchor constant:10.0],
        [manualBtn.leadingAnchor constraintEqualToAnchor:card.leadingAnchor constant:24.0],
        [manualBtn.trailingAnchor constraintEqualToAnchor:card.trailingAnchor constant:-24.0],
        [manualBtn.heightAnchor constraintEqualToConstant:42.0],
        [manualBtn.bottomAnchor constraintEqualToAnchor:card.bottomAnchor constant:-24.0],
    ]];

    [self.view addSubview:self.overlayScrollView];
}

- (void)showHostPicker {
    [self hideFloatingBar];

    UIAlertController *scanning = [UIAlertController alertControllerWithTitle:@"Đang quét mạng LAN..."
                                                                      message:@"Đang tìm máy tính Windows chạy StreamDesk (UDP 8588)..."
                                                               preferredStyle:UIAlertControllerStyleAlert];
    [self presentViewController:scanning animated:YES completion:^{
        [DirectVideoBridge discoverLanHostsWithTimeoutMs:1100 completion:^(NSArray<SDDiscoveredHost *> *hosts) {
            [scanning dismissViewControllerAnimated:YES completion:^{
                [self presentHostPickerSheetWithHosts:hosts];
            }];
        }];
    }];
}

- (void)presentHostPickerSheetWithHosts:(NSArray<SDDiscoveredHost *> *)hosts {
    NSString *msg = (hosts.count > 0)
        ? [NSString stringWithFormat:@"Tìm thấy %lu máy tính Windows trên mạng LAN:", (unsigned long)hosts.count]
        : @"Không tìm thấy PC tự động — chọn chế độ kết nối bên dưới:";
    UIAlertController *sheet = [UIAlertController alertControllerWithTitle:@"Chọn máy tính StreamDesk"
                                                                   message:msg
                                                            preferredStyle:UIAlertControllerStyleActionSheet];

    // 1. Prefer USB cable
    [sheet addAction:[UIAlertAction actionWithTitle:@"🔌 Ưu tiên cáp USB (Lightning / USB-C)"
                                              style:UIAlertActionStyleDefault
                                            handler:^(UIAlertAction *a) {
        [[NSUserDefaults standardUserDefaults] setBool:NO forKey:@"prefer_wifi_mode"];
        [self.videoBridge disconnectWifiAndPreferUsb];
        self.dotView.backgroundColor = [UIColor colorWithRed:0.976 green:0.451 blue:0.086 alpha:1.0];
        self.statusLabel.textColor = [UIColor colorWithRed:0.976 green:0.451 blue:0.086 alpha:1.0];
        self.statusLabel.text = @"Đang chờ cáp USB (Lightning / USB-C)...";
    }]];

    // 2. Discovered LAN hosts (UDP 8588)
    for (SDDiscoveredHost *h in hosts) {
        NSString *ver = (h.version.length > 0) ? [NSString stringWithFormat:@" · v%@", h.version] : @"";
        NSString *title = [NSString stringWithFormat:@"🖥 %@ (%@)%@", h.name, h.ip, ver];
        [sheet addAction:[UIAlertAction actionWithTitle:title
                                                  style:UIAlertActionStyleDefault
                                                handler:^(UIAlertAction *a) {
            [self promptWifiHost:h.ip httpPort:h.httpPort videoPort:h.videoPort];
        }]];
    }

    // 3. Manual Wi-Fi H.264 IP + PIN
    [sheet addAction:[UIAlertAction actionWithTitle:@"📡 Nhập IP & Mã PIN Wi-Fi (H.264 60 FPS)"
                                              style:UIAlertActionStyleDefault
                                            handler:^(UIAlertAction *a) {
        [self promptWifiHost:self.wifiHost httpPort:self.wifiHttpPort videoPort:self.wifiVideoPort];
    }]];

    // 4. Web / Cloudflare fallback
    [sheet addAction:[UIAlertAction actionWithTitle:@"🌐 Mở link Web / Cloudflare thủ công"
                                              style:UIAlertActionStyleDefault
                                            handler:^(UIAlertAction *a) {
        [self promptManualWebUrl];
    }]];

    [sheet addAction:[UIAlertAction actionWithTitle:@"Hủy" style:UIAlertActionStyleCancel handler:nil]];

    // Mandatory iPad popover anchor so ActionSheet never crashes on iPad!
    UIPopoverPresentationController *pop = sheet.popoverPresentationController;
    if (pop) {
        pop.sourceView = self.view;
        pop.sourceRect = CGRectMake(CGRectGetMidX(self.view.bounds), CGRectGetMidY(self.view.bounds), 1.0, 1.0);
        pop.permittedArrowDirections = 0;
    }

    [self presentViewController:sheet animated:YES completion:nil];
}

- (void)promptWifiHost:(NSString *)prefillIp httpPort:(uint16_t)httpPort videoPort:(uint16_t)videoPort {
    UIAlertController *ac = [UIAlertController alertControllerWithTitle:@"Kết nối Wi-Fi H.264 60 FPS"
                                                                message:@"Nhập IP / tên máy Windows và mã PIN 6 số:"
                                                         preferredStyle:UIAlertControllerStyleAlert];
    [ac addTextFieldWithConfigurationHandler:^(UITextField *tf) {
        tf.placeholder = @"192.168.1.10 hoặc PC.local";
        tf.keyboardType = UIKeyboardTypeURL;
        tf.autocorrectionType = UITextAutocorrectionTypeNo;
        tf.autocapitalizationType = UITextAutocapitalizationTypeNone;
        if (prefillIp.length > 0) tf.text = prefillIp;
    }];
    [ac addTextFieldWithConfigurationHandler:^(UITextField *tf) {
        tf.placeholder = @"Mã PIN 6 số trên Windows";
        tf.keyboardType = UIKeyboardTypeNumberPad;
        if (self.wifiPin.length > 0) tf.text = self.wifiPin;
    }];
    [ac addAction:[UIAlertAction actionWithTitle:@"Hủy" style:UIAlertActionStyleCancel handler:nil]];
    [ac addAction:[UIAlertAction actionWithTitle:@"Kết nối" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a) {
        NSString *rawHost = [ac.textFields[0].text stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]];
        if ([rawHost hasPrefix:@"http://"]) rawHost = [rawHost substringFromIndex:7];
        if ([rawHost hasPrefix:@"https://"]) rawHost = [rawHost substringFromIndex:8];
        NSRange slashR = [rawHost rangeOfString:@"/"];
        if (slashR.location != NSNotFound) rawHost = [rawHost substringToIndex:slashR.location];
        NSRange colonR = [rawHost rangeOfString:@":"];
        if (colonR.location != NSNotFound) rawHost = [rawHost substringToIndex:colonR.location];

        NSString *rawPin = [ac.textFields[1].text stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]];
        if (rawHost.length > 0) {
            [self connectToWifiHost:rawHost httpPort:httpPort videoPort:videoPort pin:rawPin];
        }
    }]];
    [self presentViewController:ac animated:YES completion:nil];
}

- (void)connectToWifiHost:(NSString *)host httpPort:(uint16_t)httpPort videoPort:(uint16_t)videoPort pin:(NSString *)pin {
    self.wifiHost = host;
    self.wifiHttpPort = (httpPort > 0) ? httpPort : 8585;
    self.wifiVideoPort = (videoPort > 0) ? videoPort : 8587;
    self.wifiPin = pin ?: @"";
    self.deckLoaded = NO;

    NSUserDefaults *ud = [NSUserDefaults standardUserDefaults];
    [ud setBool:YES forKey:@"prefer_wifi_mode"];
    [ud setObject:self.wifiHost forKey:@"wifi_host"];
    [ud setObject:self.wifiPin forKey:@"wifi_pin"];
    [ud setInteger:(NSInteger)self.wifiHttpPort forKey:@"wifi_http_port"];
    [ud setInteger:(NSInteger)self.wifiVideoPort forKey:@"wifi_vid_port"];

    self.dotView.backgroundColor = [UIColor colorWithRed:0.976 green:0.451 blue:0.086 alpha:1.0];
    self.statusLabel.textColor = [UIColor colorWithRed:0.976 green:0.451 blue:0.086 alpha:1.0];
    self.statusLabel.text = [NSString stringWithFormat:@"Đang kết nối Wi-Fi tới %@:%u...", self.wifiHost, self.wifiVideoPort];
    [self.videoBridge connectToWifiHost:self.wifiHost videoPort:self.wifiVideoPort pin:self.wifiPin];
}

- (void)promptManualWebUrl {
    UIAlertController *ac = [UIAlertController alertControllerWithTitle:@"Mở địa chỉ StreamDesk Web"
                                                                message:@"Nhập link LAN hoặc Cloudflare kèm mã PIN:"
                                                         preferredStyle:UIAlertControllerStyleAlert];
    [ac addTextFieldWithConfigurationHandler:^(UITextField *tf) {
        tf.placeholder = @"https://...trycloudflare.com/?pin=...";
        tf.keyboardType = UIKeyboardTypeURL;
        tf.autocorrectionType = UITextAutocorrectionTypeNo;
        tf.autocapitalizationType = UITextAutocapitalizationTypeNone;
        NSString *saved = [[NSUserDefaults standardUserDefaults] stringForKey:@"manual_url"];
        if (saved.length > 0) tf.text = saved;
    }];
    [ac addAction:[UIAlertAction actionWithTitle:@"Hủy" style:UIAlertActionStyleCancel handler:nil]];
    [ac addAction:[UIAlertAction actionWithTitle:@"Mở Web" style:UIAlertActionStyleDefault handler:^(UIAlertAction *a) {
        NSString *raw = [ac.textFields.firstObject.text stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]];
        if (raw.length == 0) return;
        if (![raw hasPrefix:@"http://"] && ![raw hasPrefix:@"https://"]) {
            raw = [@"http://" stringByAppendingString:raw];
        }
        [[NSUserDefaults standardUserDefaults] setObject:raw forKey:@"manual_url"];
        NSURL *u = [NSURL URLWithString:raw];
        if (u) {
            self.manualWebHost = u.host;
            self.inDeckMode = YES;
            self.videoContainer.hidden = YES;
            self.floatingBar.hidden = YES;
            self.showBarBtn.hidden = YES;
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
