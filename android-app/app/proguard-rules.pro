# Keep WebView JavascriptInterface class & all annotated methods under R8 minification
-keep class com.benwork.streamdesk.MainActivity$StreamDeskJsBridge {
    @android.webkit.JavascriptInterface <methods>;
}
-keepclassmembers class com.benwork.streamdesk.MainActivity$StreamDeskJsBridge {
    @android.webkit.JavascriptInterface <methods>;
}
-keepattributes *Annotation*
