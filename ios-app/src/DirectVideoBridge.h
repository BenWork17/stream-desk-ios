#import <Foundation/Foundation.h>
#import <CoreMedia/CoreMedia.h>

@protocol DirectVideoBridgeDelegate <NSObject>
- (void)directVideoWillStartSession;
- (void)directVideoDidConnect;
- (void)directVideoDidDisconnect;
- (void)directVideoDidReceiveConfigWidth:(uint16_t)width
                                  height:(uint16_t)height
                              formatDesc:(CMVideoFormatDescriptionRef)formatDesc;
- (void)directVideoDidReceiveSampleBuffer:(CMSampleBufferRef)sampleBuffer isIdr:(BOOL)isIdr;
- (void)directVideoDidReceiveMonitorCount:(NSInteger)count activeIndex:(NSInteger)activeIndex;
@end

@interface DirectVideoBridge : NSObject
@property (nonatomic, weak) id<DirectVideoBridgeDelegate> delegate;
@property (nonatomic, assign, readonly) BOOL isConnected;
- (void)start;
- (void)stop;
- (void)sendTouchPayload:(NSDictionary *)payload;
- (void)sendPaused:(BOOL)paused;
- (void)sendSwitchMonitor:(uint8_t)monitorIndex;
- (void)requestIdrFrame;
@end
