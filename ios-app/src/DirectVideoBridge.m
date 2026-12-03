#import "DirectVideoBridge.h"
#include <arpa/inet.h>
#include <errno.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <pthread.h>
#include <string.h>
#include <sys/socket.h>
#include <unistd.h>

static const uint16_t kVideoListenPort = 8587;

static const uint8_t kPktConfig  = 1;
static const uint8_t kPktH264AU  = 2;
static const uint8_t kPktTouch   = 3;
static const uint8_t kPktPing    = 4;
static const uint8_t kPktPong    = 5;
static const uint8_t kPktPause   = 6;
static const uint8_t kPktResume  = 7;
static const uint8_t kPktSetMon  = 8;
static const uint8_t kPktMonInfo = 9;
static const uint8_t kPktReqIdr  = 10;

static const uint32_t kMaxVideoPacket = 4 * 1024 * 1024;
static const double   kMinIdrRequestIntervalSec = 1.5;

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

@implementation DirectVideoBridge {
    int _listenFd;
    int _activeFd;
    BOOL _running;
    dispatch_queue_t _writeQueue;
    NSLock *_lock;
    CMVideoFormatDescriptionRef _formatDesc;
    double _lastIdrReqSec;
    CMTime _lastPts;
}

- (instancetype)init {
    self = [super init];
    if (self) {
        _listenFd = -1;
        _activeFd = -1;
        _running = NO;
        _formatDesc = NULL;
        _lastIdrReqSec = -10.0;
        _lastPts = kCMTimeInvalid;
        _writeQueue = dispatch_queue_create("com.benwork.streamdesk.vidwrite", DISPATCH_QUEUE_SERIAL);
        _lock = [[NSLock alloc] init];
    }
    return self;
}

- (void)dealloc {
    if (_formatDesc != NULL) {
        CFRelease(_formatDesc);
        _formatDesc = NULL;
    }
}

- (BOOL)isConnected {
    [_lock lock];
    BOOL ok = (_activeFd >= 0);
    [_lock unlock];
    return ok;
}

- (void)start {
    [_lock lock];
    if (_running) {
        [_lock unlock];
        return;
    }
    _running = YES;
    [_lock unlock];

    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INTERACTIVE, 0), ^{
        pthread_set_qos_class_self_np(QOS_CLASS_USER_INTERACTIVE, 0);
        [self runAcceptLoop];
    });
}

- (void)stop {
    [_lock lock];
    _running = NO;
    int lfd = _listenFd; _listenFd = -1;
    int afd = _activeFd; _activeFd = -1;
    [_lock unlock];
    if (lfd >= 0) { shutdown(lfd, SHUT_RDWR); close(lfd); }
    if (afd >= 0) { shutdown(afd, SHUT_RDWR); close(afd); }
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
    double now = CMTimeGetSeconds(CMClockGetTime(CMClockGetHostTimeClock()));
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

- (void)runAcceptLoop {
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
        addr.sin_addr.s_addr = htonl(INADDR_ANY);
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

            setsockopt(cfd, IPPROTO_TCP, TCP_NODELAY, &one, sizeof(one));
            setsockopt(cfd, SOL_SOCKET, SO_NOSIGPIPE, &one, sizeof(one));
            int rcvBuf = 1024 * 1024;
            setsockopt(cfd, SOL_SOCKET, SO_RCVBUF, &rcvBuf, sizeof(rcvBuf));

            struct timeval tv;
            tv.tv_sec = 3;
            tv.tv_usec = 0;
            setsockopt(cfd, SOL_SOCKET, SO_RCVTIMEO, &tv, sizeof(tv));

            uint8_t magic[8];
            if (!vReadExact(cfd, magic, 8) || memcmp(magic, "SDVID01\n", 8) != 0) {
                close(cfd);
                continue;
            }
            if (!vWriteAll(cfd, (const uint8_t *)"SDVIDOK\n", 8)) {
                close(cfd);
                continue;
            }

            tv.tv_sec = 10;
            tv.tv_usec = 0;
            setsockopt(cfd, SOL_SOCKET, SO_RCVTIMEO, &tv, sizeof(tv));

            [_lock lock];
            int prev = _activeFd;
            _activeFd = cfd;
            _lastIdrReqSec = -10.0;
            [_lock unlock];
            if (prev >= 0) {
                shutdown(prev, SHUT_RDWR);
                close(prev);
            }

            _lastPts = kCMTimeInvalid;
            if (_formatDesc != NULL) {
                CFRelease(_formatDesc);
                _formatDesc = NULL;
            }
            [self.delegate directVideoWillStartSession];

            dispatch_async(dispatch_get_main_queue(), ^{
                [self.delegate directVideoDidConnect];
            });

            uint8_t *buf = (uint8_t *)malloc(kMaxVideoPacket);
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
                        if ((uint32_t)(8 + spsLen + ppsLen) <= plen) {
                            const uint8_t *ppsPtr = buf + 8 + spsLen;
                            const uint8_t *paramPtrs[2] = { spsPtr, ppsPtr };
                            size_t paramSizes[2] = { spsLen, ppsLen };
                            CMVideoFormatDescriptionRef newDesc = NULL;
                            OSStatus st = CMVideoFormatDescriptionCreateFromH264ParameterSets(
                                kCFAllocatorDefault, 2, paramPtrs, paramSizes, 4, &newDesc);
                            if (st == noErr && newDesc != NULL) {
                                if (_formatDesc != NULL) CFRelease(_formatDesc);
                                _formatDesc = newDesc;
                                [self.delegate directVideoDidReceiveConfigWidth:w
                                                                         height:h
                                                                     formatDesc:_formatDesc];
                            }
                        }
                    }
                } else if (kind == kPktH264AU && plen > 4 && _formatDesc != NULL) {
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
                            if (CMTIME_IS_VALID(_lastPts) && CMTimeCompare(pts, _lastPts) <= 0) {
                                CMTimeScale scale = (_lastPts.timescale > 0) ? _lastPts.timescale : 1000000000;
                                pts = CMTimeAdd(_lastPts, CMTimeMake(1000, scale));
                            }
                            _lastPts = pts;

                            CMSampleTimingInfo timing;
                            timing.duration = kCMTimeInvalid;
                            timing.presentationTimeStamp = pts;
                            timing.decodeTimeStamp = kCMTimeInvalid;

                            CMSampleBufferRef sb = NULL;
                            size_t sampleSize = plen;
                            OSStatus sst = CMSampleBufferCreateReady(
                                kCFAllocatorDefault,
                                blockBuf,
                                _formatDesc,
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
                }
            }
            free(buf);
            if (_formatDesc != NULL) {
                CFRelease(_formatDesc);
                _formatDesc = NULL;
            }

            [_lock lock];
            if (_activeFd == cfd) _activeFd = -1;
            [_lock unlock];
            shutdown(cfd, SHUT_RDWR);
            close(cfd);

            dispatch_async(dispatch_get_main_queue(), ^{
                [self.delegate directVideoDidDisconnect];
            });
        }

        [_lock lock];
        if (_listenFd == lfd) _listenFd = -1;
        [_lock unlock];
        close(lfd);
        if (_running) usleep(300000);
    }
}

@end
