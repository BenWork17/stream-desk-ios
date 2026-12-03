package com.benwork.streamdesk

import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaCodecList
import android.media.MediaFormat
import android.os.Build
import android.os.Process
import android.util.Log
import android.view.Surface
import java.nio.ByteBuffer
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger

/**
 * Zero-copy hardware H.264 MediaCodec decoder rendering directly to a SurfaceView Surface.
 *
 * - Converts 4-byte-BE AVCC NAL length prefixes to Annex-B (00 00 00 01) IN-PLACE (zero GC).
 * - Supplies Annex-B SPS/PPS via csd-0 / csd-1.
 * - Enables Android 11+ KEY_LOW_LATENCY + realtime KEY_PRIORITY + max KEY_OPERATING_RATE.
 * - Enforces an IDR-gated recovery state machine matching iOS DirectVideoBridge/AppDelegate:
 *   drops non-IDR P-frames until a fresh IDR arrives after connect, config change, surface
 *   recreation, backpressure drop, or MediaCodec error, requesting PKT_REQ_IDR (10) from host.
 */
class H264SurfaceDecoder(
    private val onRequestIdr: () -> Unit,
    private val onVideoSizeChanged: (width: Int, height: Int) -> Unit,
) {
    companion object {
        private const val TAG = "H264SurfaceDecoder"
        private const val MIME_AVC = MediaFormat.MIMETYPE_VIDEO_AVC
        private const val NOT_READY_FLUSH_THRESHOLD = 3

        /**
         * Overwrites 4-byte big-endian AVCC NAL lengths with 4-byte Annex-B start codes
         * (0x00, 0x00, 0x00, 0x01) in-place. Returns true if any NAL is an IDR slice (type 5).
         */
        fun convertAvccToAnnexBInPlace(buf: ByteArray, len: Int): Boolean {
            var pos = 0
            var isIdr = false
            while (pos + 4 <= len) {
                val nalLen = ((buf[pos].toInt() and 0xFF) shl 24) or
                    ((buf[pos + 1].toInt() and 0xFF) shl 16) or
                    ((buf[pos + 2].toInt() and 0xFF) shl 8) or
                    (buf[pos + 3].toInt() and 0xFF)
                if (nalLen <= 0 || nalLen > len - (pos + 4)) {
                    break
                }
                val nalType = buf[pos + 4].toInt() and 0x1F
                if (nalType == 5) {
                    isIdr = true
                }
                buf[pos] = 0
                buf[pos + 1] = 0
                buf[pos + 2] = 0
                buf[pos + 3] = 1
                pos += 4 + nalLen
            }
            return isIdr
        }

        private fun prependAnnexBStartCode(nal: ByteArray): ByteArray {
            val out = ByteArray(4 + nal.size)
            out[0] = 0
            out[1] = 0
            out[2] = 0
            out[3] = 1
            System.arraycopy(nal, 0, out, 4, nal.size)
            return out
        }

        private fun selectHardwareAvcDecoderName(): String? {
            return try {
                val list = MediaCodecList(MediaCodecList.REGULAR_CODECS)
                var fallbackName: String? = null
                for (info in list.codecInfos) {
                    if (info.isEncoder) continue
                    val supportsAvc = info.supportedTypes.any { it.equals(MIME_AVC, ignoreCase = true) }
                    if (!supportsAvc) continue
                    val name = info.name
                    val isHw = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                        info.isHardwareAccelerated && !info.isSoftwareOnly
                    } else {
                        !name.startsWith("OMX.google.", ignoreCase = true) &&
                            !name.startsWith("c2.android.", ignoreCase = true)
                    }
                    if (isHw) {
                        // Prefer a hardware decoder that advertises FEATURE_LowLatency on API 30+
                        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                            val caps = try {
                                info.getCapabilitiesForType(MIME_AVC)
                            } catch (_: Exception) {
                                null
                            }
                            if (caps?.isFeatureSupported(MediaCodecInfo.CodecCapabilities.FEATURE_LowLatency) == true) {
                                return name
                            }
                        }
                        if (fallbackName == null) {
                            fallbackName = name
                        }
                    }
                }
                fallbackName
            } catch (_: Exception) {
                null
            }
        }
    }

    private val codecLock = Any()
    private val drainSignal = Object()
    private val drainAlive = AtomicBoolean(false)
    private val framesRendered = AtomicInteger(0)

    private var codec: MediaCodec? = null
    private var surface: Surface? = null
    private var videoWidth: Int = 0
    private var videoHeight: Int = 0
    private var lastSps: ByteArray? = null
    private var lastPps: ByteArray? = null

    private var waitingForIdr: Boolean = true
    private var consecutiveNotReadyDrops: Int = 0
    private var lastPtsUs: Long = 0L
    private var drainThread: Thread? = null
    private val outputInfo = MediaCodec.BufferInfo()

    fun consumeRenderedFps(): Int = framesRendered.getAndSet(0)

    fun startDrainLoop() {
        if (drainAlive.compareAndSet(false, true)) {
            val t = Thread({ runDrainLoop() }, "StreamDesk-DecodeDrain")
            t.isDaemon = true
            t.start()
            drainThread = t
        }
    }

    fun onSessionStarting() {
        synchronized(codecLock) {
            waitingForIdr = true
            consecutiveNotReadyDrops = 0
            lastPtsUs = 0L
            flushCodecLocked()
        }
    }

    fun onSurfaceReady(newSurface: Surface) {
        var shouldRequestIdr = false
        synchronized(codecLock) {
            surface = newSurface
            waitingForIdr = true
            consecutiveNotReadyDrops = 0
            if (videoWidth > 0 && videoHeight > 0 && lastSps != null && lastPps != null) {
                if (configureCodecLocked(videoWidth, videoHeight, lastSps!!, lastPps!!)) {
                    shouldRequestIdr = true
                }
            }
        }
        startDrainLoop()
        if (shouldRequestIdr) {
            onRequestIdr()
        }
    }

    fun onSurfaceDestroyed() {
        synchronized(codecLock) {
            surface = null
            waitingForIdr = true
            consecutiveNotReadyDrops = 0
            releaseCodecLocked()
        }
    }

    fun onConfig(width: Int, height: Int, sps: ByteArray, pps: ByteArray) {
        val sizeChanged: Boolean
        var needIdr = false
        synchronized(codecLock) {
            val sameConfig = (width == videoWidth &&
                height == videoHeight &&
                lastSps != null && lastSps!!.contentEquals(sps) &&
                lastPps != null && lastPps!!.contentEquals(pps) &&
                codec != null)
            sizeChanged = (width != videoWidth || height != videoHeight)
            videoWidth = width
            videoHeight = height
            lastSps = sps.copyOf()
            lastPps = pps.copyOf()
            waitingForIdr = true
            consecutiveNotReadyDrops = 0

            if (!sameConfig && surface != null) {
                if (!configureCodecLocked(width, height, lastSps!!, lastPps!!)) {
                    needIdr = true
                }
            } else if (codec != null) {
                flushCodecLocked()
            }
        }
        if (sizeChanged) {
            onVideoSizeChanged(width, height)
        }
        if (needIdr) {
            onRequestIdr()
        }
    }

    fun requestRecovery(sendIdrRequest: Boolean) {
        synchronized(codecLock) {
            waitingForIdr = true
            consecutiveNotReadyDrops = 0
            flushCodecLocked()
        }
        if (sendIdrRequest) {
            onRequestIdr()
        }
    }

    fun onAccessUnit(avccBuf: ByteArray, length: Int) {
        if (length <= 4) return
        val isIdr = convertAvccToAnnexBInPlace(avccBuf, length)

        var shouldRequestIdr = false
        var queued = false

        // Up to 3 fast retries without holding codecLock across sleeps if input buffers are momentarily full
        for (attempt in 0 until 3) {
            var retryNeeded = false
            synchronized(codecLock) {
                val activeCodec = codec
                if (activeCodec == null) {
                    val surf = surface
                    val sps = lastSps
                    val pps = lastPps
                    if (surf != null && sps != null && pps != null && videoWidth > 0 && videoHeight > 0) {
                        configureCodecLocked(videoWidth, videoHeight, sps, pps)
                    }
                    if (codec == null) {
                        waitingForIdr = true
                        return
                    }
                }

                if (waitingForIdr && !isIdr) {
                    drainOutputsLocked()
                    return
                }

                val c = codec ?: return
                try {
                    // Drain any completed outputs before asking for an input buffer
                    drainOutputsLocked()
                    val inIdx = c.dequeueInputBuffer(0)
                    if (inIdx >= 0) {
                        val inBuf = c.getInputBuffer(inIdx)
                        if (inBuf != null) {
                            inBuf.clear()
                            if (inBuf.capacity() < length) {
                                // Oversized AU for codec buffer -> gate & recover
                                c.queueInputBuffer(inIdx, 0, 0, 0L, 0)
                                waitingForIdr = true
                                shouldRequestIdr = true
                            } else {
                                inBuf.put(avccBuf, 0, length)
                                var ptsUs = System.nanoTime() / 1000L
                                if (ptsUs <= lastPtsUs) {
                                    ptsUs = lastPtsUs + 1L
                                }
                                lastPtsUs = ptsUs
                                val flags = if (isIdr) MediaCodec.BUFFER_FLAG_KEY_FRAME else 0
                                c.queueInputBuffer(inIdx, 0, length, ptsUs, flags)
                                consecutiveNotReadyDrops = 0
                                if (waitingForIdr && isIdr) {
                                    waitingForIdr = false
                                }
                                queued = true
                                drainOutputsLocked()
                            }
                        }
                    } else if (attempt < 2) {
                        retryNeeded = true
                    } else {
                        // Input queue saturated -> apply backpressure & IDR recovery gate
                        consecutiveNotReadyDrops++
                        waitingForIdr = true
                        shouldRequestIdr = true
                        if (isIdr || consecutiveNotReadyDrops >= NOT_READY_FLUSH_THRESHOLD) {
                            flushCodecLocked()
                            consecutiveNotReadyDrops = 0
                        }
                    }
                } catch (e: Exception) {
                    Log.w(TAG, "MediaCodec decode error; entering IDR recovery: ${e.message}")
                    waitingForIdr = true
                    consecutiveNotReadyDrops = 0
                    shouldRequestIdr = true
                    reconfigureAfterErrorLocked()
                }
            }

            if (queued || !retryNeeded) {
                break
            }
            try {
                Thread.sleep(2)
            } catch (_: InterruptedException) {
                break
            }
        }

        if (queued) {
            synchronized(drainSignal) {
                drainSignal.notify()
            }
        }
        if (shouldRequestIdr) {
            onRequestIdr()
        }
    }

    fun release() {
        drainAlive.set(false)
        synchronized(drainSignal) {
            drainSignal.notifyAll()
        }
        try {
            drainThread?.join(300)
        } catch (_: InterruptedException) {
        }
        drainThread = null
        synchronized(codecLock) {
            surface = null
            waitingForIdr = true
            releaseCodecLocked()
        }
    }

    private fun runDrainLoop() {
        try {
            Process.setThreadPriority(Process.THREAD_PRIORITY_URGENT_DISPLAY)
        } catch (_: Exception) {
        }
        while (drainAlive.get()) {
            var drainedAny = false
            var hasCodec = false
            var errorOccurred = false
            synchronized(codecLock) {
                if (codec != null) {
                    hasCodec = true
                    try {
                        drainedAny = drainOutputsLocked()
                    } catch (e: Exception) {
                        Log.w(TAG, "Drain error; resetting decoder: ${e.message}")
                        waitingForIdr = true
                        consecutiveNotReadyDrops = 0
                        reconfigureAfterErrorLocked()
                        errorOccurred = true
                    }
                }
            }
            if (errorOccurred) {
                onRequestIdr()
            }
            if (!drainedAny) {
                val waitMs = if (hasCodec) 3L else 30L
                var interrupted = false
                synchronized(drainSignal) {
                    try {
                        drainSignal.wait(waitMs)
                    } catch (_: InterruptedException) {
                        interrupted = true
                    }
                }
                if (interrupted) {
                    break
                }
            }
        }
    }

    /**
     * Non-blocking output drain: always renders the freshest decoded frame and drops any stale
     * queued intermediate output buffers so latency never accumulates.
     */
    private fun drainOutputsLocked(): Boolean {
        val c = codec ?: return false
        var drainedAny = false
        var pendingRenderIdx = -1

        while (true) {
            val outIdx = c.dequeueOutputBuffer(outputInfo, 0)
            if (outIdx >= 0) {
                drainedAny = true
                if (pendingRenderIdx >= 0) {
                    // Newer frame already decoded -> drop stale intermediate frame
                    c.releaseOutputBuffer(pendingRenderIdx, false)
                }
                pendingRenderIdx = outIdx
            } else if (outIdx == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) {
                drainedAny = true
            } else {
                break
            }
        }

        if (pendingRenderIdx >= 0) {
            c.releaseOutputBuffer(pendingRenderIdx, true)
            framesRendered.incrementAndGet()
        }
        return drainedAny
    }

    private fun configureCodecLocked(
        width: Int,
        height: Int,
        sps: ByteArray,
        pps: ByteArray,
    ): Boolean {
        releaseCodecLocked()
        val surf = surface ?: return false
        if (!surf.isValid) return false

        val hwName = selectHardwareAvcDecoderName()
        val baseFormat = buildMediaFormat(width, height, sps, pps, lowLatency = false)
        val lowLatFormat = buildMediaFormat(width, height, sps, pps, lowLatency = true)

        // Attempt 1: Preferred hardware decoder with low-latency flags
        if (tryStartCodecLocked(hwName, lowLatFormat, surf)) {
            return true
        }
        // Attempt 2: Preferred hardware decoder with clean baseline format (strict OEM HALs)
        if (tryStartCodecLocked(hwName, baseFormat, surf)) {
            return true
        }
        // Attempt 3: Default platform AVC decoder
        return tryStartCodecLocked(null, baseFormat, surf)
    }

    private fun tryStartCodecLocked(
        codecName: String?,
        format: MediaFormat,
        surf: Surface,
    ): Boolean {
        var candidate: MediaCodec? = null
        return try {
            candidate = if (codecName != null) {
                MediaCodec.createByCodecName(codecName)
            } else {
                MediaCodec.createDecoderByType(MIME_AVC)
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R &&
                format.containsKey(MediaFormat.KEY_LOW_LATENCY)
            ) {
                val caps = candidate.codecInfo.getCapabilitiesForType(MIME_AVC)
                if (!caps.isFeatureSupported(MediaCodecInfo.CodecCapabilities.FEATURE_LowLatency)) {
                    format.setInteger(MediaFormat.KEY_LOW_LATENCY, 0)
                }
            }
            candidate.configure(format, surf, null, 0)
            candidate.start()
            codec = candidate
            waitingForIdr = true
            consecutiveNotReadyDrops = 0
            Log.i(TAG, "Started AVC decoder: ${candidate.name} (${format.getInteger(MediaFormat.KEY_WIDTH)}x${format.getInteger(MediaFormat.KEY_HEIGHT)})")
            true
        } catch (e: Exception) {
            Log.w(TAG, "Failed to configure decoder (${codecName ?: "default"}): ${e.message}")
            try {
                candidate?.release()
            } catch (_: Exception) {
            }
            false
        }
    }

    private fun buildMediaFormat(
        width: Int,
        height: Int,
        sps: ByteArray,
        pps: ByteArray,
        lowLatency: Boolean,
    ): MediaFormat {
        return MediaFormat.createVideoFormat(MIME_AVC, width, height).apply {
            setByteBuffer("csd-0", ByteBuffer.wrap(prependAnnexBStartCode(sps)))
            setByteBuffer("csd-1", ByteBuffer.wrap(prependAnnexBStartCode(pps)))
            setInteger(MediaFormat.KEY_PRIORITY, 0)
            if (lowLatency) {
                setInteger(MediaFormat.KEY_OPERATING_RATE, Short.MAX_VALUE.toInt())
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                    setInteger(MediaFormat.KEY_LOW_LATENCY, 1)
                }
            }
        }
    }

    private fun flushCodecLocked() {
        try {
            codec?.flush()
        } catch (_: Exception) {
            reconfigureAfterErrorLocked()
        }
    }

    private fun reconfigureAfterErrorLocked() {
        val sps = lastSps
        val pps = lastPps
        if (surface != null && sps != null && pps != null && videoWidth > 0 && videoHeight > 0) {
            configureCodecLocked(videoWidth, videoHeight, sps, pps)
        } else {
            releaseCodecLocked()
        }
    }

    private fun releaseCodecLocked() {
        val c = codec ?: return
        codec = null
        try {
            c.stop()
        } catch (_: Exception) {
        }
        try {
            c.release()
        } catch (_: Exception) {
        }
    }
}
