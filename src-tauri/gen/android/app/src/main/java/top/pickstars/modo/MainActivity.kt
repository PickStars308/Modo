package top.pickstars.modo

import android.os.Bundle
import androidx.activity.enableEdgeToEdge
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat

import android.webkit.WebView
import android.content.Intent
import android.os.Build
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature

class MainActivity : TauriActivity() {
  private var mediaWebView: WebView? = null
  private val notificationPermission = registerForActivityResult(
    androidx.activity.result.contract.ActivityResultContracts.RequestPermission()
  ) { resyncMedia() }
  private fun resyncMedia() {
    mediaWebView?.post { mediaWebView?.evaluateJavascript("window.dispatchEvent(new Event('modo-system-media-sync'))", null) }
  }
  private fun ensureNotificationPermission() {
    if (Build.VERSION.SDK_INT < 33) return
    if (androidx.core.content.ContextCompat.checkSelfPermission(this, android.Manifest.permission.POST_NOTIFICATIONS) == android.content.pm.PackageManager.PERMISSION_GRANTED) return
    val preferences = getSharedPreferences("media-permission", MODE_PRIVATE)
    if (!preferences.getBoolean("requested", false)) {
      preferences.edit().putBoolean("requested", true).apply()
      notificationPermission.launch(android.Manifest.permission.POST_NOTIFICATIONS)
    }
  }
  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    mediaWebView = webView
    if (!WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) return
    WebViewCompat.addWebMessageListener(webView, "ModoSystemMedia", setOf("https://tauri.localhost", "http://tauri.localhost", "http://localhost:1420", "http://127.0.0.1:1420")) { _, message, _, isMainFrame, _ ->
      if (isMainFrame) {
        val raw = message.data
        if (raw != null && raw.length < 16384) {
          try {
            val state = org.json.JSONObject(raw)
            if (!state.optBoolean("active")) stopService(Intent(this, SystemMediaService::class.java))
            else {
              if (state.optBoolean("playing")) ensureNotificationPermission()
              val intent = Intent(this, SystemMediaService::class.java).putExtra("state", raw)
              if (state.optBoolean("playing") && Build.VERSION.SDK_INT >= 26) startForegroundService(intent) else startService(intent)
            }
          } catch (error: Exception) { android.util.Log.w("ModoMedia", "Unable to update system playback", error) }
        }
      }
    }
    SystemMediaService.dispatch = { action, position ->
      webView.post {
        webView.onResume()
        webView.evaluateJavascript("window.dispatchEvent(new CustomEvent('modo-system-media', {detail:{action:'" + action + "',position:" + position + "}}))", null)
      }
    }
  }
  override fun onDestroy() {
    mediaWebView = null
    SystemMediaService.dispatch = null
    stopService(Intent(this, SystemMediaService::class.java))
    super.onDestroy()
  }
  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
  }

  override fun onResume() {
    super.onResume()
    hideSystemBars()
  }

  override fun onWindowFocusChanged(hasFocus: Boolean) {
    super.onWindowFocusChanged(hasFocus)
    if (hasFocus) hideSystemBars()
  }

  private fun hideSystemBars() {
    WindowCompat.setDecorFitsSystemWindows(window, false)
    val controller = WindowInsetsControllerCompat(window, window.decorView)
    controller.hide(WindowInsetsCompat.Type.statusBars())
    controller.systemBarsBehavior =
      WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
  }
}
