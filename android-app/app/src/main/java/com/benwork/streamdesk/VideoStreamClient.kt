package com.benwork.streamdesk

import android.os.Build
import android.os.Process
import android.os.SystemClock
import android.util.Log
import org.json.JSONObject
import java.io.BufferedInputStream
import java.io.EOFException
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.Inet4Address
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.NetworkInterface
import java.net.Socket
import java.net.SocketTimeoutException
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicLong
import java.util.concurrent.atomic.AtomicReference

data class ConnectionTarget(
    val host: String,
    val videoPort: Int = VideoStreamClient.DEFAULT_VIDEO_PORT,
    val httpPort: Int = VideoStreamClient.DEFAULT_HTTP_PORT,
    val pin: String = "",
    val isUsbLoopback: Boolean = (host == "127.0.0.1" || host == "localhost"),
    val label: String = if (host == "127.0.0.1") "USB (ADB)" else host,
)

data class DiscoveredHost(
    val name: String,
    val ip: String,
    val httpPort: Int,
    val videoPort: Int,
    val version: String,
)

/**
 * Binary SDVID01 / SDVID02 TCP client for StreamDesk Windows Host (port 8587)
 * plus UDP 8588 LAN host discovery.
 *
 * Wire format matches src/usb_video.rs exactly:
 *   Header: [u8 kind][u32_le payload_len][payload...]
 *   Handshake:
 *     - Loopback USB (adb reverse tcp:8587): Client -> "SDVID01\n", Host -> "SDVIDOK\n"
 *     - LAN / Wi-Fi: Client -> "SDVID02\n" + [u8 pin_len][pin_utf8], Host -> "SDVIDOK\n" | "SDVIDNO\n"
 */
class VideoStreamClient(private val listener: Listener) {

    interface Listener {
        fun onSessionStarting(target: ConnectionTarget)
        fun onConnected(target: ConnectionTarget)
        fun onDisconnected(reason: String)
        fun onAuthFailed(message: String)
        fun onVideoConfig(width: Int, height: Int, sps: ByteArray, pps: ByteArray)
        fun onH264AccessUnit(avccBuf: ByteArray, length: Int)
        fun onMonitorInfo(count: Int, activeIndex: Int, width: Int, height: Int)
        fun onRttMeasured(rttMs: Long)
    }

    companion object {
        private const val TAG = "VideoStreamClient"

        const val DEFAULT_HTTP_PORT = 8585
        const val DEFAULT_VIDEO_PORT = 8587
        const val DEFAULT_DISCOVERY_PORT = 8588

        // Exact packet opcodes matching D:\stream-desk-ios\src\usb_video.rs
        const val PKT_CONFIG = 1
        const val PKT_H264_AU = 2
        const val PKT_TOUCH = 3
        const val PKT_PING = 4
        const val PKT_PONG = 5
        const val PKT_PAUSE = 6
        const val PKT_RESUME = 7
        const val PKT_SET_MON = 8
        const val PKT_MON_INFO = 9
        const val PKT_REQ_IDR = 10
        const val PKT_CLIENT_CAPS = 11

        private const val MAX_VIDEO_PACKET = 4 * 1024 * 1024
        private const val MIN_IDR_REQUEST_MS = 1500L
        private const val DISCOVERY_MAGIC = "STREAMDESK_DISCOVER"

        fun usbDefaultTarget(): ConnectionTarget = ConnectionTarget(
            host = "127.0.0.1",
            videoPort = DEFAULT_VIDEO_PORT,
            httpPort = DEFAULT_HTTP_PORT,
            pin = "",
            isUsbLoopback = true,
            label = "USB (ADB)",
        )

        /**
         * Broadcasts UDP "STREAMDESK_DISCOVER" to port 8588 and collects responding Windows hosts.
         */
        fun discoverLanHosts(timeoutMs: Int = 1200): List<DiscoveredHost> {
            val found = LinkedHashMap<String, DiscoveredHost>()
            var sock: DatagramSocket? = null
            try {
                sock = DatagramSocket().apply {
                    broadcast = true
                    soTimeout = 250
                }
                val probeBytes = DISCOVERY_MAGIC.toByteArray(Charsets.UTF_8)
                val targets = LinkedHashSet<InetAddress>()
                targets.add(InetAddress.getByName("255.255.255.255"))

                try {
                    val ifaces = NetworkInterface.getNetworkInterfaces()
                    while (ifaces != null && ifaces.hasMoreElements()) {
                        val nif = ifaces.nextElement()
                        if (!nif.isUp || nif.isLoopback) continue
                        for (ia in nif.interfaceAddresses) {
                            val bcast = ia.broadcast
                            if (bcast is Inet4Address) {
                                targets.add(bcast)
                            }
                        }
                    }
                } catch (_: Exception) {
                }

                for (addr in targets) {
                    try {
                        sock.send(DatagramPacket(probeBytes, probeBytes.size, addr, DEFAULT_DISCOVERY_PORT))
                    } catch (_: Exception) {
                    }
                }

                val deadline = SystemClock.elapsedRealtime() + timeoutMs
                val rxBuf = ByteArray(2048)
                while (SystemClock.elapsedRealtime() < deadline) {
                    val pkt = DatagramPacket(rxBuf, rxBuf.size)
                    try {
                        sock.receive(pkt)
                        val text = String(pkt.data, pkt.offset, pkt.length, Charsets.UTF_8).trim()
                        if (!text.startsWith("{")) continue
                        val json = JSONObject(text)
                        val senderIp = pkt.address.hostAddress ?: continue
                        val ip = json.optString("ip", senderIp).ifBlank { senderIp }
                        val name = json.optString("hostname", json.optString("name", ip)).ifBlank { ip }
                        val httpPort = json.optInt("http_port", DEFAULT_HTTP_PORT)
                        val vidPort = json.optInt("vid_port", DEFAULT_VIDEO_PORT)
                        val version = json.optString("version", "")
                        found[ip] = DiscoveredHost(name, ip, httpPort, vidPort, version)
                    } catch (_: SocketTimeoutException) {
                        // Continue until deadline
                    } catch (_: Exception) {
                    }
                }
            } catch (e: Exception) {
                Log.w(TAG, "LAN discovery error: ${e.message}")
            } finally {
                try {
                    sock?.close()
                } catch (_: Exception) {
                }
            }
            return found.values.toList()
        }

        private fun encodePacket(kind: Int, payload: ByteArray?): ByteArray {
            val len = payload?.size ?: 0
            val pkt = ByteArray(5 + len)
            pkt[0] = (kind and 0xFF).toByte()
            pkt[1] = (len and 0xFF).toByte()
            pkt[2] = ((len ushr 8) and 0xFF).toByte()
            pkt[3] = ((len ushr 16) and 0xFF).toByte()
            pkt[4] = ((len ushr 24) and 0xFF).toByte()
            if (payload != null && len > 0) {
                System.arraycopy(payload, 0, pkt, 5, len)
            }
            return pkt
        }

        @Throws(IOException::class)
        private fun readExact(input: InputStream, buf: ByteArray, len: Int) {
            var got = 0
            while (got < len) {
                val n = input.read(buf, got, len - got)
                if (n < 0) throw EOFException("Stream closed")
                got += n
            }
        }
    }

    private val running = AtomicBoolean(false)
    private val connected = AtomicBoolean(false)
    private val authHalted = AtomicBoolean(false)
    private val currentTarget = AtomicReference(usbDefaultTarget())
    private val activeSocket = AtomicReference<Socket?>(null)
    private val writeQueue = LinkedBlockingQueue<ByteArray>(128)
    private val lastIdrReqMs = AtomicLong(0L)
    private val lastPingSentMs = AtomicLong(0L)

    private var workerThread: Thread? = null

    val isConnected: Boolean
        get() = connected.get()

    val target: ConnectionTarget
        get() = currentTarget.get()

    fun start(initialTarget: ConnectionTarget = usbDefaultTarget()) {
        currentTarget.set(initialTarget)
        authHalted.set(false)
        if (running.compareAndSet(false, true)) {
            val t = Thread({ runReconnectLoop() }, "StreamDesk-VidNet")
            t.isDaemon = true
            t.start()
            workerThread = t
        }
    }

    fun switchTarget(newTarget: ConnectionTarget) {
        currentTarget.set(newTarget)
        authHalted.set(false)
        closeActiveSocket()
        if (!running.get()) {
            start(newTarget)
        }
    }

    fun reconnectNow() {
        authHalted.set(false)
        closeActiveSocket()
    }

    fun stop() {
        running.set(false)
        connected.set(false)
        closeActiveSocket()
        workerThread?.interrupt()
        workerThread = null
    }

    fun sendTouchJson(payload: JSONObject) {
        enqueuePacket(PKT_TOUCH, payload.toString().toByteArray(Charsets.UTF_8))
    }

    fun sendPaused(paused: Boolean) {
        enqueuePacket(if (paused) PKT_PAUSE else PKT_RESUME, null)
    }

    fun sendSwitchMonitor(monitorIndex: Int) {
        enqueuePacket(PKT_SET_MON, byteArrayOf((monitorIndex and 0xFF).toByte()))
    }

    fun requestIdrFrame() {
        if (!connected.get()) return
        val now = SystemClock.elapsedRealtime()
        val prev = lastIdrReqMs.get()
        if (now - prev >= MIN_IDR_REQUEST_MS && lastIdrReqMs.compareAndSet(prev, now)) {
            enqueuePacket(PKT_REQ_IDR, null)
        }
    }

    fun sendClientCaps(width: Int, height: Int, hz: Int, profile: String) {
        val t = currentTarget.get()
        val json = JSONObject().apply {
            put("w", width)
            put("h", height)
            put("hz", hz)
            put("platform", "android")
            put("transport", if (t.isUsbLoopback) "usb" else "wifi")
            put("profile", profile)
            put("name", "${Build.MANUFACTURER} ${Build.MODEL}".trim())
        }
        enqueuePacket(PKT_CLIENT_CAPS, json.toString().toByteArray(Charsets.UTF_8))
    }

    private fun enqueuePacket(kind: Int, payload: ByteArray?) {
        if (!connected.get()) return
        val pkt = encodePacket(kind, payload)
        if (!writeQueue.offer(pkt)) {
            // Drop oldest queued control frame if saturated (keep newest pointer/IDR packet)
            writeQueue.poll()
            writeQueue.offer(pkt)
        }
    }

    private fun closeActiveSocket() {
        val sock = activeSocket.getAndSet(null)
        if (sock != null) {
            try {
                sock.close()
            } catch (_: Exception) {
            }
        }
    }

    private fun runReconnectLoop() {
        try {
            Process.setThreadPriority(Process.THREAD_PRIORITY_URGENT_DISPLAY)
        } catch (_: Exception) {
        }

        val payloadBuf = ByteArray(MAX_VIDEO_PACKET)
        val hdr = ByteArray(5)
        var backoffMs = 500L

        while (running.get()) {
            if (authHalted.get()) {
                try {
                    Thread.sleep(250)
                } catch (_: InterruptedException) {
                    break
                }
                continue
            }

            val tgt = currentTarget.get()
            var sock: Socket? = null
            var writerThread: Thread? = null
            val sessionAlive = AtomicBoolean(false)

            try {
                sock = Socket()
                sock.tcpNoDelay = true
                sock.receiveBufferSize = 1024 * 1024
                sock.sendBufferSize = 256 * 1024
                sock.connect(InetSocketAddress(tgt.host, tgt.videoPort), 2500)
                sock.soTimeout = 3000

                activeSocket.set(sock)
                val input = BufferedInputStream(sock.getInputStream(), 256 * 1024)
                val output = sock.getOutputStream()

                // Perform SDVID01 (USB loopback) or SDVID02 + PIN (Wi-Fi LAN) handshake
                performHandshake(tgt, input, output)

                // Session established!
                sock.soTimeout = 10_000
                backoffMs = 500L
                writeQueue.clear()
                lastIdrReqMs.set(0L)
                connected.set(true)
                sessionAlive.set(true)

                // Start dedicated writer + heartbeat thread
                writerThread = Thread({
                    runWriterLoop(output, sessionAlive)
                }, "StreamDesk-VidWrite").apply {
                    isDaemon = true
                    start()
                }

                // Notify synchronous session start before reading packet 0
                listener.onSessionStarting(tgt)
                listener.onConnected(tgt)

                // Main binary packet receive loop
                while (running.get() && sessionAlive.get() && currentTarget.get() == tgt) {
                    readExact(input, hdr, 5)
                    val kind = hdr[0].toInt() and 0xFF
                    val plen = (hdr[1].toInt() and 0xFF) or
                        ((hdr[2].toInt() and 0xFF) shl 8) or
                        ((hdr[3].toInt() and 0xFF) shl 16) or
                        ((hdr[4].toInt() and 0xFF) shl 24)

                    if (plen < 0 || plen > MAX_VIDEO_PACKET) {
                        throw IOException("Oversized video packet: $plen")
                    }
                    if (plen > 0) {
                        readExact(input, payloadBuf, plen)
                    }

                    when (kind) {
                        PKT_CONFIG -> handleConfigPacket(payloadBuf, plen)
                        PKT_H264_AU -> {
                            if (plen > 4) {
                                listener.onH264AccessUnit(payloadBuf, plen)
                            }
                        }
                        PKT_MON_INFO -> handleMonitorInfoPacket(payloadBuf, plen)
                        PKT_PING -> enqueuePacket(PKT_PONG, null)
                        PKT_PONG -> {
                            val sent = lastPingSentMs.get()
                            if (sent > 0L) {
                                val rtt = (SystemClock.elapsedRealtime() - sent).coerceIn(0L, 9999L)
                                listener.onRttMeasured(rtt)
                            }
                        }
                    }
                }
            } catch (authEx: AuthRejectedException) {
                authHalted.set(true)
                listener.onAuthFailed(authEx.message ?: "Sai mã PIN")
            } catch (e: Exception) {
                if (connected.get()) {
                    Log.i(TAG, "Video stream disconnected (${tgt.label}): ${e.message}")
                }
            } finally {
                val wasConnected = connected.getAndSet(false)
                sessionAlive.set(false)
                writeQueue.clear()
                if (activeSocket.get() === sock) {
                    activeSocket.set(null)
                }
                try {
                    sock?.close()
                } catch (_: Exception) {
                }
                writerThread?.interrupt()
                try {
                    writerThread?.join(200)
                } catch (_: InterruptedException) {
                }
                if (wasConnected) {
                    listener.onDisconnected(
                        if (tgt.isUsbLoopback) {
                            "Mất kết nối USB — đang chờ adb reverse / cắm cáp lại..."
                        } else {
                            "Mất kết nối Wi-Fi tới ${tgt.label} — đang nối lại..."
                        }
                    )
                }
            }

            if (running.get() && !authHalted.get()) {
                // Skip backoff if user actively switched host target
                if (currentTarget.get() == tgt) {
                    try {
                        Thread.sleep(backoffMs)
                    } catch (_: InterruptedException) {
                        break
                    }
                    backoffMs = (backoffMs * 3L / 2L).coerceAtMost(2000L)
                }
            }
        }
    }

    private class AuthRejectedException(msg: String) : IOException(msg)

    @Throws(IOException::class)
    private fun performHandshake(tgt: ConnectionTarget, input: InputStream, output: OutputStream) {
        if (tgt.isUsbLoopback) {
            output.write("SDVID01\n".toByteArray(Charsets.US_ASCII))
            output.flush()
        } else {
            val pinBytes = tgt.pin.trim().toByteArray(Charsets.UTF_8)
            val pinLen = minOf(pinBytes.size, 64)
            val hs = ByteArray(8 + 1 + pinLen)
            System.arraycopy("SDVID02\n".toByteArray(Charsets.US_ASCII), 0, hs, 0, 8)
            hs[8] = pinLen.toByte()
            System.arraycopy(pinBytes, 0, hs, 9, pinLen)
            output.write(hs)
            output.flush()
        }

        val ack = ByteArray(8)
        readExact(input, ack, 8)
        val ackStr = String(ack, Charsets.US_ASCII)
        if (ackStr == "SDVIDNO\n") {
            throw AuthRejectedException("Sai mã PIN 6 số. Kiểm tra mã PIN trên StreamDesk Windows.")
        }
        if (ackStr != "SDVIDOK\n") {
            throw IOException("Unexpected handshake response: $ackStr")
        }
    }

    private fun runWriterLoop(output: OutputStream, sessionAlive: AtomicBoolean) {
        var nextPingAt = SystemClock.elapsedRealtime() + 2500L
        while (running.get() && sessionAlive.get()) {
            try {
                val waitMs = (nextPingAt - SystemClock.elapsedRealtime()).coerceIn(50L, 500L)
                val pkt = writeQueue.poll(waitMs, TimeUnit.MILLISECONDS)
                if (pkt != null) {
                    output.write(pkt)
                    // Drain any immediate bursts before flushing
                    while (true) {
                        val more = writeQueue.poll() ?: break
                        output.write(more)
                    }
                    output.flush()
                }
                val now = SystemClock.elapsedRealtime()
                if (now >= nextPingAt) {
                    lastPingSentMs.set(now)
                    output.write(encodePacket(PKT_PING, null))
                    output.flush()
                    nextPingAt = now + 2500L
                }
            } catch (_: InterruptedException) {
                break
            } catch (_: IOException) {
                sessionAlive.set(false)
                closeActiveSocket()
                break
            }
        }
    }

    private fun handleConfigPacket(buf: ByteArray, plen: Int) {
        if (plen < 8) return
        val w = (buf[0].toInt() and 0xFF) or ((buf[1].toInt() and 0xFF) shl 8)
        val h = (buf[2].toInt() and 0xFF) or ((buf[3].toInt() and 0xFF) shl 8)
        val spsLen = (buf[4].toInt() and 0xFF) or ((buf[5].toInt() and 0xFF) shl 8)
        if (6 + spsLen + 2 > plen) return
        val ppsOff = 6 + spsLen
        val ppsLen = (buf[ppsOff].toInt() and 0xFF) or ((buf[ppsOff + 1].toInt() and 0xFF) shl 8)
        if (ppsOff + 2 + ppsLen > plen || spsLen <= 0 || ppsLen <= 0) return

        val sps = buf.copyOfRange(6, 6 + spsLen)
        val pps = buf.copyOfRange(ppsOff + 2, ppsOff + 2 + ppsLen)
        listener.onVideoConfig(w, h, sps, pps)
    }

    private fun handleMonitorInfoPacket(buf: ByteArray, plen: Int) {
        if (plen <= 0) return
        try {
            val text = String(buf, 0, plen, Charsets.UTF_8)
            val json = JSONObject(text)
            val count = json.optInt("count", 1).coerceAtLeast(1)
            val mon = json.optInt("monitor", 0).coerceAtLeast(0)
            val w = json.optInt("w", 1920)
            val h = json.optInt("h", 1080)
            listener.onMonitorInfo(count, mon, w, h)
        } catch (_: Exception) {
        }
    }
}
