#import "UsbBridge.h"
#include <arpa/inet.h>
#include <errno.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <stdatomic.h>
#include <string.h>
#include <sys/socket.h>
#include <unistd.h>

static const uint16_t kUsbListenPort = 8586;
static const uint16_t kLocalProxyPort = 8585;

static const uint8_t kFrameOpen  = 1;
static const uint8_t kFrameData  = 2;
static const uint8_t kFrameClose = 3;
static const uint8_t kFramePing  = 4;
static const uint8_t kFramePong  = 5;
static const uint32_t kMaxPayload = 256 * 1024;

static void configureSocket(int fd) {
    int one = 1;
    setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &one, sizeof(one));
    setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, &one, sizeof(one));
}

static BOOL readExact(int fd, uint8_t *buf, size_t len) {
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

static BOOL writeAll(int fd, const uint8_t *buf, size_t len) {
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

static int createListeningSocket(const char *bindIp, uint16_t port, int backlog) {
    int fd = socket(AF_INET, SOCK_STREAM, 0);
    if (fd < 0) return -1;
    int one = 1;
    setsockopt(fd, SOL_SOCKET, SO_REUSEADDR, &one, sizeof(one));
    setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, &one, sizeof(one));

    struct sockaddr_in addr;
    memset(&addr, 0, sizeof(addr));
    addr.sin_family = AF_INET;
    addr.sin_port = htons(port);
    if (bindIp == NULL) {
        addr.sin_addr.s_addr = htonl(INADDR_ANY);
    } else {
        inet_pton(AF_INET, bindIp, &addr.sin_addr);
    }
    if (bind(fd, (struct sockaddr *)&addr, sizeof(addr)) < 0) {
        close(fd);
        return -1;
    }
    if (listen(fd, backlog) < 0) {
        close(fd);
        return -1;
    }
    return fd;
}

@implementation UsbBridge {
    int _usbListenFd;
    int _proxyListenFd;
    int _activeUsbFd;
    BOOL _running;
    _Atomic uint32_t _nextStreamId;
    dispatch_queue_t _usbWriteQueue;
    NSLock *_lock;
    NSMutableDictionary<NSNumber *, NSNumber *> *_streams;
}

- (instancetype)init {
    self = [super init];
    if (self) {
        _usbListenFd = -1;
        _proxyListenFd = -1;
        _activeUsbFd = -1;
        _running = NO;
        atomic_init(&_nextStreamId, 1);
        _usbWriteQueue = dispatch_queue_create("com.benwork.streamdesk.usbwrite", DISPATCH_QUEUE_SERIAL);
        _lock = [[NSLock alloc] init];
        _streams = [[NSMutableDictionary alloc] init];
    }
    return self;
}

- (BOOL)isConnected {
    [_lock lock];
    BOOL ok = (_activeUsbFd >= 0);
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

    dispatch_async(dispatch_get_global_queue(DISPATCH_QUEUE_PRIORITY_HIGH, 0), ^{
        [self runUsbAcceptLoop];
    });
    dispatch_async(dispatch_get_global_queue(DISPATCH_QUEUE_PRIORITY_HIGH, 0), ^{
        [self runProxyAcceptLoop];
    });
}

- (void)stop {
    [_lock lock];
    _running = NO;
    int uL = _usbListenFd; _usbListenFd = -1;
    int pL = _proxyListenFd; _proxyListenFd = -1;
    int aU = _activeUsbFd; _activeUsbFd = -1;
    [_lock unlock];

    if (uL >= 0) { shutdown(uL, SHUT_RDWR); close(uL); }
    if (pL >= 0) { shutdown(pL, SHUT_RDWR); close(pL); }
    if (aU >= 0) {
        shutdown(aU, SHUT_RDWR);
        dispatch_sync(_usbWriteQueue, ^{
            close(aU);
        });
    }
    [self closeAllLocalStreams];
}

- (void)closeAllLocalStreams {
    [_lock lock];
    NSArray<NSNumber *> *fds = [_streams allValues];
    [_streams removeAllObjects];
    [_lock unlock];

    for (NSNumber *n in fds) {
        int fd = [n intValue];
        if (fd >= 0) {
            shutdown(fd, SHUT_RDWR);
        }
    }
}

- (void)sendFrameKind:(uint8_t)kind streamId:(uint32_t)sid data:(NSData *)payload {
    uint32_t len = payload ? (uint32_t)payload.length : 0;
    NSMutableData *packet = [NSMutableData dataWithLength:9 + len];
    uint8_t *dst = (uint8_t *)packet.mutableBytes;
    dst[0] = kind;
    dst[1] = (uint8_t)(sid & 0xFF);
    dst[2] = (uint8_t)((sid >> 8) & 0xFF);
    dst[3] = (uint8_t)((sid >> 16) & 0xFF);
    dst[4] = (uint8_t)((sid >> 24) & 0xFF);
    dst[5] = (uint8_t)(len & 0xFF);
    dst[6] = (uint8_t)((len >> 8) & 0xFF);
    dst[7] = (uint8_t)((len >> 16) & 0xFF);
    dst[8] = (uint8_t)((len >> 24) & 0xFF);
    if (len > 0) {
        memcpy(dst + 9, payload.bytes, len);
    }

    dispatch_async(_usbWriteQueue, ^{
        [self->_lock lock];
        int usbFd = self->_activeUsbFd;
        [self->_lock unlock];
        if (usbFd < 0) return;

        if (!writeAll(usbFd, (const uint8_t *)packet.bytes, packet.length)) {
            shutdown(usbFd, SHUT_RDWR);
        }
    });
}

- (void)runUsbAcceptLoop {
    while (_running) {
        // Bind strictly to loopback: Apple usbmuxd forwards USB connections to 127.0.0.1.
        // Never bind INADDR_ANY or LAN peers could hijack the unauthenticated USB proxy.
        int lfd = createListeningSocket("127.0.0.1", kUsbListenPort, 4);
        if (lfd < 0) {
            usleep(400000);
            continue;
        }
        [_lock lock];
        _usbListenFd = lfd;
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
            configureSocket(cfd);

            // 3s timeout for magic handshake
            struct timeval tv;
            tv.tv_sec = 3;
            tv.tv_usec = 0;
            setsockopt(cfd, SOL_SOCKET, SO_RCVTIMEO, &tv, sizeof(tv));

            uint8_t magic[8];
            if (!readExact(cfd, magic, 8) || memcmp(magic, "SDUSB01\n", 8) != 0) {
                close(cfd);
                continue;
            }
            if (!writeAll(cfd, (const uint8_t *)"SDUSBOK\n", 8)) {
                close(cfd);
                continue;
            }

            // 10s read timeout (Windows sends PING every 2s)
            tv.tv_sec = 10;
            tv.tv_usec = 0;
            setsockopt(cfd, SOL_SOCKET, SO_RCVTIMEO, &tv, sizeof(tv));

            // Activate this USB session
            [_lock lock];
            int prevUsb = _activeUsbFd;
            _activeUsbFd = cfd;
            [_lock unlock];
            if (prevUsb >= 0) {
                shutdown(prevUsb, SHUT_RDWR);
                dispatch_sync(_usbWriteQueue, ^{
                    close(prevUsb);
                });
            }
            [self closeAllLocalStreams];

            dispatch_async(dispatch_get_main_queue(), ^{
                [self.delegate usbBridgeDidConnect];
            });

            // Read multiplexed frames until disconnect
            uint8_t *payloadBuf = (uint8_t *)malloc(kMaxPayload);
            if (payloadBuf == NULL) {
                [_lock lock];
                if (_activeUsbFd == cfd) _activeUsbFd = -1;
                [_lock unlock];
                shutdown(cfd, SHUT_RDWR);
                dispatch_sync(_usbWriteQueue, ^{
                    close(cfd);
                });
                continue;
            }
            uint8_t hdr[9];
            while (_running) {
                if (!readExact(cfd, hdr, 9)) break;
                uint8_t kind = hdr[0];
                uint32_t sid = (uint32_t)hdr[1]
                    | ((uint32_t)hdr[2] << 8)
                    | ((uint32_t)hdr[3] << 16)
                    | ((uint32_t)hdr[4] << 24);
                uint32_t plen = (uint32_t)hdr[5]
                    | ((uint32_t)hdr[6] << 8)
                    | ((uint32_t)hdr[7] << 16)
                    | ((uint32_t)hdr[8] << 24);
                if (plen > kMaxPayload) break;
                if (plen > 0 && !readExact(cfd, payloadBuf, plen)) break;

                if (kind == kFrameData) {
                    [_lock lock];
                    NSNumber *fdNum = _streams[@(sid)];
                    [_lock unlock];
                    if (fdNum != nil) {
                        int lfdStream = [fdNum intValue];
                        if (!writeAll(lfdStream, payloadBuf, plen)) {
                            [_lock lock];
                            [_streams removeObjectForKey:@(sid)];
                            [_lock unlock];
                            shutdown(lfdStream, SHUT_RDWR);
                            [self sendFrameKind:kFrameClose streamId:sid data:nil];
                        }
                    }
                } else if (kind == kFrameClose) {
                    [_lock lock];
                    NSNumber *fdNum = _streams[@(sid)];
                    [_streams removeObjectForKey:@(sid)];
                    [_lock unlock];
                    if (fdNum != nil) {
                        int lfdStream = [fdNum intValue];
                        shutdown(lfdStream, SHUT_RDWR);
                    }
                } else if (kind == kFramePing) {
                    [self sendFrameKind:kFramePong streamId:0 data:nil];
                }
            }
            free(payloadBuf);

            // Tear down session
            [_lock lock];
            if (_activeUsbFd == cfd) {
                _activeUsbFd = -1;
            }
            [_lock unlock];
            shutdown(cfd, SHUT_RDWR);
            dispatch_sync(_usbWriteQueue, ^{
                close(cfd);
            });
            [self closeAllLocalStreams];

            dispatch_async(dispatch_get_main_queue(), ^{
                [self.delegate usbBridgeDidDisconnect];
            });
        }

        [_lock lock];
        if (_usbListenFd == lfd) _usbListenFd = -1;
        [_lock unlock];
        close(lfd);
        if (_running) usleep(300000);
    }
}

- (void)runProxyAcceptLoop {
    while (_running) {
        int lfd = createListeningSocket("127.0.0.1", kLocalProxyPort, 32);
        if (lfd < 0) {
            usleep(400000);
            continue;
        }
        [_lock lock];
        _proxyListenFd = lfd;
        [_lock unlock];

        while (_running) {
            struct sockaddr_in cli;
            socklen_t clen = sizeof(cli);
            int localFd = accept(lfd, (struct sockaddr *)&cli, &clen);
            if (localFd < 0) {
                if (errno == EINTR) continue;
                break;
            }
            configureSocket(localFd);

            if (![self isConnected]) {
                close(localFd);
                continue;
            }

            uint32_t sid = atomic_fetch_add(&_nextStreamId, 1);
            if (sid == 0) sid = atomic_fetch_add(&_nextStreamId, 1);

            [_lock lock];
            _streams[@(sid)] = @(localFd);
            [_lock unlock];

            [self sendFrameKind:kFrameOpen streamId:sid data:nil];

            dispatch_async(dispatch_get_global_queue(DISPATCH_QUEUE_PRIORITY_HIGH, 0), ^{
                uint8_t buf[32768];
                while (YES) {
                    ssize_t n = recv(localFd, buf, sizeof(buf), 0);
                    if (n < 0) {
                        if (errno == EINTR) continue;
                        break;
                    }
                    if (n == 0) break;
                    NSData *chunk = [NSData dataWithBytes:buf length:(NSUInteger)n];
                    [self sendFrameKind:kFrameData streamId:sid data:chunk];
                }

                [self->_lock lock];
                [self->_streams removeObjectForKey:@(sid)];
                [self->_lock unlock];

                shutdown(localFd, SHUT_RDWR);
                close(localFd);
                [self sendFrameKind:kFrameClose streamId:sid data:nil];
            });
        }

        [_lock lock];
        if (_proxyListenFd == lfd) _proxyListenFd = -1;
        [_lock unlock];
        close(lfd);
        if (_running) usleep(300000);
    }
}

@end
