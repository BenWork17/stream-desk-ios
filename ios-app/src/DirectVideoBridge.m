#import "DirectVideoBridge.h"
#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <ifaddrs.h>
#include <math.h>
#include <net/if.h>
#include <netdb.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <pthread.h>
#include <string.h>
#include <sys/select.h>
#include <sys/socket.h>
#include <unistd.h>

static const uint16_t kVideoListenPort    = 8587;
static const uint16_t kDefaultHttpPort    = 8585;
static const uint16_t kDiscoveryPort      = 8588;

// Exact binary packet opcodes matching D:\stream-desk-ios\src\usb_video.rs
static const uint8_t kPktConfig     = 1;
static const uint8_t kPktH264AU     = 2;
static const uint8_t kPktTouch      = 3;
static const uint8_t kPktPing       = 4;
static const uint8_t kPktPong       = 5;
static const uint8_t kPktPause      = 6;
static const uint8_t kPktResume     = 7;
static const uint8_t kPktSetMon     = 8;
static const uint8_t kPktMonInfo    = 9;
static const uint8_t kPktReqIdr     = 10;
static const uint8_t kPktClientCaps = 11;

static const uint32_t kMaxVideoPacket = 4 * 1024 * 1024;
static const double   kMinIdrRequestIntervalSec = 1.5;

@implementation SDDiscoveredHost
@end

static double hostMonotonicSeconds(void) {
    return CMTimeGetSeconds(CMClockGetTime(CMClockGetHostTimeClock()));
}

static BOOL avccBufferContainsIdr(const uint8_t *buf, uint32_t plen) {
    uint32_t pos = 0;
    while (pos + 4 <= plen) {
        uint32_t nalLen = ((uint32_t)buf[pos] << 24)
                        | ((uint32_t)buf[pos + 1] << 16)
                        | ((uint32_t)buf[pos + 2] << 8)
                        | ((uint32_t)buf[pos + 3]);
        pos += 4;
        if (nalLen == 0 || nalLen > plen - pos) {
            break;
        }
        uint8_t nalType = buf[pos] & 0x1F;
        if (nalType == 5) {
            return YES;
        }
        pos += nalLen;
    }
    return NO;
}

static BOOL vReadExact(int fd, uint8_t *buf, size_t len) {
    size_t got = 0;
    while (got < len) {
        ssize_t n = recv(fd, buf + got, len - got, 0);
        if (n < 0) {
            if (errno == EINTR) continue;
            return NO;
        }
        if (n == 0) return NO;
        got += (size_t)n;
    }
    return YES;
}

static BOOL vWriteAll(int fd, const uint8_t *buf, size_t len) {
    size_t sent = 0;
    while (sent < len) {
        ssize_t n = send(fd, buf + sent, len - sent, 0);
        if (n < 0) {
            if (errno == EINTR) continue;
            return NO;
        }
        if (n == 0) return NO;
        sent += (size_t)n;
    }
    return YES;
}

static void configureVideoSocket(int fd, int rcvTimeoutSec) {
    int one = 1;
    setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &one, sizeof(one));
    setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, &one, sizeof(one));
    int rcvBuf = 1024 * 1024;
    setsockopt(fd, SOL_SOCKET, SO_RCVBUF, &rcvBuf, sizeof(rcvBuf));
    int sndBuf = 256 * 1024;
    setsockopt(fd, SOL_SOCKET, SO_SNDBUF, &sndBuf, sizeof(sndBuf));
    struct timeval tv;
    tv.tv_sec = rcvTimeoutSec;
    tv.tv_usec = 0;
    setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &tv, sizeof(tv));
}

static int connectOutboundSocket(const char *host, uint16_t port, int timeoutMs) {
    char portStr[16];
    snprintf(portStr, sizeof(portStr), "%u", (unsigned)port);

    struct addrinfo hints;
    memset(&hints, 0, sizeof(hints));
    hints.ai_family = AF_UNSPEC;
    hints.ai_socktype = SOCK_STREAM;

    struct addrinfo *res = NULL;
    if (getaddrinfo(host, portStr, &hints, &res) != 0 || res == NULL) {
        return -1;
    }

    int connectedFd = -1;
    for (struct addrinfo *p = res; p != NULL; p = p->ai_next) {
        int fd = socket(p->ai_family, p->ai_socktype, p->ai_protocol);
        if (fd < 0) continue;

        int one = 1;
        setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, &one, sizeof(one));

        int flags = fcntl(fd, F_GETFL, 0);
        if (flags >= 0) {
            fcntl(fd, F_SETFL, flags | O_NONBLOCK);
        }

        int rc = connect(fd, p->ai_addr, p->ai_addrlen);
        BOOL ok = NO;
        if (rc == 0) {
            ok = YES;
        } else if (errno == EINPROGRESS) {
            fd_set wfds;
            FD_ZERO(&wfds);
            FD_SET(fd, &wfds);
            struct timeval tv;
            tv.tv_sec = timeoutMs / 1000;
            tv.tv_usec = (timeoutMs % 1000) * 1000;
            int sel = select(fd + 1, NULL, &wfds, NULL, &tv);
            if (sel > 0) {
                int soErr = 0;
                socklen_t errLen = sizeof(soErr);
                if (getsockopt(fd, SOL_SOCKET, SO_ERROR, &soErr, &errLen) == 0 && soErr == 0) {
                    ok = YES;
                }
            }
        }

        if (ok) {
            if (flags >= 0) {
                fcntl(fd, F_SETFL, flags & ~O_NONBLOCK);
            }
            connectedFd = fd;
            break;
        }
        close(fd);
    }

    freeaddrinfo(res);
    return connectedFd;
}

@implementation DirectVideoBridge {
    int _listenFd;
    int _activeFd;
    BOOL _running;
    BOOL _isUsbSession;
    NSString *_activeHostLabel;

    // Outbound Wi-Fi SDVID02 configuration
    BOOL _wifiDesired;
    BOOL _wifiAuthHalted;
    uint32_t _wifiConfigGen;
    NSString *_wifiHost;
    uint16_t _wifiPort;
    NSString *_wifiPin;

    dispatch_queue_t _writeQueue;
    NSLock *_lock;
    double _lastIdrReqSec;
    double _lastPingSentSec;
}

- (instancetype)init {
    self = [super init];
    if (self) {
        _listenFd = -1;
        _activeFd = -1;
        _running = NO;
        _isUsbSession = NO;
        _activeHostLabel = nil;
        _wifiDesired = NO;
        _wifiAuthHalted = NO;
        _wifiConfigGen = 0;
        _wifiHost = nil;
        _wifiPort = kVideoListenPort;
        _wifiPin = @"";
        _lastIdrReqSec = -10.0;
        _lastPingSentSec = 0.0;
        _writeQueue = dispatch_queue_create("com.benwork.streamdesk.vidwrite", DISPATCH_QUEUE_SERIAL);
        _lock = [[NSLock alloc] init];
    }
    return self;
}

- (BOOL)isConnected {
    [_lock lock];
    BOOL ok = (_activeFd >= 0);
    [_lock unlock];
    return ok;
}

- (BOOL)isUsbSession {
    [_lock lock];
    BOOL u = (_activeFd >= 0 && _isUsbSession);
    [_lock unlock];
    return u;
}

- (NSString *)activeHostLabel {
    [_lock lock];
    NSString *lbl = [_activeHostLabel copy];
    [_lock unlock];
    return lbl;
}

- (void)start {
    [_lock lock];
    if (_running) {
        [_lock unlock];
        return;
    }
    _running = YES;
    [_lock unlock];

    // Passive USB usbmuxd accept loop (always active so plugging cable auto-upgrades!)
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INTERACTIVE, 0), ^{
        pthread_set_qos_class_self_np(QOS_CLASS_USER_INTERACTIVE, 0);
        [self runUsbAcceptLoop];
    });

    // Outbound Wi-Fi SDVID02 connector loop (activates when user selects a LAN host)
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INTERACTIVE, 0), ^{
        pthread_set_qos_class_self_np(QOS_CLASS_USER_INTERACTIVE, 0);
        [self runWifiConnectLoop];
    });
}

- (void)stop {
    [_lock lock];
    _running = NO;
    _wifiDesired = NO;
    int lfd = _listenFd; _listenFd = -1;
    int afd = _activeFd; _activeFd = -1;
    [_lock unlock];
    if (lfd >= 0) { shutdown(lfd, SHUT_RDWR); close(lfd); }
    if (afd >= 0) { shutdown(afd, SHUT_RDWR); }
}

- (void)connectToWifiHost:(NSString *)host videoPort:(uint16_t)videoPort pin:(NSString *)pin {
    NSString *cleanHost = [host stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]];
    if (cleanHost.length == 0) return;
    NSString *cleanPin = pin ? [pin stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]] : @"";

    int oldWifiFd = -1;
    [_lock lock];
    _wifiHost = [cleanHost copy];
    _wifiPort = (videoPort > 0) ? videoPort : kVideoListenPort;
    _wifiPin = [cleanPin copy];
    _wifiDesired = YES;
    _wifiAuthHalted = NO;
    _wifiConfigGen++;
    if (_activeFd >= 0 && !_isUsbSession) {
        oldWifiFd = _activeFd;
    }
    [_lock unlock];

    if (oldWifiFd >= 0) {
        shutdown(oldWifiFd, SHUT_RDWR);
    }
}

- (void)disconnectWifiAndPreferUsb {
    int oldWifiFd = -1;
    [_lock lock];
    _wifiDesired = NO;
    _wifiAuthHalted = NO;
    _wifiConfigGen++;
    if (_activeFd >= 0 && !_isUsbSession) {
        oldWifiFd = _activeFd;
    }
    [_lock unlock];

    if (oldWifiFd >= 0) {
        shutdown(oldWifiFd, SHUT_RDWR);
    }
}

- (void)sendPacketKind:(uint8_t)kind bytes:(const void *)bytes length:(uint32_t)len {
    NSMutableData *pkt = [NSMutableData dataWithLength:5 + len];
    uint8_t *dst = (uint8_t *)pkt.mutableBytes;
    dst[0] = kind;
    dst[1] = (uint8_t)(len & 0xFF);
    dst[2] = (uint8_t)((len >> 8) & 0xFF);
    dst[3] = (uint8_t)((len >> 16) & 0xFF);
    dst[4] = (uint8_t)((len >> 24) & 0xFF);
    if (len > 0 && bytes != NULL) {
        memcpy(dst + 5, bytes, len);
    }

    dispatch_async(_writeQueue, ^{
        [self->_lock lock];
        int fd = self->_activeFd;
        [self->_lock unlock];
        if (fd < 0) return;
        if (!vWriteAll(fd, (const uint8_t *)pkt.bytes, pkt.length)) {
            shutdown(fd, SHUT_RDWR);
        }
    });
}

- (void)sendTouchPayload:(NSDictionary *)payload {
    if (!payload) return;
    NSData *json = [NSJSONSerialization dataWithJSONObject:payload options:0 error:nil];
    if (json && json.length > 0) {
        [self sendPacketKind:kPktTouch bytes:json.bytes length:(uint32_t)json.length];
    }
}

- (void)sendPaused:(BOOL)paused {
    [self sendPacketKind:(paused ? kPktPause : kPktResume) bytes:NULL length:0];
}

- (void)sendSwitchMonitor:(uint8_t)monitorIndex {
    [self sendPacketKind:kPktSetMon bytes:&monitorIndex length:1];
}

- (void)requestIdrFrame {
    double now = hostMonotonicSeconds();
    BOOL shouldSend = NO;
    [_lock lock];
    if (_activeFd >= 0 && (now - _lastIdrReqSec) >= kMinIdrRequestIntervalSec) {
        _lastIdrReqSec = now;
        shouldSend = YES;
    }
    [_lock unlock];
    if (shouldSend) {
        [self sendPacketKind:kPktReqIdr bytes:NULL length:0];
    }
}

- (void)sendClientCapsWidth:(NSInteger)width
                     height:(NSInteger)height
                         hz:(NSInteger)hz
                    profile:(NSString *)profile
                 deviceName:(NSString *)deviceName {
    BOOL isUsb = self.isUsbSession;
    NSDictionary *caps = @{
        @"w": @(width),
        @"h": @(height),
        @"hz": @(hz),
        @"platform": @"ios",
        @"transport": isUsb ? @"usb" : @"wifi",
        @"profile": profile.length > 0 ? profile : @"ultra_60",
        @"name": deviceName.length > 0 ? deviceName : @"iOS",
    };
    NSData *json = [NSJSONSerialization dataWithJSONObject:caps options:0 error:nil];
    if (json && json.length > 0) {
        [self sendPacketKind:kPktClientCaps bytes:json.bytes length:(uint32_t)json.length];
    }
}

#pragma mark - Shared Binary SDVID Session Loop (USB & Wi-Fi)

- (void)runSessionOnSocket:(int)cfd isUsb:(BOOL)isUsb hostLabel:(NSString *)hostLabel {
    configureVideoSocket(cfd, 10);

    [_lock lock];
    int prev = _activeFd;
    _activeFd = cfd;
    _isUsbSession = isUsb;
    _activeHostLabel = [hostLabel copy];
    _lastIdrReqSec = -10.0;
    _lastPingSentSec = 0.0;
    [_lock unlock];

    // Signal any replaced session (e.g. Wi-Fi replaced by USB) to wake & close its own fd safely
    if (prev >= 0 && prev != cfd) {
        shutdown(prev, SHUT_RDWR);
    }

    [self.delegate directVideoWillStartSession];

    NSString *lblCopy = [hostLabel copy];
    dispatch_async(dispatch_get_main_queue(), ^{
        [self.delegate directVideoDidConnectViaUsb:isUsb hostLabel:lblCopy];
    });

    uint8_t *buf = (uint8_t *)malloc(kMaxVideoPacket);
    if (buf == NULL) {
        [_lock lock];
        if (_activeFd == cfd) _activeFd = -1;
        [_lock unlock];
        shutdown(cfd, SHUT_RDWR);
        dispatch_sync(_writeQueue, ^{
            close(cfd);
        });
        return;
    }

    CMVideoFormatDescriptionRef formatDesc = NULL;
    CMTime lastPts = kCMTimeInvalid;
    double nextPingSec = hostMonotonicSeconds() + 2.5;
    uint8_t hdr[5];

    while (_running) {
        if (!vReadExact(cfd, hdr, 5)) break;
        uint8_t kind = hdr[0];
        uint32_t plen = (uint32_t)hdr[1]
            | ((uint32_t)hdr[2] << 8)
            | ((uint32_t)hdr[3] << 16)
            | ((uint32_t)hdr[4] << 24);
        if (plen > kMaxVideoPacket) break;
        if (plen > 0 && !vReadExact(cfd, buf, plen)) break;

        if (kind == kPktConfig && plen >= 8) {
            uint16_t w = (uint16_t)(buf[0] | (buf[1] << 8));
            uint16_t h = (uint16_t)(buf[2] | (buf[3] << 8));
            uint16_t spsLen = (uint16_t)(buf[4] | (buf[5] << 8));
            if ((uint32_t)(6 + spsLen + 2) <= plen) {
                const uint8_t *spsPtr = buf + 6;
                uint16_t ppsLen = (uint16_t)(buf[6 + spsLen] | (buf[7 + spsLen] << 8));
                if ((uint32_t)(8 + spsLen + ppsLen) <= plen && spsLen > 0 && ppsLen > 0) {
                    const uint8_t *ppsPtr = buf + 8 + spsLen;
                    const uint8_t *paramPtrs[2] = { spsPtr, ppsPtr };
                    size_t paramSizes[2] = { spsLen, ppsLen };
                    CMVideoFormatDescriptionRef newDesc = NULL;
                    OSStatus st = CMVideoFormatDescriptionCreateFromH264ParameterSets(
                        kCFAllocatorDefault, 2, paramPtrs, paramSizes, 4, &newDesc);
                    if (st == noErr && newDesc != NULL) {
                        if (formatDesc != NULL) CFRelease(formatDesc);
                        formatDesc = newDesc;
                        [self.delegate directVideoDidReceiveConfigWidth:w
                                                                 height:h
                                                             formatDesc:formatDesc];
                    }
                }
            }
        } else if (kind == kPktH264AU && plen > 4 && formatDesc != NULL) {
            BOOL isIdr = avccBufferContainsIdr(buf, plen);
            void *mem = malloc(plen);
            if (mem != NULL) {
                memcpy(mem, buf, plen);
                CMBlockBufferRef blockBuf = NULL;
                OSStatus bst = CMBlockBufferCreateWithMemoryBlock(
                    kCFAllocatorDefault,
                    mem,
                    plen,
                    kCFAllocatorMalloc,
                    NULL,
                    0,
                    plen,
                    0,
                    &blockBuf);
                if (bst == kCMBlockBufferNoErr && blockBuf != NULL) {
                    CMTime pts = CMClockGetTime(CMClockGetHostTimeClock());
                    if (CMTIME_IS_VALID(lastPts) && CMTimeCompare(pts, lastPts) <= 0) {
                        CMTimeScale scale = (lastPts.timescale > 0) ? lastPts.timescale : 1000000000;
                        pts = CMTimeAdd(lastPts, CMTimeMake(1000, scale));
                    }
                    lastPts = pts;

                    CMSampleTimingInfo timing;
                    timing.duration = kCMTimeInvalid;
                    timing.presentationTimeStamp = pts;
                    timing.decodeTimeStamp = kCMTimeInvalid;

                    CMSampleBufferRef sb = NULL;
                    size_t sampleSize = plen;
                    OSStatus sst = CMSampleBufferCreateReady(
                        kCFAllocatorDefault,
                        blockBuf,
                        formatDesc,
                        1,
                        1,
                        &timing,
                        1,
                        &sampleSize,
                        &sb);
                    if (sst == noErr && sb != NULL) {
                        CFArrayRef attachments = CMSampleBufferGetSampleAttachmentsArray(sb, true);
                        if (attachments != NULL && CFArrayGetCount(attachments) > 0) {
                            CFMutableDictionaryRef dict = (CFMutableDictionaryRef)CFArrayGetValueAtIndex(attachments, 0);
                            CFDictionarySetValue(dict, kCMSampleAttachmentKey_DisplayImmediately, kCFBooleanTrue);
                            if (!isIdr) {
                                CFDictionarySetValue(dict, kCMSampleAttachmentKey_NotSync, kCFBooleanTrue);
                            }
                        }
                        [self.delegate directVideoDidReceiveSampleBuffer:sb isIdr:isIdr];
                        CFRelease(sb);
                    }
                    CFRelease(blockBuf);
                } else {
                    free(mem);
                }
            }
        } else if (kind == kPktMonInfo && plen > 0) {
            NSData *jdata = [NSData dataWithBytes:buf length:plen];
            NSDictionary *dict = [NSJSONSerialization JSONObjectWithData:jdata options:0 error:nil];
            if ([dict isKindOfClass:[NSDictionary class]]) {
                NSInteger cnt = [dict[@"count"] integerValue];
                NSInteger act = [dict[@"monitor"] integerValue];
                dispatch_async(dispatch_get_main_queue(), ^{
                    [self.delegate directVideoDidReceiveMonitorCount:cnt activeIndex:act];
                });
            }
        } else if (kind == kPktPing) {
            [self sendPacketKind:kPktPong bytes:NULL length:0];
            double now = hostMonotonicSeconds();
            if (now >= nextPingSec) {
                nextPingSec = now + 2.5;
                [_lock lock];
                _lastPingSentSec = now;
                [_lock unlock];
                [self sendPacketKind:kPktPing bytes:NULL length:0];
            }
        } else if (kind == kPktPong) {
            double now = hostMonotonicSeconds();
            [_lock lock];
            double sent = _lastPingSentSec;
            [_lock unlock];
            if (sent > 0.0) {
                NSInteger rttMs = (NSInteger)llround((now - sent) * 1000.0);
                if (rttMs >= 0 && rttMs < 10000) {
                    dispatch_async(dispatch_get_main_queue(), ^{
                        [self.delegate directVideoDidMeasureRttMs:rttMs];
                    });
                }
            }
        }
    }

    free(buf);
    if (formatDesc != NULL) {
        CFRelease(formatDesc);
    }

    BOOL wasStillActive = NO;
    [_lock lock];
    if (_activeFd == cfd) {
        _activeFd = -1;
        _isUsbSession = NO;
        _activeHostLabel = nil;
        wasStillActive = YES;
    }
    [_lock unlock];

    shutdown(cfd, SHUT_RDWR);
    dispatch_sync(_writeQueue, ^{
        close(cfd);
    });

    if (wasStillActive) {
        dispatch_async(dispatch_get_main_queue(), ^{
            [self.delegate directVideoDidDisconnect];
        });
    }
}

#pragma mark - Passive USB usbmuxd Accept Loop (Port 8587)

- (void)runUsbAcceptLoop {
    while (_running) {
        int lfd = socket(AF_INET, SOCK_STREAM, 0);
        if (lfd < 0) { usleep(400000); continue; }
        int one = 1;
        setsockopt(lfd, SOL_SOCKET, SO_REUSEADDR, &one, sizeof(one));
        setsockopt(lfd, SOL_SOCKET, SO_NOSIGPIPE, &one, sizeof(one));

        struct sockaddr_in addr;
        memset(&addr, 0, sizeof(addr));
        addr.sin_family = AF_INET;
        addr.sin_port = htons(kVideoListenPort);
        // Bind strictly to loopback: Apple usbmuxd forwards USB connections to 127.0.0.1.
        addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
        if (bind(lfd, (struct sockaddr *)&addr, sizeof(addr)) < 0 || listen(lfd, 4) < 0) {
            close(lfd);
            usleep(400000);
            continue;
        }
        [_lock lock];
        _listenFd = lfd;
        [_lock unlock];

        while (_running) {
            struct sockaddr_in cli;
            socklen_t clen = sizeof(cli);
            int cfd = accept(lfd, (struct sockaddr *)&cli, &clen);
            if (cfd < 0) {
                if (errno == EINTR) continue;
                break;
            }
            if (ntohl(cli.sin_addr.s_addr) != INADDR_LOOPBACK) {
                close(cfd);
                continue;
            }

            configureVideoSocket(cfd, 3);

            uint8_t magic[8];
            if (!vReadExact(cfd, magic, 8) || memcmp(magic, "SDVID01\n", 8) != 0) {
                close(cfd);
                continue;
            }
            if (!vWriteAll(cfd, (const uint8_t *)"SDVIDOK\n", 8)) {
                close(cfd);
                continue;
            }

            [self runSessionOnSocket:cfd isUsb:YES hostLabel:@"USB"];
        }

        [_lock lock];
        if (_listenFd == lfd) _listenFd = -1;
        [_lock unlock];
        close(lfd);
        if (_running) usleep(300000);
    }
}

#pragma mark - Outbound Wi-Fi SDVID02 Connector Loop

- (void)runWifiConnectLoop {
    useconds_t backoffUs = 500000;
    uint32_t lastGen = 0;

    while (_running) {
        BOOL desired = NO;
        BOOL halted = NO;
        BOOL usbConnected = NO;
        uint32_t gen = 0;
        NSString *host = nil;
        uint16_t port = kVideoListenPort;
        NSString *pin = nil;

        [_lock lock];
        desired = _wifiDesired;
        halted = _wifiAuthHalted;
        usbConnected = (_activeFd >= 0 && _isUsbSession);
        gen = _wifiConfigGen;
        host = [_wifiHost copy];
        port = _wifiPort;
        pin = [_wifiPin copy];
        [_lock unlock];

        if (gen != lastGen) {
            lastGen = gen;
            backoffUs = 500000;
        }

        if (!desired || halted || usbConnected || host.length == 0) {
            usleep(250000);
            continue;
        }

        int cfd = connectOutboundSocket(host.UTF8String, port, 2500);
        if (cfd >= 0) {
            configureVideoSocket(cfd, 3);
            BOOL isLoopback = [host isEqualToString:@"127.0.0.1"] || [host isEqualToString:@"localhost"];
            BOOL hsSent = NO;
            if (isLoopback) {
                hsSent = vWriteAll(cfd, (const uint8_t *)"SDVID01\n", 8);
            } else {
                NSData *pinData = [pin dataUsingEncoding:NSUTF8StringEncoding];
                uint8_t pinLen = (uint8_t)MIN(pinData.length, (NSUInteger)64);
                uint8_t hs[8 + 1 + 64];
                memcpy(hs, "SDVID02\n", 8);
                hs[8] = pinLen;
                if (pinLen > 0) {
                    memcpy(hs + 9, pinData.bytes, pinLen);
                }
                hsSent = vWriteAll(cfd, hs, (size_t)(9 + pinLen));
            }

            uint8_t ack[8];
            if (hsSent && vReadExact(cfd, ack, 8)) {
                if (memcmp(ack, "SDVIDOK\n", 8) == 0) {
                    // Double-check USB didn't connect while we were handshaking
                    [_lock lock];
                    BOOL usbNow = (_activeFd >= 0 && _isUsbSession);
                    [_lock unlock];
                    if (usbNow) {
                        close(cfd);
                    } else {
                        backoffUs = 500000;
                        [self runSessionOnSocket:cfd isUsb:NO hostLabel:host];
                    }
                    continue;
                } else if (memcmp(ack, "SDVIDNO\n", 8) == 0) {
                    close(cfd);
                    [_lock lock];
                    _wifiAuthHalted = YES;
                    [_lock unlock];
                    dispatch_async(dispatch_get_main_queue(), ^{
                        [self.delegate directVideoDidFailAuthWithMessage:@"Sai mã PIN 6 số. Vui lòng kiểm tra mã PIN trên Windows."];
                    });
                    continue;
                }
            }
            close(cfd);
        }

        if (_running) {
            usleep(backoffUs);
            backoffUs = (useconds_t)MIN((uint64_t)backoffUs * 3 / 2, (uint64_t)2000000);
        }
    }
}

#pragma mark - UDP 8588 LAN Host Auto-Discovery

+ (void)discoverLanHostsWithTimeoutMs:(int)timeoutMs
                           completion:(void (^)(NSArray<SDDiscoveredHost *> *hosts))completion {
    dispatch_async(dispatch_get_global_queue(DISPATCH_QUEUE_PRIORITY_DEFAULT, 0), ^{
        NSMutableDictionary<NSString *, SDDiscoveredHost *> *found = [NSMutableDictionary dictionary];

        int sock = socket(AF_INET, SOCK_DGRAM, 0);
        if (sock >= 0) {
            int one = 1;
            setsockopt(sock, SOL_SOCKET, SO_BROADCAST, &one, sizeof(one));
            setsockopt(sock, SOL_SOCKET, SO_NOSIGPIPE, &one, sizeof(one));

            const char *probe = "STREAMDESK_DISCOVER";
            size_t probeLen = strlen(probe);

            // 1. Global limited broadcast 255.255.255.255:8588
            struct sockaddr_in bcast;
            memset(&bcast, 0, sizeof(bcast));
            bcast.sin_family = AF_INET;
            bcast.sin_port = htons(kDiscoveryPort);
            bcast.sin_addr.s_addr = htonl(INADDR_BROADCAST);
            sendto(sock, probe, probeLen, 0, (struct sockaddr *)&bcast, sizeof(bcast));

            // 2. Per-interface directed IPv4 subnet broadcasts
            struct ifaddrs *ifas = NULL;
            if (getifaddrs(&ifas) == 0 && ifas != NULL) {
                for (struct ifaddrs *ifa = ifas; ifa != NULL; ifa = ifa->ifa_next) {
                    if (ifa->ifa_addr == NULL || ifa->ifa_addr->sa_family != AF_INET) continue;
                    if ((ifa->ifa_flags & IFF_UP) == 0 || (ifa->ifa_flags & IFF_LOOPBACK) != 0) continue;
                    if ((ifa->ifa_flags & IFF_BROADCAST) != 0 && ifa->ifa_dstaddr != NULL) {
                        struct sockaddr_in dst = *(struct sockaddr_in *)ifa->ifa_dstaddr;
                        dst.sin_port = htons(kDiscoveryPort);
                        sendto(sock, probe, probeLen, 0, (struct sockaddr *)&dst, sizeof(dst));
                    }
                }
                freeifaddrs(ifas);
            }

            double deadline = hostMonotonicSeconds() + (double)MAX(timeoutMs, 300) / 1000.0;
            uint8_t rxBuf[2048];
            while (YES) {
                double rem = deadline - hostMonotonicSeconds();
                if (rem <= 0.0) break;

                fd_set rfds;
                FD_ZERO(&rfds);
                FD_SET(sock, &rfds);
                struct timeval tv;
                tv.tv_sec = (long)rem;
                tv.tv_usec = (suseconds_t)((rem - (double)tv.tv_sec) * 1000000.0);
                if (tv.tv_sec == 0 && tv.tv_usec < 50000) tv.tv_usec = 50000;

                int sel = select(sock + 1, &rfds, NULL, NULL, &tv);
                if (sel <= 0) break;

                struct sockaddr_in from;
                socklen_t fromLen = sizeof(from);
                ssize_t n = recvfrom(sock, rxBuf, sizeof(rxBuf) - 1, 0, (struct sockaddr *)&from, &fromLen);
                if (n <= 0) continue;
                rxBuf[n] = 0;

                NSData *data = [NSData dataWithBytes:rxBuf length:(NSUInteger)n];
                NSDictionary *dict = [NSJSONSerialization JSONObjectWithData:data options:0 error:nil];
                if (![dict isKindOfClass:[NSDictionary class]]) continue;

                char ipStr[INET_ADDRSTRLEN];
                const char *fromIpC = inet_ntop(AF_INET, &from.sin_addr, ipStr, sizeof(ipStr));
                NSString *senderIp = fromIpC ? [NSString stringWithUTF8String:fromIpC] : @"";
                NSString *ip = [dict[@"ip"] isKindOfClass:[NSString class]] ? dict[@"ip"] : @"";
                if (ip.length == 0) ip = senderIp;
                if (ip.length == 0) continue;

                NSString *name = [dict[@"hostname"] isKindOfClass:[NSString class]] ? dict[@"hostname"] : nil;
                if (name.length == 0 && [dict[@"name"] isKindOfClass:[NSString class]]) name = dict[@"name"];
                if (name.length == 0) name = ip;

                NSInteger hp = [dict[@"http_port"] integerValue];
                NSInteger vp = [dict[@"vid_port"] integerValue];
                NSString *ver = [dict[@"version"] isKindOfClass:[NSString class]] ? dict[@"version"] : @"";

                SDDiscoveredHost *h = [[SDDiscoveredHost alloc] init];
                h.name = name;
                h.ip = ip;
                h.httpPort = (hp > 0 && hp <= 65535) ? (uint16_t)hp : kDefaultHttpPort;
                h.videoPort = (vp > 0 && vp <= 65535) ? (uint16_t)vp : kVideoListenPort;
                h.version = ver;
                found[ip] = h;
            }
            close(sock);
        }

        NSArray<SDDiscoveredHost *> *result = [[found allValues] sortedArrayUsingComparator:^NSComparisonResult(SDDiscoveredHost *a, SDDiscoveredHost *b) {
            return [a.name localizedCaseInsensitiveCompare:b.name];
        }];
        dispatch_async(dispatch_get_main_queue(), ^{
            if (completion) completion(result);
        });
    });
}

@end
