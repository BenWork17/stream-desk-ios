package com.benwork.streamdesk

import android.annotation.SuppressLint
import android.app.AlertDialog
import android.content.Context
import android.content.SharedPreferences
import android.content.res.Configuration
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.Editable
import android.text.InputType
import android.text.TextWatcher
import android.util.TypedValue
import android.view.GestureDetector
import android.view.Gravity
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.ScaleGestureDetector
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.webkit.CookieManager
import android.webkit.JavascriptInterface
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.Button
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sqrt

class MainActivity : ComponentActivity(), SurfaceHolder.Callback, VideoStreamClient.Listener {

    companion object {
        private const val PREFS_NAME = "streamdesk_android_prefs"
        private const val KEY_GEAR_REL_X = "gear_rel_x"
        private const val KEY_GEAR_REL_Y = "gear_rel_y"
        private const val KEY_HOST_MODE = "host_mode" // "usb" or "wifi"
        private const val KEY_WIFI_IP = "wifi_ip"
        private const val KEY_WIFI_HTTP_PORT = "wifi_http_port"
        private const val KEY_WIFI_VID_PORT = "wifi_vid_port"
        private const val KEY_WIFI_PIN = "wifi_pin"
        private const val KEY_VIDEO_PROFILE = "video_profile"
        private const val KEY_TRACKPAD_MODE = "trackpad_mode"
        private const val KEY_FILL_MODE = "fill_mode"
    }

    private val mainHandler = Handler(Looper.getMainLooper())
    private lateinit var prefs: SharedPreferences
    private lateinit var decoder: H264SurfaceDecoder
    private lateinit var videoClient: VideoStreamClient

    // Root views
    private lateinit var rootLayout: FrameLayout
    private lateinit var videoContainer: FrameLayout
    private lateinit var videoSurfaceView: SurfaceView
    private lateinit var touchOverlay: View
    private lateinit var tapDot: View
    private lateinit var deckWebView: WebView

    // Waiting / connection overlay
    private lateinit var waitingOverlay: ScrollView
    private lateinit var dotView: View
    private lateinit var statusLabel: TextView
    private lateinit var guideLabel: TextView

    // Floating gear & smart auto-wrapping popover
    private lateinit var showBarBtn: TextView
    private lateinit var floatingBar: LinearLayout
    private lateinit var fpsPillLabel: TextView
    private lateinit var popoverFlow: FlowWrapLayout
    private lateinit var deckBtn: TextView
    private lateinit var hostBtn: TextView
    private lateinit var rclickBtn: TextView
    private lateinit var dragBtn: TextView
    private lateinit var trackpadBtn: TextView
    private lateinit var fillBtn: TextView
    private lateinit var kbdBtn: TextView
    private val monButtons = ArrayList<TextView>()
    private val qualityButtons = LinkedHashMap<String, TextView>()

    // Native soft-keyboard bar
    private lateinit var kbdBar: LinearLayout
    private lateinit var kbdInput: EditText

    // Safe area & IME insets
    private var safeLeft = 0
    private var safeTop = 0
    private var safeRight = 0
    private var safeBottom = 0
    private var imeBottom = 0

    // Video / UI state
    private var videoWidth = 2048
    private var videoHeight = 1536
    private var monitorCount = 1
    private var activeMonitor = 0
    private var activeProfile = "ultra_60"
    private var inDeckMode = false
    private var deckLoaded = false
    private var barExpanded = false
    private var rightClickNext = false
    private var dragMode = false
    private var trackpadMode = false
    private var fillMode = false
    private var lastRttMs = -1L

    // Zoom & pan state (1.0x - 4.0x)
    private var zoomScale = 1.0f
    private var panX = 0f
    private var panY = 0f
    private var baseVideoX = 0f
    private var baseVideoY = 0f
    private var baseVideoW = 1f
    private var baseVideoH = 1f

    // Virtual cursor for Relative Trackpad mode
    private var cursorNx = 0.5f
    private var cursorNy = 0.5f

    // Gear drag state
    private var gearRelX = 0.98f
    private var gearRelY = 0.04f

    // Touch / Gesture helpers
    private lateinit var scaleDetector: ScaleGestureDetector
    private lateinit var gestureDetector: GestureDetector
    private var isPinching = false
    private var stylusDragging = false
    private var activeTouchDrag = false
    private var lastSingleX = 0f
    private var lastSingleY = 0f
    private var twoFingerDownTime = 0L
    private var twoFingerStartDist = 0f
    private var twoFingerMoved = false
    private var lastTwoFingerX = 0f
    private var lastTwoFingerY = 0f
    private var suppressKbdWatcher = false

    private val fpsRunnable = object : Runnable {
        override fun run() {
            val fps = decoder.consumeRenderedFps()
            if (videoClient.isConnected && !inDeckMode) {
                val transport = if (videoClient.target.isUsbLoopback) "USB" else "Wi-Fi"
                val rttText = if (lastRttMs >= 0) " · ${lastRttMs}ms" else ""
                fpsPillLabel.text = "⚡ $fps FPS · H.264 · $transport$rttText"
            }
            mainHandler.postDelayed(this, 1000L)
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        prefs = getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        loadSavedPrefs()
        setupFullscreenWindow()

        decoder = H264SurfaceDecoder(
            onRequestIdr = { videoClient.requestIdrFrame() },
            onVideoSizeChanged = { w, h ->
                mainHandler.post {
                    videoWidth = w.coerceAtLeast(2)
                    videoHeight = h.coerceAtLeast(2)
                    updateVideoSurfaceLayout()
                }
            },
        )
        videoClient = VideoStreamClient(this)

        buildUi()
        setupBackNavigation()

        val initialTarget = loadInitialTarget()
        updateWaitingStatusForTarget(initialTarget)
        videoClient.start(initialTarget)
        mainHandler.postDelayed(fpsRunnable, 1000L)
    }

    override fun onResume() {
        super.onResume()
        applyImmersiveSystemBars()
        if (videoClient.isConnected && !inDeckMode) {
            decoder.requestRecovery(sendIdrRequest = true)
        }
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) {
            applyImmersiveSystemBars()
        }
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        rootLayout.post {
            updateVideoSurfaceLayout()
            applyGearPositionFromRelative()
            if (barExpanded) {
                layoutPopoverNearGear()
            }
            if (videoClient.isConnected) {
                sendCurrentClientCaps()
            }
        }
    }

    override fun onDestroy() {
        mainHandler.removeCallbacks(fpsRunnable)
        videoClient.stop()
        decoder.release()
        try {
            deckWebView.destroy()
        } catch (_: Exception) {
        }
        super.onDestroy()
    }

    // =========================================================================
    // Window, Insets & Back Navigation
    // =========================================================================

    private fun setupFullscreenWindow() {
        WindowCompat.setDecorFitsSystemWindows(window, false)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            window.attributes = window.attributes.apply {
                layoutInDisplayCutoutMode =
                    WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
            }
        }
        applyImmersiveSystemBars()
    }

    private fun applyImmersiveSystemBars() {
        val controller = WindowInsetsControllerCompat(window, window.decorView)
        controller.systemBarsBehavior =
            WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        controller.hide(WindowInsetsCompat.Type.systemBars())
    }

    private fun setupBackNavigation() {
        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                when {
                    kbdBar.visibility == View.VISIBLE -> hideSoftKeyboardBar()
                    barExpanded -> hideFloatingBar()
                    inDeckMode && deckWebView.canGoBack() -> deckWebView.goBack()
                    inDeckMode && videoClient.isConnected -> showNativeMonitorView()
                    else -> {
                        isEnabled = false
                        onBackPressedDispatcher.onBackPressed()
                    }
                }
            }
        })
    }

    // =========================================================================
    // Persistence
    // =========================================================================

    private fun loadSavedPrefs() {
        gearRelX = prefs.getFloat(KEY_GEAR_REL_X, 0.98f).coerceIn(0f, 1f)
        gearRelY = prefs.getFloat(KEY_GEAR_REL_Y, 0.04f).coerceIn(0f, 1f)
        activeProfile = prefs.getString(KEY_VIDEO_PROFILE, "ultra_60") ?: "ultra_60"
        val isPhone = resources.configuration.smallestScreenWidthDp < 600
        trackpadMode = prefs.getBoolean(KEY_TRACKPAD_MODE, isPhone)
        fillMode = prefs.getBoolean(KEY_FILL_MODE, false)
    }

    private fun loadInitialTarget(): ConnectionTarget {
        val mode = prefs.getString(KEY_HOST_MODE, "usb") ?: "usb"
        val ip = prefs.getString(KEY_WIFI_IP, "")?.trim().orEmpty()
        val pin = prefs.getString(KEY_WIFI_PIN, "")?.trim().orEmpty()
        val httpPort = prefs.getInt(KEY_WIFI_HTTP_PORT, VideoStreamClient.DEFAULT_HTTP_PORT)
        val vidPort = prefs.getInt(KEY_WIFI_VID_PORT, VideoStreamClient.DEFAULT_VIDEO_PORT)
        return if (mode == "wifi" && ip.isNotEmpty()) {
            ConnectionTarget(
                host = ip,
                videoPort = vidPort,
                httpPort = httpPort,
                pin = pin,
                isUsbLoopback = false,
                label = ip,
            )
        } else {
            VideoStreamClient.usbDefaultTarget()
        }
    }

    private fun saveWifiTarget(ip: String, pin: String, httpPort: Int, vidPort: Int) {
        prefs.edit()
            .putString(KEY_HOST_MODE, "wifi")
            .putString(KEY_WIFI_IP, ip)
            .putString(KEY_WIFI_PIN, pin)
            .putInt(KEY_WIFI_HTTP_PORT, httpPort)
            .putInt(KEY_WIFI_VID_PORT, vidPort)
            .apply()
    }

    private fun saveUsbMode() {
        prefs.edit().putString(KEY_HOST_MODE, "usb").apply()
    }

    // =========================================================================
    // UI Construction (Obsidian Studio Aesthetic, Zero XML Layout Bloat)
    // =========================================================================

    @SuppressLint("SetJavaScriptEnabled", "ClickableViewAccessibility")
    private fun buildUi() {
        rootLayout = FrameLayout(this).apply {
            setBackgroundColor(Color.BLACK)
        }
        setContentView(rootLayout)

        ViewCompat.setOnApplyWindowInsetsListener(rootLayout) { _, insets ->
            val sys = insets.getInsets(
                WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()
            )
            val ime = insets.getInsets(WindowInsetsCompat.Type.ime())
            val pad = dp(10)
            safeLeft = max(sys.left, pad)
            safeTop = max(sys.top, pad)
            safeRight = max(sys.right, pad)
            safeBottom = max(sys.bottom, pad)
            imeBottom = ime.bottom

            rootLayout.post {
                applyGearPositionFromRelative()
                if (barExpanded) layoutPopoverNearGear()
                updateKeyboardBarBottomMargin()
            }
            insets
        }

        // 1. Native Hardware H.264 Video Container (SurfaceView + Touch/Stylus Overlay)
        videoContainer = FrameLayout(this).apply {
            setBackgroundColor(Color.BLACK)
            visibility = View.GONE
            clipChildren = true
        }
        videoSurfaceView = SurfaceView(this).apply {
            holder.addCallback(this@MainActivity)
        }
        videoContainer.addView(
            videoSurfaceView,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            )
        )

        touchOverlay = View(this).apply {
            setBackgroundColor(Color.TRANSPARENT)
            isFocusable = true
            isFocusableInTouchMode = true
        }
        setupNativeTouchAndStylusHandlers()
        videoContainer.addView(
            touchOverlay,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            )
        )

        tapDot = View(this).apply {
            val sz = dp(26)
            layoutParams = FrameLayout.LayoutParams(sz, sz)
            background = makeCircleDrawable(Color.argb(64, 249, 115, 22), Color.rgb(249, 115, 22), dp(2))
            visibility = View.GONE
            isClickable = false
            isFocusable = false
        }
        videoContainer.addView(tapDot)
        rootLayout.addView(
            videoContainer,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            )
        )

        // 2. WebView for Stream Deck (reuses Windows Axum server port 8585)
        deckWebView = WebView(this).apply {
            setBackgroundColor(Color.rgb(17, 18, 20))
            overScrollMode = View.OVER_SCROLL_NEVER
            visibility = View.GONE
            settings.apply {
                javaScriptEnabled = true
                domStorageEnabled = true
                mediaPlaybackRequiresUserGesture = false
                cacheMode = WebSettings.LOAD_NO_CACHE
                mixedContentMode = WebSettings.MIXED_CONTENT_ALWAYS_ALLOW
                useWideViewPort = true
                loadWithOverviewMode = true
            }
            addJavascriptInterface(StreamDeskJsBridge(), "StreamDeskAndroid")
            webViewClient = object : WebViewClient() {
                override fun shouldOverrideUrlLoading(
                    view: WebView?,
                    request: WebResourceRequest?,
                ): Boolean {
                    val uri = request?.url ?: return true
                    val scheme = uri.scheme?.lowercase() ?: return true
                    if (scheme == "about") return false
                    if ((scheme == "http" || scheme == "https") && isAllowedDeckHost(uri.host)) {
                        return false
                    }
                    return true
                }

                override fun onPageFinished(view: WebView?, url: String?) {
                    if (inDeckMode) {
                        view?.evaluateJavascript(
                            "if(typeof switchTab==='function'){switchTab('deck');}",
                            null
                        )
                    }
                    if (!videoClient.isConnected || inDeckMode) {
                        waitingOverlay.visibility = View.GONE
                    }
                }

                override fun onReceivedError(
                    view: WebView?,
                    request: WebResourceRequest?,
                    error: WebResourceError?,
                ) {
                    if (request?.isForMainFrame == true && inDeckMode) {
                        mainHandler.postDelayed({
                            if (inDeckMode) loadDeckUrl()
                        }, 1000L)
                    }
                }
            }
        }
        rootLayout.addView(
            deckWebView,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            )
        )

        // 3. Draggable Floating Gear + Auto-Wrapping Studio Popover
        buildFloatingPopoverAndGear()

        // 4. Native Soft-Keyboard Input Dock
        buildKeyboardBar()

        // 5. Waiting / Connection Overlay
        buildWaitingOverlay()

        rootLayout.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ ->
            updateVideoSurfaceLayout()
            applyGearPositionFromRelative()
            if (barExpanded) layoutPopoverNearGear()
        }
    }

    private fun buildFloatingPopoverAndGear() {
        // Smart Auto-Wrapping Popover Card
        floatingBar = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = makeRoundedRect(
                Color.argb(242, 20, 23, 28),
                Color.argb(46, 255, 255, 255),
                dp(1),
                dp(18).toFloat(),
            )
            setPadding(dp(12), dp(10), dp(12), dp(10))
            elevation = dp(12).toFloat()
            visibility = View.GONE
        }

        // Header: FPS badge + Refresh + Close
        val header = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        fpsPillLabel = TextView(this).apply {
            text = "⚡ 60 FPS · H.264"
            setTextColor(Color.rgb(52, 211, 153))
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f)
            typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        }
        header.addView(fpsPillLabel)

        val refreshBtn = makeHeaderIconBtn("↻") { requestManualRefresh() }
        header.addView(
            refreshBtn,
            LinearLayout.LayoutParams(dp(28), dp(28)).apply { marginEnd = dp(6) }
        )
        val closeBtn = makeHeaderIconBtn("✕") { hideFloatingBar() }
        header.addView(closeBtn, LinearLayout.LayoutParams(dp(28), dp(28)))
        floatingBar.addView(
            header,
            LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(28))
        )

        val divider = View(this).apply {
            setBackgroundColor(Color.argb(26, 255, 255, 255))
        }
        floatingBar.addView(
            divider,
            LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(1)).apply {
                topMargin = dp(8)
                bottomMargin = dp(9)
            }
        )

        popoverFlow = FlowWrapLayout(this, hGap = dp(7), vGap = dp(7))
        floatingBar.addView(
            popoverFlow,
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            )
        )

        deckBtn = makePillButton("Stream Deck", Color.rgb(249, 115, 22), Color.WHITE) {
            openStreamDeck()
        }
        hostBtn = makePillButton("Kết nối", Color.argb(30, 255, 255, 255), Color.WHITE) {
            hideFloatingBar()
            showHostPickerDialog()
        }
        rclickBtn = makePillButton("Chuột phải", Color.argb(28, 255, 255, 255), Color.WHITE) {
            rightClickNext = !rightClickNext
            refreshPopoverButtonStates()
        }
        dragBtn = makePillButton("Kéo thả", Color.argb(28, 255, 255, 255), Color.WHITE) {
            dragMode = !dragMode
            refreshPopoverButtonStates()
        }
        trackpadBtn = makePillButton("Trackpad", Color.argb(28, 255, 255, 255), Color.WHITE) {
            trackpadMode = !trackpadMode
            prefs.edit().putBoolean(KEY_TRACKPAD_MODE, trackpadMode).apply()
            refreshPopoverButtonStates()
        }
        fillBtn = makePillButton("Vừa khung", Color.argb(28, 255, 255, 255), Color.WHITE) {
            fillMode = !fillMode
            zoomScale = 1.0f
            panX = 0f
            panY = 0f
            prefs.edit().putBoolean(KEY_FILL_MODE, fillMode).apply()
            updateVideoSurfaceLayout()
            refreshPopoverButtonStates()
        }
        kbdBtn = makePillButton("Bàn phím", Color.argb(28, 255, 255, 255), Color.WHITE) {
            hideFloatingBar()
            showSoftKeyboardBar()
        }

        // Quality profile pills
        val profiles = listOf(
            "ultra_60" to "Ultra",
            "balanced_60" to "Balanced",
            "eco_30" to "Eco",
        )
        for ((id, label) in profiles) {
            qualityButtons[id] = makePillButton(label, Color.argb(28, 255, 255, 255), Color.WHITE) {
                selectVideoProfile(id)
            }
        }

        rootLayout.addView(
            floatingBar,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            )
        )

        // Draggable 44dp AssistiveTouch Gear Button
        val gearSize = dp(44)
        showBarBtn = TextView(this).apply {
            text = "⚙"
            gravity = Gravity.CENTER
            setTextColor(Color.WHITE)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 20f)
            typeface = Typeface.DEFAULT_BOLD
            background = makeCircleDrawable(
                Color.argb(204, 20, 23, 28),
                Color.argb(68, 255, 255, 255),
                dp(1),
            )
            elevation = dp(10).toFloat()
            visibility = View.GONE
        }
        setupGearDragAndClick()
        rootLayout.addView(showBarBtn, FrameLayout.LayoutParams(gearSize, gearSize))

        rebuildPopoverButtons()
    }

    private fun buildKeyboardBar() {
        kbdBar = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = makeRoundedRect(
                Color.argb(246, 20, 23, 28),
                Color.argb(56, 255, 255, 255),
                dp(1),
                dp(16).toFloat(),
            )
            setPadding(dp(10), dp(8), dp(10), dp(8))
            elevation = dp(14).toFloat()
            visibility = View.GONE
        }

        // Quick PC key strip
        val quickScroll = HorizontalScrollView(this).apply {
            isHorizontalScrollBarEnabled = false
        }
        val quickRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        val quickKeys = listOf(
            "Esc" to { sendSpecialKey("esc") },
            "Tab" to { sendSpecialKey("tab") },
            "Ctrl+C" to { sendHotkey("CTRL+C") },
            "Ctrl+V" to { sendHotkey("CTRL+V") },
            "Ctrl+Z" to { sendHotkey("CTRL+Z") },
            "Win" to { sendHotkey("WIN") },
            "Alt+Tab" to { sendHotkey("ALT+TAB") },
            "←" to { sendHotkey("LEFT") },
            "↑" to { sendHotkey("UP") },
            "↓" to { sendHotkey("DOWN") },
            "→" to { sendHotkey("RIGHT") },
            "Del" to { sendHotkey("DEL") },
        )
        for ((label, action) in quickKeys) {
            val chip = makePillButton(label, Color.argb(30, 255, 255, 255), Color.WHITE, action)
            quickRow.addView(
                chip,
                LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT,
                    dp(32),
                ).apply { marginEnd = dp(6) }
            )
        }
        quickScroll.addView(quickRow)
        kbdBar.addView(
            quickScroll,
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            ).apply { bottomMargin = dp(8) }
        )

        // Input row: EditText + Send + Close
        val inputRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        kbdInput = EditText(this).apply {
            hint = "Nhập tiếng Việt hoặc phím cho Windows..."
            setHintTextColor(Color.rgb(138, 145, 158))
            setTextColor(Color.WHITE)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 14f)
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
            imeOptions = EditorInfo.IME_ACTION_SEND or EditorInfo.IME_FLAG_NO_EXTRACT_UI
            background = makeRoundedRect(
                Color.rgb(13, 14, 17),
                Color.argb(46, 255, 255, 255),
                dp(1),
                dp(10).toFloat(),
            )
            setPadding(dp(12), dp(8), dp(12), dp(8))
            setOnEditorActionListener { _, actionId, _ ->
                if (actionId == EditorInfo.IME_ACTION_SEND || actionId == EditorInfo.IME_ACTION_DONE) {
                    flushKeyboardInputAndEnter(sendEnter = true)
                    true
                } else {
                    false
                }
            }
            setOnKeyListener { _, keyCode, event ->
                if (event.action == KeyEvent.ACTION_DOWN) {
                    if (keyCode == KeyEvent.KEYCODE_DEL && text.isNullOrEmpty()) {
                        sendSpecialKey("backspace")
                        return@setOnKeyListener true
                    }
                    if (keyCode == KeyEvent.KEYCODE_ENTER) {
                        flushKeyboardInputAndEnter(sendEnter = true)
                        return@setOnKeyListener true
                    }
                }
                false
            }
            addTextChangedListener(object : TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
                override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {}
                override fun afterTextChanged(s: Editable?) {
                    if (suppressKbdWatcher || s == null) return
                    val str = s.toString()
                    if (str.endsWith("\n")) {
                        val clean = str.trimEnd('\n')
                        if (clean.isNotEmpty()) sendUnicodeText(clean)
                        sendSpecialKey("enter")
                        suppressKbdWatcher = true
                        s.clear()
                        suppressKbdWatcher = false
                    }
                }
            })
        }
        inputRow.addView(
            kbdInput,
            LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply {
                marginEnd = dp(8)
            }
        )

        val sendBtn = makePillButton("Gửi", Color.rgb(249, 115, 22), Color.WHITE) {
            flushKeyboardInputAndEnter(sendEnter = false)
        }
        inputRow.addView(
            sendBtn,
            LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, dp(38)).apply {
                marginEnd = dp(6)
            }
        )
        val bkspBtn = makePillButton("⌫", Color.argb(30, 255, 255, 255), Color.WHITE) {
            if (kbdInput.text.isNotEmpty()) {
                kbdInput.text.delete(kbdInput.text.length - 1, kbdInput.text.length)
            } else {
                sendSpecialKey("backspace")
            }
        }
        inputRow.addView(
            bkspBtn,
            LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, dp(38)).apply {
                marginEnd = dp(6)
            }
        )
        val hideKbdBtn = makeHeaderIconBtn("✕") { hideSoftKeyboardBar() }
        inputRow.addView(hideKbdBtn, LinearLayout.LayoutParams(dp(34), dp(34)))

        kbdBar.addView(
            inputRow,
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            )
        )

        rootLayout.addView(
            kbdBar,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
                Gravity.BOTTOM,
            ).apply {
                leftMargin = dp(12)
                rightMargin = dp(12)
                bottomMargin = dp(12)
            }
        )
    }

    private fun buildWaitingOverlay() {
        waitingOverlay = ScrollView(this).apply {
            setBackgroundColor(Color.rgb(17, 18, 20))
            isFillViewport = true
        }

        val centerWrap = FrameLayout(this).apply {
            setPadding(dp(20), dp(24), dp(20), dp(24))
        }

        val card = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = makeRoundedRect(
                Color.rgb(24, 26, 30),
                Color.argb(28, 255, 255, 255),
                dp(1),
                dp(24).toFloat(),
            )
            setPadding(dp(26), dp(26), dp(26), dp(26))
        }

        val titleRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        dotView = View(this).apply {
            background = makeCircleDrawable(Color.rgb(249, 115, 22), Color.TRANSPARENT, 0)
        }
        titleRow.addView(
            dotView,
            LinearLayout.LayoutParams(dp(12), dp(12)).apply { marginEnd = dp(12) }
        )
        val titleLbl = TextView(this).apply {
            text = "StreamDesk Android Pro"
            setTextColor(Color.rgb(245, 246, 248))
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 23f)
            typeface = Typeface.DEFAULT_BOLD
        }
        titleRow.addView(titleLbl)
        card.addView(titleRow)

        statusLabel = TextView(this).apply {
            text = "Đang chờ kết nối USB (ADB) hoặc Wi-Fi H.264 60 FPS..."
            setTextColor(Color.rgb(249, 115, 22))
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 15f)
            typeface = Typeface.DEFAULT_BOLD
        }
        card.addView(
            statusLabel,
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = dp(14) }
        )

        guideLabel = TextView(this).apply {
            text = "1. Cắm cáp USB (bật USB Debugging) và mở StreamDeskIOS.exe v6.0 trên Windows (tự chạy adb reverse < 2 ms).\n" +
                "2. Hoặc kết nối cùng mạng Wi-Fi 5GHz rồi bấm 'Tìm PC qua Wi-Fi / Nhập IP' bên dưới.\n" +
                "3. Hỗ trợ giải mã phần cứng MediaCodec H.264, S Pen / Stylus, Zoom 4× & Trackpad."
            setTextColor(Color.rgb(156, 163, 175))
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 13.5f)
            setLineSpacing(dp(3).toFloat(), 1f)
        }
        card.addView(
            guideLabel,
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = dp(14) }
        )

        val btnRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
        }
        val usbBtn = Button(this).apply {
            text = "Kết nối USB (ADB)"
            isAllCaps = false
            setTextColor(Color.WHITE)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 14f)
            typeface = Typeface.DEFAULT_BOLD
            background = makeRoundedRect(Color.rgb(249, 115, 22), Color.TRANSPARENT, 0, dp(12).toFloat())
            setOnClickListener {
                saveUsbMode()
                val usbTarget = VideoStreamClient.usbDefaultTarget()
                updateWaitingStatusForTarget(usbTarget)
                deckLoaded = false
                videoClient.switchTarget(usbTarget)
            }
        }
        btnRow.addView(
            usbBtn,
            LinearLayout.LayoutParams(0, dp(46), 1f).apply { marginEnd = dp(8) }
        )

        val wifiBtn = Button(this).apply {
            text = "Tìm PC Wi-Fi / IP"
            isAllCaps = false
            setTextColor(Color.rgb(236, 240, 245))
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 14f)
            typeface = Typeface.DEFAULT_BOLD
            background = makeRoundedRect(
                Color.rgb(35, 38, 44),
                Color.argb(36, 255, 255, 255),
                dp(1),
                dp(12).toFloat(),
            )
            setOnClickListener { showHostPickerDialog() }
        }
        btnRow.addView(wifiBtn, LinearLayout.LayoutParams(0, dp(46), 1f))

        card.addView(
            btnRow,
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = dp(20) }
        )

        val cardLp = FrameLayout.LayoutParams(
            min(dp(480), max(dp(240), resources.displayMetrics.widthPixels - dp(40))),
            ViewGroup.LayoutParams.WRAP_CONTENT,
            Gravity.CENTER,
        )
        centerWrap.addView(card, cardLp)
        waitingOverlay.addView(centerWrap)
        rootLayout.addView(
            waitingOverlay,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            )
        )
    }

    // =========================================================================
    // Host Discovery & Picker Dialog (USB ADB + UDP 8588 LAN Auto-Discovery)
    // =========================================================================

    private fun showHostPickerDialog() {
        val box = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(20), dp(14), dp(20), dp(8))
        }

        val scanLabel = TextView(this).apply {
            text = "🔍 Đang quét máy tính Windows trên mạng LAN (UDP 8588)..."
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f)
            setTextColor(Color.rgb(156, 163, 175))
        }
        box.addView(scanLabel)

        val discoveredContainer = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
        }
        box.addView(
            discoveredContainer,
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = dp(8); bottomMargin = dp(10) }
        )

        val ipInput = EditText(this).apply {
            hint = "IP máy tính Windows (vd: 192.168.1.10)"
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI
            setText(prefs.getString(KEY_WIFI_IP, "") ?: "")
        }
        box.addView(ipInput)

        val pinInput = EditText(this).apply {
            hint = "Mã PIN 6 số trên StreamDesk Windows"
            inputType = InputType.TYPE_CLASS_NUMBER
            setText(prefs.getString(KEY_WIFI_PIN, "") ?: "")
        }
        box.addView(
            pinInput,
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = dp(8) }
        )

        var selectedHttpPort = prefs.getInt(KEY_WIFI_HTTP_PORT, VideoStreamClient.DEFAULT_HTTP_PORT)
        var selectedVidPort = prefs.getInt(KEY_WIFI_VID_PORT, VideoStreamClient.DEFAULT_VIDEO_PORT)

        val dialog = AlertDialog.Builder(this)
            .setTitle("Kết nối StreamDesk Host")
            .setView(box)
            .setNeutralButton("Dùng cáp USB (ADB)") { _, _ ->
                saveUsbMode()
                val usbTarget = VideoStreamClient.usbDefaultTarget()
                updateWaitingStatusForTarget(usbTarget)
                deckLoaded = false
                videoClient.switchTarget(usbTarget)
            }
            .setNegativeButton("Hủy", null)
            .setPositiveButton("Kết nối Wi-Fi") { _, _ ->
                val rawIp = ipInput.text.toString().trim()
                    .removePrefix("http://")
                    .removePrefix("https://")
                    .substringBefore("/")
                    .substringBefore(":")
                val rawPin = pinInput.text.toString().trim()
                if (rawIp.isNotEmpty()) {
                    connectToWifiHost(rawIp, rawPin, selectedHttpPort, selectedVidPort)
                }
            }
            .create()
        dialog.show()

        // Background UDP 8588 LAN discovery
        Thread({
            val hosts = VideoStreamClient.discoverLanHosts(1200)
            mainHandler.post {
                if (!dialog.isShowing) return@post
                discoveredContainer.removeAllViews()
                if (hosts.isEmpty()) {
                    scanLabel.text = "Không tìm thấy PC tự động — hãy nhập IP & mã PIN thủ công:"
                } else {
                    scanLabel.text = "Đã tìm thấy ${hosts.size} máy tính Windows (chạm để chọn):"
                    for (h in hosts) {
                        val ver = if (h.version.isNotEmpty()) " · v${h.version}" else ""
                        val itemBtn = Button(this).apply {
                            text = "🖥 ${h.name} (${h.ip})$ver"
                            isAllCaps = false
                            gravity = Gravity.START or Gravity.CENTER_VERTICAL
                            setPadding(dp(12), dp(8), dp(12), dp(8))
                            setOnClickListener {
                                ipInput.setText(h.ip)
                                selectedHttpPort = h.httpPort
                                selectedVidPort = h.videoPort
                            }
                        }
                        discoveredContainer.addView(
                            itemBtn,
                            LinearLayout.LayoutParams(
                                ViewGroup.LayoutParams.MATCH_PARENT,
                                ViewGroup.LayoutParams.WRAP_CONTENT,
                            ).apply { bottomMargin = dp(4) }
                        )
                    }
                }
            }
        }, "StreamDesk-LanDiscover").start()
    }

    private fun connectToWifiHost(
        ip: String,
        pin: String,
        httpPort: Int = VideoStreamClient.DEFAULT_HTTP_PORT,
        vidPort: Int = VideoStreamClient.DEFAULT_VIDEO_PORT,
    ) {
        saveWifiTarget(ip, pin, httpPort, vidPort)
        val tgt = ConnectionTarget(
            host = ip,
            videoPort = vidPort,
            httpPort = httpPort,
            pin = pin,
            isUsbLoopback = (ip == "127.0.0.1" || ip == "localhost"),
            label = ip,
        )
        deckLoaded = false
        updateWaitingStatusForTarget(tgt)
        videoClient.switchTarget(tgt)
    }

    private fun updateWaitingStatusForTarget(tgt: ConnectionTarget) {
        dotView.background = makeCircleDrawable(Color.rgb(249, 115, 22), Color.TRANSPARENT, 0)
        statusLabel.setTextColor(Color.rgb(249, 115, 22))
        statusLabel.text = if (tgt.isUsbLoopback) {
            "Đang chờ cáp USB (ADB 127.0.0.1:${tgt.videoPort})..."
        } else {
            "Đang kết nối Wi-Fi tới ${tgt.host}:${tgt.videoPort}..."
        }
    }

    // =========================================================================
    // SurfaceHolder.Callback + Video Scaling / Zoom / Pan
    // =========================================================================

    override fun surfaceCreated(holder: SurfaceHolder) {
        decoder.onSurfaceReady(holder.surface)
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
        updateVideoSurfaceLayout()
    }

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        decoder.onSurfaceDestroyed()
    }

    private fun updateVideoSurfaceLayout() {
        val cw = videoContainer.width.toFloat()
        val ch = videoContainer.height.toFloat()
        if (cw <= 1f || ch <= 1f) return

        val aspect = videoWidth.toFloat() / max(videoHeight.toFloat(), 1f)
        val viewAspect = cw / ch

        val drawW: Float
        val drawH: Float
        if (fillMode) {
            if (viewAspect > aspect) {
                drawW = cw
                drawH = cw / aspect
            } else {
                drawH = ch
                drawW = ch * aspect
            }
        } else {
            if (viewAspect > aspect) {
                drawH = ch
                drawW = ch * aspect
            } else {
                drawW = cw
                drawH = cw / aspect
            }
        }

        baseVideoW = max(drawW, 1f)
        baseVideoH = max(drawH, 1f)
        baseVideoX = (cw - baseVideoW) * 0.5f
        baseVideoY = (ch - baseVideoH) * 0.5f

        val lp = videoSurfaceView.layoutParams as FrameLayout.LayoutParams
        val targetW = baseVideoW.roundToInt()
        val targetH = baseVideoH.roundToInt()
        val targetLeft = baseVideoX.roundToInt()
        val targetTop = baseVideoY.roundToInt()
        if (lp.width != targetW || lp.height != targetH || lp.leftMargin != targetLeft || lp.topMargin != targetTop) {
            lp.width = targetW
            lp.height = targetH
            lp.leftMargin = targetLeft
            lp.topMargin = targetTop
            lp.gravity = Gravity.TOP or Gravity.START
            videoSurfaceView.layoutParams = lp
        }
        applyZoomAndPanTransforms()
    }

    private fun applyZoomAndPanTransforms() {
        val cw = videoContainer.width.toFloat()
        val ch = videoContainer.height.toFloat()
        val scaledW = baseVideoW * zoomScale
        val scaledH = baseVideoH * zoomScale
        val maxPanX = max(0f, (scaledW - cw) * 0.5f)
        val maxPanY = max(0f, (scaledH - ch) * 0.5f)
        panX = panX.coerceIn(-maxPanX, maxPanX)
        panY = panY.coerceIn(-maxPanY, maxPanY)

        videoSurfaceView.pivotX = baseVideoW * 0.5f
        videoSurfaceView.pivotY = baseVideoH * 0.5f
        videoSurfaceView.scaleX = zoomScale
        videoSurfaceView.scaleY = zoomScale
        videoSurfaceView.translationX = panX
        videoSurfaceView.translationY = panY
    }

    /**
     * Converts container touch coordinates into normalized [0.0, 1.0] Windows monitor coordinates,
     * accurately reversing Fit/Fill letterboxing AND active 1x-4x zoom & pan transforms.
     */
    private fun normalizedFromContainerPoint(cx: Float, cy: Float): Pair<Float, Float> {
        val centerX = baseVideoX + baseVideoW * 0.5f + panX
        val centerY = baseVideoY + baseVideoH * 0.5f + panY
        val unscaledW = baseVideoW * zoomScale
        val unscaledH = baseVideoH * zoomScale
        val left = centerX - unscaledW * 0.5f
        val top = centerY - unscaledH * 0.5f
        val nx = ((cx - left) / max(unscaledW, 1f)).coerceIn(0f, 1f)
        val ny = ((cy - top) / max(unscaledH, 1f)).coerceIn(0f, 1f)
        return nx to ny
    }

    // =========================================================================
    // Native Touch + S Pen / USI Stylus + Pinch Zoom + Relative Trackpad
    // =========================================================================

    @SuppressLint("ClickableViewAccessibility")
    private fun setupNativeTouchAndStylusHandlers() {
        scaleDetector = ScaleGestureDetector(
            this,
            object : ScaleGestureDetector.SimpleOnScaleGestureListener() {
                override fun onScaleBegin(detector: ScaleGestureDetector): Boolean {
                    isPinching = true
                    return true
                }

                override fun onScale(detector: ScaleGestureDetector): Boolean {
                    val prevScale = zoomScale
                    zoomScale = (zoomScale * detector.scaleFactor).coerceIn(1.0f, 4.0f)
                    if (zoomScale <= 1.02f) {
                        zoomScale = 1.0f
                        panX = 0f
                        panY = 0f
                    } else if (prevScale > 0f) {
                        val factor = zoomScale / prevScale
                        val cx = videoContainer.width * 0.5f
                        val cy = videoContainer.height * 0.5f
                        panX = (panX - (detector.focusX - cx)) * factor + (detector.focusX - cx)
                        panY = (panY - (detector.focusY - cy)) * factor + (detector.focusY - cy)
                    }
                    applyZoomAndPanTransforms()
                    return true
                }

                override fun onScaleEnd(detector: ScaleGestureDetector) {
                    mainHandler.postDelayed({ isPinching = false }, 80L)
                }
            }
        )

        gestureDetector = GestureDetector(
            this,
            object : GestureDetector.SimpleOnGestureListener() {
                override fun onSingleTapConfirmed(e: MotionEvent): Boolean {
                    if (isPinching || stylusDragging || dragMode) return false
                    if (barExpanded) {
                        hideFloatingBar()
                        return true
                    }
                    val (nx, ny) = if (trackpadMode) {
                        cursorNx to cursorNy
                    } else {
                        normalizedFromContainerPoint(e.x, e.y).also {
                            cursorNx = it.first
                            cursorNy = it.second
                        }
                    }
                    flashTapDot(e.x, e.y)
                    val evType = if (rightClickNext) "rightclick" else "click"
                    if (rightClickNext) {
                        rightClickNext = false
                        refreshPopoverButtonStates()
                    }
                    sendPointerEvent(evType, nx, ny)
                    return true
                }

                override fun onDoubleTap(e: MotionEvent): Boolean {
                    if (isPinching || stylusDragging || dragMode) return false
                    val (nx, ny) = if (trackpadMode) {
                        cursorNx to cursorNy
                    } else {
                        normalizedFromContainerPoint(e.x, e.y).also {
                            cursorNx = it.first
                            cursorNy = it.second
                        }
                    }
                    flashTapDot(e.x, e.y)
                    sendPointerEvent("dblclick", nx, ny)
                    return true
                }
            }
        )

        // Stylus & mouse hover tracking (S Pen / USI / Bluetooth mouse)
        touchOverlay.setOnHoverListener { _, ev ->
            when (ev.actionMasked) {
                MotionEvent.ACTION_HOVER_ENTER,
                MotionEvent.ACTION_HOVER_MOVE,
                -> {
                    val (nx, ny) = normalizedFromContainerPoint(ev.x, ev.y)
                    cursorNx = nx
                    cursorNy = ny
                    sendPointerEvent("move", nx, ny)
                    true
                }
                else -> false
            }
        }

        touchOverlay.setOnTouchListener { _, ev ->
            val toolType = ev.getToolType(0)
            // 1. Dedicated S Pen / USI Stylus direct-draw/drag & side-button right-click
            if (toolType == MotionEvent.TOOL_TYPE_STYLUS || toolType == MotionEvent.TOOL_TYPE_ERASER) {
                handleStylusEvent(ev)
                return@setOnTouchListener true
            }

            // 2. Multi-touch pinch-to-zoom (1x-4x) + 2-finger tap (right-click) + 2-finger pan/scroll
            scaleDetector.onTouchEvent(ev)
            if (ev.pointerCount >= 2 || twoFingerDownTime > 0L) {
                handleMultiFingerTouch(ev)
                if (ev.pointerCount >= 2 || isPinching) {
                    return@setOnTouchListener true
                }
            }

            // 3. Single-finger tap / double-tap
            gestureDetector.onTouchEvent(ev)

            // 4. Single-finger drag: Trackpad relative move, Drag mode, or Direct Scroll
            when (ev.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    lastSingleX = ev.x
                    lastSingleY = ev.y
                    activeTouchDrag = false
                    if (dragMode) {
                        val (nx, ny) = if (trackpadMode) cursorNx to cursorNy else normalizedFromContainerPoint(ev.x, ev.y)
                        cursorNx = nx
                        cursorNy = ny
                        sendPointerEvent("mousedown", nx, ny)
                        activeTouchDrag = true
                    }
                }
                MotionEvent.ACTION_MOVE -> {
                    if (!isPinching && ev.pointerCount == 1) {
                        val dx = ev.x - lastSingleX
                        val dy = ev.y - lastSingleY
                        val dist = sqrt(dx * dx + dy * dy)
                        if (dist >= 2.5f) {
                            lastSingleX = ev.x
                            lastSingleY = ev.y
                            if (trackpadMode) {
                                // Smooth accelerated relative trackpad cursor movement
                                val accel = if (dist > dp(14)) 1.85f else 1.30f
                                cursorNx = (cursorNx + (dx * accel) / max(baseVideoW, 1f)).coerceIn(0f, 1f)
                                cursorNy = (cursorNy + (dy * accel) / max(baseVideoH, 1f)).coerceIn(0f, 1f)
                                sendPointerEvent("move", cursorNx, cursorNy)
                            } else if (dragMode) {
                                val (nx, ny) = normalizedFromContainerPoint(ev.x, ev.y)
                                cursorNx = nx
                                cursorNy = ny
                                sendPointerEvent("move", nx, ny)
                            } else {
                                // Direct vertical/horizontal scroll wheel
                                val (nx, ny) = normalizedFromContainerPoint(ev.x, ev.y)
                                if (abs(dy) >= dp(4)) {
                                    sendScrollEvent("scroll", nx, ny, (dy * 4.5f).roundToInt())
                                } else if (abs(dx) >= dp(6)) {
                                    sendScrollEvent("hscroll", nx, ny, (-dx * 4.0f).roundToInt())
                                }
                            }
                        }
                    }
                }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                    if (activeTouchDrag) {
                        activeTouchDrag = false
                        val (nx, ny) = if (trackpadMode) cursorNx to cursorNy else normalizedFromContainerPoint(ev.x, ev.y)
                        sendPointerEvent("mouseup", nx, ny)
                    }
                }
            }
            true
        }
    }

    private fun handleStylusEvent(ev: MotionEvent) {
        val (nx, ny) = normalizedFromContainerPoint(ev.x, ev.y)
        cursorNx = nx
        cursorNy = ny
        val sideBtn = (ev.buttonState and MotionEvent.BUTTON_STYLUS_PRIMARY) != 0
        when (ev.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                flashTapDot(ev.x, ev.y)
                if (sideBtn || rightClickNext) {
                    rightClickNext = false
                    refreshPopoverButtonStates()
                    sendPointerEvent("rightclick", nx, ny)
                    stylusDragging = false
                } else {
                    stylusDragging = true
                    sendPointerEvent("mousedown", nx, ny)
                }
            }
            MotionEvent.ACTION_MOVE -> {
                if (stylusDragging) {
                    sendPointerEvent("move", nx, ny)
                }
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                if (stylusDragging) {
                    stylusDragging = false
                    sendPointerEvent("mouseup", nx, ny)
                }
            }
        }
    }

    private fun handleMultiFingerTouch(ev: MotionEvent) {
        when (ev.actionMasked) {
            MotionEvent.ACTION_POINTER_DOWN -> {
                if (ev.pointerCount == 2) {
                    twoFingerDownTime = System.currentTimeMillis()
                    twoFingerMoved = false
                    lastTwoFingerX = (ev.getX(0) + ev.getX(1)) * 0.5f
                    lastTwoFingerY = (ev.getY(0) + ev.getY(1)) * 0.5f
                    val dx = ev.getX(0) - ev.getX(1)
                    val dy = ev.getY(0) - ev.getY(1)
                    twoFingerStartDist = sqrt(dx * dx + dy * dy)
                    if (activeTouchDrag) {
                        activeTouchDrag = false
                        sendPointerEvent("mouseup", cursorNx, cursorNy)
                    }
                }
            }
            MotionEvent.ACTION_MOVE -> {
                if (ev.pointerCount >= 2 && twoFingerDownTime > 0L) {
                    val mx = (ev.getX(0) + ev.getX(1)) * 0.5f
                    val my = (ev.getY(0) + ev.getY(1)) * 0.5f
                    val dx = mx - lastTwoFingerX
                    val dy = my - lastTwoFingerY
                    val curDist = sqrt(
                        (ev.getX(0) - ev.getX(1)).let { it * it } +
                            (ev.getY(0) - ev.getY(1)).let { it * it }
                    )
                    if (abs(curDist - twoFingerStartDist) > dp(16) || sqrt(dx * dx + dy * dy) > dp(6)) {
                        twoFingerMoved = true
                    }
                    if (zoomScale > 1.02f) {
                        panX += dx
                        panY += dy
                        applyZoomAndPanTransforms()
                    } else if (abs(dy) >= dp(4)) {
                        val (nx, ny) = if (trackpadMode) cursorNx to cursorNy else normalizedFromContainerPoint(mx, my)
                        sendScrollEvent("scroll", nx, ny, (dy * 4.5f).roundToInt())
                    }
                    lastTwoFingerX = mx
                    lastTwoFingerY = my
                }
            }
            MotionEvent.ACTION_POINTER_UP, MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                if (twoFingerDownTime > 0L && ev.pointerCount <= 2) {
                    val dt = System.currentTimeMillis() - twoFingerDownTime
                    if (!twoFingerMoved && dt <= 260L && ev.actionMasked != MotionEvent.ACTION_CANCEL) {
                        val (nx, ny) = if (trackpadMode) cursorNx to cursorNy else normalizedFromContainerPoint(lastTwoFingerX, lastTwoFingerY)
                        flashTapDot(lastTwoFingerX, lastTwoFingerY)
                        sendPointerEvent("rightclick", nx, ny)
                    }
                    twoFingerDownTime = 0L
                }
            }
        }
    }

    private fun flashTapDot(x: Float, y: Float) {
        val half = tapDot.layoutParams.width * 0.5f
        tapDot.x = x - half
        tapDot.y = y - half
        tapDot.alpha = 1f
        tapDot.visibility = View.VISIBLE
        tapDot.animate().cancel()
        tapDot.animate()
            .alpha(0f)
            .setDuration(180L)
            .withEndAction { tapDot.visibility = View.GONE }
            .start()
    }

    // =========================================================================
    // Native Soft Keyboard + Physical Bluetooth/USB/DeX Keyboard Forwarding
    // =========================================================================

    private fun showSoftKeyboardBar() {
        kbdBar.visibility = View.VISIBLE
        kbdBar.bringToFront()
        kbdInput.requestFocus()
        val imm = getSystemService(Context.INPUT_METHOD_SERVICE) as? InputMethodManager
        imm?.showSoftInput(kbdInput, InputMethodManager.SHOW_IMPLICIT)
    }

    private fun hideSoftKeyboardBar() {
        val imm = getSystemService(Context.INPUT_METHOD_SERVICE) as? InputMethodManager
        imm?.hideSoftInputFromWindow(kbdInput.windowToken, 0)
        kbdInput.clearFocus()
        kbdBar.visibility = View.GONE
        applyImmersiveSystemBars()
    }

    private fun updateKeyboardBarBottomMargin() {
        val lp = kbdBar.layoutParams as? FrameLayout.LayoutParams ?: return
        val bottom = max(safeBottom, imeBottom + dp(8))
        if (lp.bottomMargin != bottom || lp.leftMargin != safeLeft || lp.rightMargin != safeRight) {
            lp.leftMargin = safeLeft
            lp.rightMargin = safeRight
            lp.bottomMargin = bottom
            kbdBar.layoutParams = lp
        }
    }

    private fun flushKeyboardInputAndEnter(sendEnter: Boolean) {
        val txt = kbdInput.text?.toString().orEmpty()
        if (txt.isNotEmpty()) {
            sendUnicodeText(txt)
            suppressKbdWatcher = true
            kbdInput.setText("")
            suppressKbdWatcher = false
        }
        if (sendEnter) {
            sendSpecialKey("enter")
        }
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        // Forward physical Bluetooth / USB / Samsung DeX keyboard when viewing native video
        if (videoClient.isConnected && !inDeckMode && kbdBar.visibility != View.VISIBLE) {
            if (event.action == KeyEvent.ACTION_DOWN) {
                if (handleHardwareKeyDown(event)) {
                    return true
                }
            }
        }
        return super.dispatchKeyEvent(event)
    }

    private fun handleHardwareKeyDown(ev: KeyEvent): Boolean {
        val code = ev.keyCode
        if (code == KeyEvent.KEYCODE_BACK ||
            code == KeyEvent.KEYCODE_VOLUME_UP ||
            code == KeyEvent.KEYCODE_VOLUME_DOWN ||
            code == KeyEvent.KEYCODE_POWER
        ) {
            return false
        }
        // Ignore bare modifier presses
        if (KeyEvent.isModifierKey(code)) return false

        val hasCtrl = ev.isCtrlPressed
        val hasAlt = ev.isAltPressed
        val hasMeta = ev.isMetaPressed
        val hasShift = ev.isShiftPressed

        val specialToken = when (code) {
            KeyEvent.KEYCODE_ENTER, KeyEvent.KEYCODE_NUMPAD_ENTER -> "ENTER"
            KeyEvent.KEYCODE_DEL -> "BACKSPACE"
            KeyEvent.KEYCODE_FORWARD_DEL -> "DEL"
            KeyEvent.KEYCODE_ESCAPE -> "ESC"
            KeyEvent.KEYCODE_TAB -> "TAB"
            KeyEvent.KEYCODE_DPAD_UP -> "UP"
            KeyEvent.KEYCODE_DPAD_DOWN -> "DOWN"
            KeyEvent.KEYCODE_DPAD_LEFT -> "LEFT"
            KeyEvent.KEYCODE_DPAD_RIGHT -> "RIGHT"
            KeyEvent.KEYCODE_MOVE_HOME -> "HOME"
            KeyEvent.KEYCODE_MOVE_END -> "END"
            KeyEvent.KEYCODE_PAGE_UP -> "PGUP"
            KeyEvent.KEYCODE_PAGE_DOWN -> "PGDN"
            in KeyEvent.KEYCODE_F1..KeyEvent.KEYCODE_F12 -> "F${code - KeyEvent.KEYCODE_F1 + 1}"
            else -> null
        }

        if (hasCtrl || hasAlt || hasMeta) {
            val parts = ArrayList<String>()
            if (hasCtrl) parts.add("CTRL")
            if (hasAlt) parts.add("ALT")
            if (hasMeta) parts.add("WIN")
            if (hasShift) parts.add("SHIFT")
            val keyTok = specialToken ?: when {
                code in KeyEvent.KEYCODE_A..KeyEvent.KEYCODE_Z ->
                    ('A' + (code - KeyEvent.KEYCODE_A)).toString()
                code in KeyEvent.KEYCODE_0..KeyEvent.KEYCODE_9 ->
                    ('0' + (code - KeyEvent.KEYCODE_0)).toString()
                code == KeyEvent.KEYCODE_SPACE -> "SPACE"
                else -> null
            }
            if (keyTok != null) {
                parts.add(keyTok)
                sendHotkey(parts.joinToString("+"))
                return true
            }
        }

        when (code) {
            KeyEvent.KEYCODE_ENTER, KeyEvent.KEYCODE_NUMPAD_ENTER -> {
                sendSpecialKey("enter"); return true
            }
            KeyEvent.KEYCODE_DEL -> {
                sendSpecialKey("backspace"); return true
            }
            KeyEvent.KEYCODE_ESCAPE -> {
                sendSpecialKey("esc"); return true
            }
            KeyEvent.KEYCODE_TAB -> {
                sendSpecialKey("tab"); return true
            }
            KeyEvent.KEYCODE_SPACE -> {
                sendSpecialKey("space"); return true
            }
        }

        if (specialToken != null) {
            sendHotkey(specialToken)
            return true
        }

        val unicode = ev.unicodeChar
        if (unicode != 0 && !Character.isISOControl(unicode)) {
            sendUnicodeText(String(Character.toChars(unicode)))
            return true
        }
        return false
    }

    // =========================================================================
    // Control Packet Senders (matches src/win_capture.rs handle_touch_input)
    // =========================================================================

    private fun sendPointerEvent(type: String, nx: Float, ny: Float) {
        videoClient.sendTouchJson(
            JSONObject().apply {
                put("type", type)
                put("x", nx.toDouble())
                put("y", ny.toDouble())
            }
        )
    }

    private fun sendScrollEvent(type: String, nx: Float, ny: Float, delta: Int) {
        videoClient.sendTouchJson(
            JSONObject().apply {
                put("type", type)
                put("x", nx.toDouble())
                put("y", ny.toDouble())
                put("delta", delta)
            }
        )
    }

    private fun sendUnicodeText(text: String) {
        videoClient.sendTouchJson(
            JSONObject().apply {
                put("type", "text")
                put("text", text)
            }
        )
    }

    private fun sendSpecialKey(key: String) {
        videoClient.sendTouchJson(
            JSONObject().apply {
                put("type", "key")
                put("key", key)
            }
        )
    }

    private fun sendHotkey(combo: String) {
        videoClient.sendTouchJson(
            JSONObject().apply {
                put("type", "hotkey")
                put("combo", combo)
            }
        )
    }

    private fun sendCurrentClientCaps() {
        val dm = resources.displayMetrics
        val hz = getDisplayRefreshRateHz()
        videoClient.sendClientCaps(
            width = max(dm.widthPixels, dm.heightPixels),
            height = min(dm.widthPixels, dm.heightPixels),
            hz = hz,
            profile = activeProfile,
        )
    }

    private fun getDisplayRefreshRateHz(): Int {
        val rate = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            display?.refreshRate ?: 60f
        } else {
            @Suppress("DEPRECATION")
            windowManager.defaultDisplay?.refreshRate ?: 60f
        }
        return rate.roundToInt().coerceIn(30, 240)
    }

    // =========================================================================
    // Draggable Floating Gear + Smart Non-Clipping Popover Layout
    // =========================================================================

    @SuppressLint("ClickableViewAccessibility")
    private fun setupGearDragAndClick() {
        var downRawX = 0f
        var downRawY = 0f
        var startX = 0f
        var startY = 0f
        var dragging = false

        showBarBtn.setOnTouchListener { v, ev ->
            when (ev.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    downRawX = ev.rawX
                    downRawY = ev.rawY
                    startX = v.x
                    startY = v.y
                    dragging = false
                    v.animate().scaleX(1.08f).scaleY(1.08f).setDuration(100L).start()
                    true
                }
                MotionEvent.ACTION_MOVE -> {
                    val dx = ev.rawX - downRawX
                    val dy = ev.rawY - downRawY
                    if (!dragging && sqrt(dx * dx + dy * dy) > dp(6)) {
                        dragging = true
                    }
                    if (dragging) {
                        val (cx, cy) = clampGearTopLeft(startX + dx, startY + dy)
                        v.x = cx
                        v.y = cy
                        if (barExpanded) layoutPopoverNearGear()
                    }
                    true
                }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                    v.animate().scaleX(1f).scaleY(1f).setDuration(140L).start()
                    if (!dragging && ev.actionMasked == MotionEvent.ACTION_UP) {
                        if (barExpanded) hideFloatingBar() else showFloatingBar()
                    } else if (dragging) {
                        var (fx, fy) = clampGearTopLeft(v.x, v.y)
                        val minX = safeLeft.toFloat()
                        val maxX = max(minX, (rootLayout.width - safeRight - v.width).toFloat())
                        val minY = safeTop.toFloat()
                        val maxY = max(minY, (rootLayout.height - safeBottom - v.height).toFloat())
                        val snap = dp(22).toFloat()
                        if (abs(fx - minX) < snap) fx = minX
                        else if (abs(fx - maxX) < snap) fx = maxX
                        if (abs(fy - minY) < snap) fy = minY
                        else if (abs(fy - maxY) < snap) fy = maxY

                        saveGearRelativeFromTopLeft(fx, fy)
                        v.animate().x(fx).y(fy).setDuration(180L).withEndAction {
                            if (barExpanded) layoutPopoverNearGear()
                        }.start()
                    }
                    true
                }
                else -> false
            }
        }
    }

    private fun clampGearTopLeft(x: Float, y: Float): Pair<Float, Float> {
        val gw = if (showBarBtn.width > 0) showBarBtn.width else dp(44)
        val gh = if (showBarBtn.height > 0) showBarBtn.height else dp(44)
        val minX = safeLeft.toFloat()
        val maxX = max(minX, (rootLayout.width - safeRight - gw).toFloat())
        val minY = safeTop.toFloat()
        val maxY = max(minY, (rootLayout.height - safeBottom - gh).toFloat())
        return x.coerceIn(minX, maxX) to y.coerceIn(minY, maxY)
    }

    private fun applyGearPositionFromRelative() {
        if (rootLayout.width <= 0 || rootLayout.height <= 0) return
        val gw = if (showBarBtn.width > 0) showBarBtn.width else dp(44)
        val gh = if (showBarBtn.height > 0) showBarBtn.height else dp(44)
        val minX = safeLeft.toFloat()
        val maxX = max(minX, (rootLayout.width - safeRight - gw).toFloat())
        val minY = safeTop.toFloat()
        val maxY = max(minY, (rootLayout.height - safeBottom - gh).toFloat())
        showBarBtn.x = minX + (maxX - minX) * gearRelX
        showBarBtn.y = minY + (maxY - minY) * gearRelY
    }

    private fun saveGearRelativeFromTopLeft(x: Float, y: Float) {
        val gw = if (showBarBtn.width > 0) showBarBtn.width else dp(44)
        val gh = if (showBarBtn.height > 0) showBarBtn.height else dp(44)
        val minX = safeLeft.toFloat()
        val maxX = max(minX + 1f, (rootLayout.width - safeRight - gw).toFloat())
        val minY = safeTop.toFloat()
        val maxY = max(minY + 1f, (rootLayout.height - safeBottom - gh).toFloat())
        gearRelX = ((x - minX) / (maxX - minX)).coerceIn(0f, 1f)
        gearRelY = ((y - minY) / (maxY - minY)).coerceIn(0f, 1f)
        prefs.edit()
            .putFloat(KEY_GEAR_REL_X, gearRelX)
            .putFloat(KEY_GEAR_REL_Y, gearRelY)
            .apply()
    }

    private fun rebuildPopoverButtons() {
        popoverFlow.removeAllViews()
        monButtons.clear()

        popoverFlow.addView(deckBtn)
        popoverFlow.addView(hostBtn)

        val cnt = monitorCount.coerceIn(1, 6)
        for (i in 0 until cnt) {
            val active = (i == activeMonitor)
            val btn = makePillButton(
                "Màn ${i + 1}",
                if (active) Color.rgb(10, 132, 255) else Color.argb(28, 255, 255, 255),
                Color.WHITE,
            ) {
                switchTargetDisplay(i)
            }
            monButtons.add(btn)
            popoverFlow.addView(btn)
        }

        for ((_, qBtn) in qualityButtons) {
            popoverFlow.addView(qBtn)
        }

        popoverFlow.addView(rclickBtn)
        popoverFlow.addView(dragBtn)
        popoverFlow.addView(trackpadBtn)
        popoverFlow.addView(fillBtn)
        popoverFlow.addView(kbdBtn)

        refreshPopoverButtonStates()
        if (barExpanded) {
            floatingBar.post { layoutPopoverNearGear() }
        }
    }

    private fun refreshPopoverButtonStates() {
        val idleBg = Color.argb(28, 255, 255, 255)
        val activeAmber = Color.rgb(245, 158, 11)
        val activeBlue = Color.rgb(10, 132, 255)
        val activeGreen = Color.rgb(16, 185, 129)

        setPillBg(rclickBtn, if (rightClickNext) activeAmber else idleBg)
        setPillBg(dragBtn, if (dragMode) activeAmber else idleBg)
        trackpadBtn.text = if (trackpadMode) "Trackpad ✓" else "Chạm trực tiếp"
        setPillBg(trackpadBtn, if (trackpadMode) activeGreen else idleBg)
        fillBtn.text = if (fillMode) "Tràn màn" else "Vừa khung"
        setPillBg(fillBtn, if (fillMode) activeBlue else idleBg)

        for ((id, btn) in qualityButtons) {
            setPillBg(btn, if (id == activeProfile) activeBlue else idleBg)
        }

        showBarBtn.background = if (barExpanded) {
            makeCircleDrawable(Color.argb(242, 249, 115, 22), Color.argb(120, 255, 255, 255), dp(1))
        } else {
            makeCircleDrawable(Color.argb(200, 20, 23, 28), Color.argb(68, 255, 255, 255), dp(1))
        }
    }

    private fun layoutPopoverNearGear() {
        val rw = rootLayout.width
        val rh = rootLayout.height
        if (rw <= 0 || rh <= 0) return

        val safeW = max(dp(220), rw - safeLeft - safeRight)
        val maxPanelW = min(dp(420), safeW - dp(8))
        floatingBar.measure(
            View.MeasureSpec.makeMeasureSpec(maxPanelW, View.MeasureSpec.AT_MOST),
            View.MeasureSpec.makeMeasureSpec(rh - safeTop - safeBottom, View.MeasureSpec.AT_MOST),
        )
        val panelW = floatingBar.measuredWidth.coerceAtMost(maxPanelW)
        val panelH = floatingBar.measuredHeight

        val lp = floatingBar.layoutParams as FrameLayout.LayoutParams
        if (lp.width != panelW) {
            lp.width = panelW
            floatingBar.layoutParams = lp
        }

        val gx = showBarBtn.x
        val gy = showBarBtn.y
        val gw = if (showBarBtn.width > 0) showBarBtn.width.toFloat() else dp(44).toFloat()
        val gh = if (showBarBtn.height > 0) showBarBtn.height.toFloat() else dp(44).toFloat()
        val gap = dp(10).toFloat()
        val safeBotY = (rh - safeBottom).toFloat()
        val safeRightX = (rw - safeRight).toFloat()

        val y = when {
            safeBotY - (gy + gh + gap) >= panelH -> gy + gh + gap
            (gy - gap) - safeTop >= panelH -> gy - gap - panelH
            else -> (gy + gh * 0.5f - panelH * 0.5f).coerceIn(safeTop.toFloat(), max(safeTop.toFloat(), safeBotY - panelH))
        }
        val rawX = if (gx + gw * 0.5f > rw * 0.5f) gx + gw - panelW else gx
        val x = rawX.coerceIn(safeLeft.toFloat(), max(safeLeft.toFloat(), safeRightX - panelW))

        floatingBar.x = x
        floatingBar.y = y
    }

    private fun showFloatingBar() {
        barExpanded = true
        refreshPopoverButtonStates()
        floatingBar.visibility = View.VISIBLE
        floatingBar.bringToFront()
        showBarBtn.bringToFront()
        layoutPopoverNearGear()
        floatingBar.alpha = 0f
        floatingBar.scaleX = 0.94f
        floatingBar.scaleY = 0.94f
        floatingBar.animate().alpha(1f).scaleX(1f).scaleY(1f).setDuration(180L).start()
    }

    private fun hideFloatingBar() {
        barExpanded = false
        refreshPopoverButtonStates()
        floatingBar.animate().alpha(0f).scaleX(0.94f).scaleY(0.94f).setDuration(140L)
            .withEndAction {
                if (!barExpanded) floatingBar.visibility = View.GONE
            }.start()
    }

    // =========================================================================
    // Mode Switching (Native 60 FPS Video <-> Stream Deck WebView)
    // =========================================================================

    private fun openStreamDeck() {
        inDeckMode = true
        barExpanded = false
        hideSoftKeyboardBar()
        videoClient.sendPaused(true)
        videoContainer.visibility = View.GONE
        floatingBar.visibility = View.GONE
        showBarBtn.visibility = View.GONE
        waitingOverlay.visibility = View.GONE
        deckWebView.visibility = View.VISIBLE
        if (!deckLoaded) {
            loadDeckUrl()
        } else {
            deckWebView.evaluateJavascript("if(typeof switchTab==='function'){switchTab('deck');}", null)
        }
    }

    private fun showNativeMonitorView() {
        inDeckMode = false
        deckWebView.visibility = View.GONE
        waitingOverlay.visibility = View.GONE
        videoContainer.visibility = View.VISIBLE
        showBarBtn.visibility = View.VISIBLE
        applyGearPositionFromRelative()
        updateVideoSurfaceLayout()
        decoder.requestRecovery(sendIdrRequest = false)
        videoClient.sendPaused(false)
        if (!barExpanded) {
            showFloatingBar()
        }
    }

    private fun isAllowedDeckHost(host: String?): Boolean {
        if (host.isNullOrBlank()) return false
        val h = host.trim().lowercase()
        if (h == "127.0.0.1" || h == "localhost" || h == "::1") return true
        val targetHost = videoClient.target.host.trim().lowercase()
        return targetHost.isNotEmpty() && h == targetHost
    }

    private fun loadDeckUrl() {
        deckLoaded = true
        val tgt = videoClient.target
        if (tgt.isUsbLoopback) {
            deckWebView.loadUrl("http://127.0.0.1:${tgt.httpPort}/?usb=1&native=1&android=1")
            return
        }
        val cleanDeckUrl = "http://${tgt.host}:${tgt.httpPort}/?native=1&android=1"
        if (tgt.pin.isEmpty()) {
            deckWebView.loadUrl(cleanDeckUrl)
            return
        }
        // Authenticate via POST /api/auth to receive HttpOnly sd_session cookie instead of leaking ?pin= in URL
        val origin = "http://${tgt.host}:${tgt.httpPort}"
        Thread({
            try {
                val conn = (URL("$origin/api/auth").openConnection() as HttpURLConnection).apply {
                    requestMethod = "POST"
                    connectTimeout = 3500
                    readTimeout = 3500
                    doOutput = true
                    setRequestProperty("Content-Type", "application/json")
                }
                val body = JSONObject().put("pin", tgt.pin).toString().toByteArray(Charsets.UTF_8)
                conn.outputStream.use { it.write(body) }
                val setCookies = conn.headerFields["Set-Cookie"] ?: conn.headerFields["set-cookie"]
                if (!setCookies.isNullOrEmpty()) {
                    val cm = CookieManager.getInstance()
                    cm.setAcceptCookie(true)
                    for (rawCookie in setCookies) {
                        cm.setCookie(origin, rawCookie)
                    }
                    cm.flush()
                }
                conn.disconnect()
            } catch (_: Exception) {
            }
            mainHandler.post {
                if (inDeckMode || !videoClient.isConnected) {
                    deckWebView.loadUrl(cleanDeckUrl)
                }
            }
        }, "StreamDesk-WebAuth").apply {
            isDaemon = true
            start()
        }
    }

    private fun switchTargetDisplay(idx: Int) {
        activeMonitor = idx.coerceAtLeast(0)
        rebuildPopoverButtons()
        decoder.requestRecovery(sendIdrRequest = false)
        videoClient.sendSwitchMonitor(activeMonitor)
    }

    private fun selectVideoProfile(profileId: String) {
        activeProfile = profileId
        prefs.edit().putString(KEY_VIDEO_PROFILE, profileId).apply()
        refreshPopoverButtonStates()
        if (videoClient.isConnected) {
            sendCurrentClientCaps()
        }
    }

    private fun requestManualRefresh() {
        decoder.requestRecovery(sendIdrRequest = true)
    }

    // =========================================================================
    // JS Bridge for Embedded Stream Deck WebView (window.StreamDeskAndroid)
    // =========================================================================

    inner class StreamDeskJsBridge {
        @JavascriptInterface
        fun showNativeVideo() {
            showNativeVideo(true)
        }

        @JavascriptInterface
        fun showNativeVideo(show: Boolean) {
            mainHandler.post {
                if (show && videoClient.isConnected) {
                    showNativeMonitorView()
                } else if (!show) {
                    openStreamDeck()
                }
            }
        }

        @JavascriptInterface
        fun setVideoProfile(id: String) {
            mainHandler.post { selectVideoProfile(id) }
        }

        @JavascriptInterface
        fun setTargetDisplay(idx: Int) {
            mainHandler.post { switchTargetDisplay(idx) }
        }

        @JavascriptInterface
        fun requestRefresh() {
            mainHandler.post { requestManualRefresh() }
        }

        @JavascriptInterface
        fun connectHost(ip: String, pin: String) {
            mainHandler.post {
                val cleanIp = ip.trim()
                if (cleanIp.isNotEmpty()) {
                    connectToWifiHost(cleanIp, pin.trim())
                }
            }
        }
    }

    // =========================================================================
    // VideoStreamClient.Listener Callbacks
    // =========================================================================

    override fun onSessionStarting(target: ConnectionTarget) {
        decoder.onSessionStarting()
    }

    override fun onConnected(target: ConnectionTarget) {
        sendCurrentClientCaps()
        mainHandler.post {
            dotView.background = makeCircleDrawable(Color.rgb(34, 197, 94), Color.TRANSPARENT, 0)
            statusLabel.setTextColor(Color.rgb(34, 197, 94))
            statusLabel.text = "Đã kết nối ${target.label} H.264 60 FPS!"
            showNativeMonitorView()
        }
    }

    override fun onDisconnected(reason: String) {
        decoder.requestRecovery(sendIdrRequest = false)
        mainHandler.post {
            lastRttMs = -1L
            if (!inDeckMode) {
                barExpanded = false
                hideSoftKeyboardBar()
                videoContainer.visibility = View.GONE
                floatingBar.visibility = View.GONE
                showBarBtn.visibility = View.GONE
                waitingOverlay.visibility = View.VISIBLE
                dotView.background = makeCircleDrawable(Color.rgb(249, 115, 22), Color.TRANSPARENT, 0)
                statusLabel.setTextColor(Color.rgb(249, 115, 22))
                statusLabel.text = reason
            }
        }
    }

    override fun onAuthFailed(message: String) {
        mainHandler.post {
            barExpanded = false
            hideSoftKeyboardBar()
            videoContainer.visibility = View.GONE
            floatingBar.visibility = View.GONE
            showBarBtn.visibility = View.GONE
            waitingOverlay.visibility = View.VISIBLE
            dotView.background = makeCircleDrawable(Color.rgb(239, 68, 68), Color.TRANSPARENT, 0)
            statusLabel.setTextColor(Color.rgb(248, 113, 113))
            statusLabel.text = message
        }
    }

    override fun onVideoConfig(width: Int, height: Int, sps: ByteArray, pps: ByteArray) {
        decoder.onConfig(width, height, sps, pps)
    }

    override fun onH264AccessUnit(avccBuf: ByteArray, length: Int) {
        decoder.onAccessUnit(avccBuf, length)
    }

    override fun onMonitorInfo(count: Int, activeIndex: Int, width: Int, height: Int) {
        mainHandler.post {
            monitorCount = count.coerceAtLeast(1)
            activeMonitor = activeIndex.coerceIn(0, monitorCount - 1)
            if (width > 0 && height > 0) {
                videoWidth = width
                videoHeight = height
                updateVideoSurfaceLayout()
            }
            rebuildPopoverButtons()
        }
    }

    override fun onRttMeasured(rttMs: Long) {
        lastRttMs = rttMs
    }

    // =========================================================================
    // Compact UI Helpers + FlowWrapLayout
    // =========================================================================

    private fun dp(value: Int): Int =
        ceil(value * resources.displayMetrics.density).toInt()

    private fun makeRoundedRect(fill: Int, stroke: Int, strokePx: Int, radius: Float): GradientDrawable {
        return GradientDrawable().apply {
            shape = GradientDrawable.RECTANGLE
            cornerRadius = radius
            setColor(fill)
            if (strokePx > 0) setStroke(strokePx, stroke)
        }
    }

    private fun makeCircleDrawable(fill: Int, stroke: Int, strokePx: Int): GradientDrawable {
        return GradientDrawable().apply {
            shape = GradientDrawable.OVAL
            setColor(fill)
            if (strokePx > 0) setStroke(strokePx, stroke)
        }
    }

    private fun makePillButton(label: String, bg: Int, fg: Int, onClick: () -> Unit): TextView {
        return TextView(this).apply {
            text = label
            gravity = Gravity.CENTER
            setTextColor(fg)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 12.5f)
            typeface = Typeface.DEFAULT_BOLD
            setPadding(dp(12), dp(7), dp(12), dp(7))
            minHeight = dp(34)
            background = makeRoundedRect(bg, Color.argb(36, 255, 255, 255), dp(1), dp(11).toFloat())
            setOnClickListener { onClick() }
        }
    }

    private fun setPillBg(view: TextView, bg: Int) {
        view.background = makeRoundedRect(bg, Color.argb(36, 255, 255, 255), dp(1), dp(11).toFloat())
    }

    private fun makeHeaderIconBtn(symbol: String, onClick: () -> Unit): TextView {
        return TextView(this).apply {
            text = symbol
            gravity = Gravity.CENTER
            setTextColor(Color.rgb(228, 232, 238))
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f)
            typeface = Typeface.DEFAULT_BOLD
            background = makeCircleDrawable(Color.argb(32, 255, 255, 255), Color.TRANSPARENT, 0)
            setOnClickListener { onClick() }
        }
    }

    /**
     * Lightweight flow-wrapping container so popover pills wrap cleanly into neat rows
     * across any phone portrait, landscape, foldable, or tablet screen with zero clipping.
     */
    private class FlowWrapLayout(
        context: Context,
        private val hGap: Int,
        private val vGap: Int,
    ) : ViewGroup(context) {

        override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
            val maxW = MeasureSpec.getSize(widthMeasureSpec)
            val widthMode = MeasureSpec.getMode(widthMeasureSpec)
            val usableW = if (widthMode == MeasureSpec.UNSPECIFIED) Int.MAX_VALUE else maxW

            var curX = 0
            var curY = 0
            var rowH = 0
            var maxRowW = 0

            for (i in 0 until childCount) {
                val child = getChildAt(i)
                if (child.visibility == View.GONE) continue
                measureChild(
                    child,
                    MeasureSpec.makeMeasureSpec(usableW, MeasureSpec.AT_MOST),
                    MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED),
                )
                val cw = child.measuredWidth
                val ch = child.measuredHeight
                if (curX > 0 && curX + cw > usableW) {
                    maxRowW = max(maxRowW, curX - hGap)
                    curX = 0
                    curY += rowH + vGap
                    rowH = 0
                }
                curX += cw + hGap
                rowH = max(rowH, ch)
            }
            if (curX > 0) {
                maxRowW = max(maxRowW, curX - hGap)
            }
            val totalH = curY + rowH
            val finalW = if (widthMode == MeasureSpec.EXACTLY) maxW else min(maxRowW, usableW)
            setMeasuredDimension(finalW, totalH)
        }

        override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
            val usableW = r - l
            var curX = 0
            var curY = 0
            var rowH = 0

            for (i in 0 until childCount) {
                val child = getChildAt(i)
                if (child.visibility == View.GONE) continue
                val cw = child.measuredWidth
                val ch = child.measuredHeight
                if (curX > 0 && curX + cw > usableW) {
                    curX = 0
                    curY += rowH + vGap
                    rowH = 0
                }
                child.layout(curX, curY, curX + cw, curY + ch)
                curX += cw + hGap
                rowH = max(rowH, ch)
            }
        }
    }
}
