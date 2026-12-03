#import <Foundation/Foundation.h>
#import <CoreMedia/CoreMedia.h>

NS_ASSUME_NONNULL_BEGIN

@interface SDDiscoveredHost : NSObject
@property (nonatomic, copy) NSString *name;
@property (nonatomic, copy) NSString *ip;
@property (nonatomic, assign) uint16_t httpPort;
@property (nonatomic, assign) uint16_t videoPort;
@property (nonatomic, copy) NSString *version;
@end

@protocol DirectVideoBridgeDelegate <NSObject>
- (void)directVideoWillStartSession;
- (void)directVideoDidConnectViaUsb:(BOOL)isUsb hostLabel:(NSString *)hostLabel;
- (void)directVideoDidDisconnect;
- (void)directVideoDidFailAuthWithMessage:(NSString *)message;
- (void)directVideoDidReceiveConfigWidth:(uint16_t)width
                                  height:(uint16_t)height
                              formatDesc:(CMVideoFormatDescriptionRef)formatDesc;
- (void)directVideoDidReceiveSampleBuffer:(CMSampleBufferRef)sampleBuffer isIdr:(BOOL)isIdr;
- (void)directVideoDidReceiveMonitorCount:(NSInteger)count activeIndex:(NSInteger)activeIndex;
- (void)directVideoDidMeasureRttMs:(NSInteger)rttMs;
@end

@interface DirectVideoBridge : NSObject
@property (nonatomic, weak, nullable) id<DirectVideoBridgeDelegate> delegate;
@property (nonatomic, assign, readonly) BOOL isConnected;
@property (nonatomic, assign, readonly) BOOL isUsbSession;
@property (nonatomic, copy, readonly, nullable) NSString *activeHostLabel;

- (void)start;
- (void)stop;
- (void)connectToWifiHost:(NSString *)host videoPort:(uint16_t)videoPort pin:(NSString *)pin;
- (void)disconnectWifiAndPreferUsb;

- (void)sendTouchPayload:(NSDictionary *)payload;
- (void)sendPaused:(BOOL)paused;
- (void)sendSwitchMonitor:(uint8_t)monitorIndex;
- (void)requestIdrFrame;
- (void)sendClientCapsWidth:(NSInteger)width
                     height:(NSInteger)height
                         hz:(NSInteger)hz
                    profile:(NSString *)profile
                 deviceName:(NSString *)deviceName;

+ (void)discoverLanHostsWithTimeoutMs:(int)timeoutMs
                           completion:(void (^)(NSArray<SDDiscoveredHost *> *hosts))completion;
@end

NS_ASSUME_NONNULL_END
