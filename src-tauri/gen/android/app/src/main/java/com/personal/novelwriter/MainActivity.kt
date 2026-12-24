package com.personal.novelwriter

import android.content.res.Configuration
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.view.View
import android.webkit.WebView
import androidx.activity.OnBackPressedCallback
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat

class MainActivity : TauriActivity() {
  override val handleBackNavigation: Boolean = false
  private var appWebView: WebView? = null

  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    appWebView = webView
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    val systemDark = (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) ==
      Configuration.UI_MODE_NIGHT_YES
    val initColor = Color.parseColor(if (systemDark) "#1C1C1E" else "#FBFBFD")
    enableEdgeToEdge(
      statusBarStyle = if (systemDark) {
        SystemBarStyle.dark(initColor)
      } else {
        SystemBarStyle.light(initColor, initColor)
      },
      navigationBarStyle = if (systemDark) {
        SystemBarStyle.dark(initColor)
      } else {
        SystemBarStyle.light(initColor, initColor)
      }
    )
    super.onCreate(savedInstanceState)
    applySystemBarTheme(systemDark)

    onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
      override fun handleOnBackPressed() {
        val wv = appWebView
        if (wv == null) {
          moveTaskToBack(true)
          return
        }
        wv.evaluateJavascript(
          "(function(){ return window.__handleAndroidBack ? window.__handleAndroidBack() : 'exit'; })()"
        ) { result ->
          if (result == "\"exit\"") {
            moveTaskToBack(true)
          }
        }
      }
    })

    val contentView: View = findViewById(android.R.id.content)
    ViewCompat.setOnApplyWindowInsetsListener(contentView) { view, windowInsets ->
      val insets = windowInsets.getInsets(
        WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.ime()
      )
      view.setPadding(insets.left, insets.top, insets.right, insets.bottom)
      WindowInsetsCompat.CONSUMED
    }
  }

  fun applySystemBarTheme(isDark: Boolean) {
    runOnUiThread {
      val bgColor = Color.parseColor(if (isDark) "#1C1C1E" else "#FBFBFD")
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
        window.isStatusBarContrastEnforced = false
        window.isNavigationBarContrastEnforced = false
      }
      window.decorView.setBackgroundColor(bgColor)
      findViewById<View>(android.R.id.content)?.setBackgroundColor(bgColor)
      @Suppress("DEPRECATION")
      window.statusBarColor = bgColor
      @Suppress("DEPRECATION")
      window.navigationBarColor = bgColor

      val controller = WindowInsetsControllerCompat(window, window.decorView)
      controller.isAppearanceLightStatusBars = !isDark
      controller.isAppearanceLightNavigationBars = !isDark
    }
  }
}
