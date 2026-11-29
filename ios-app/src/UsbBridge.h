#import <Foundation/Foundation.h>

@protocol UsbBridgeDelegate <NSObject>
- (void)usbBridgeDidConnect;
- (void)usbBridgeDidDisconnect;
@end

@interface UsbBridge : NSObject
@property (nonatomic, weak) id<UsbBridgeDelegate> delegate;
@property (nonatomic, assign, readonly) BOOL isConnected;
- (void)start;
- (void)stop;
@end
