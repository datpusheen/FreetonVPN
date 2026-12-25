package dev.freeton.vpn.captcha

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Intent
import android.graphics.Color
import android.net.Uri
import android.os.Bundle
import android.webkit.JavascriptInterface
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicReference

/**
 * Origin-whitelisted in-app Proton CAPTCHA verification modal.
 * Only allows navigation to Proton verification hosts and captures postMessage tokens safely.
 */
class CaptchaWebViewActivity : Activity() {
    private var webView: WebView? = null
    private var completed = false

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val rawUrl = intent.getStringExtra(EXTRA_URL).orEmpty()
        if (!isAllowedCaptchaUrl(rawUrl)) {
            deliverResult(null)
            return
        }

        val view = WebView(this).apply {
            setBackgroundColor(Color.parseColor("#101419"))
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            settings.allowFileAccess = false
            settings.allowContentAccess = false
            addJavascriptInterface(TokenBridge(), "FreetonCaptchaBridge")
            webViewClient = object : WebViewClient() {
                override fun shouldOverrideUrlLoading(
                    view: WebView?,
                    request: WebResourceRequest?,
                ): Boolean {
                    val target = request?.url?.toString() ?: return true
                    return !isAllowedCaptchaUrl(target)
                }

                override fun onPageFinished(view: WebView?, url: String?) {
                    super.onPageFinished(view, url)
                    if (url != null && isAllowedCaptchaUrl(url)) {
                        view?.evaluateJavascript(CAPTCHA_CAPTURE_SCRIPT, null)
                    }
                }
            }
            loadUrl(rawUrl)
        }
        webView = view
        setContentView(view)
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        deliverResult(null)
    }

    override fun onDestroy() {
        webView?.destroy()
        webView = null
        if (!completed) {
            deliverResult(null)
        }
        super.onDestroy()
    }

    private fun deliverResult(token: String?) {
        if (completed) return
        completed = true
        pendingTokenRef.set(token?.takeIf { it.isNotBlank() })
        pendingLatchRef.getAndSet(null)?.countDown()
        finish()
    }

    private inner class TokenBridge {
        @JavascriptInterface
        fun onToken(raw: String?) {
            val trimmed = raw?.trim().orEmpty()
            if (trimmed.length in 20..8192 && !trimmed.startsWith("http", ignoreCase = true)) {
                runOnUiThread { deliverResult(trimmed) }
            }
        }
    }

    companion object {
        const val EXTRA_URL = "captcha_url"
        private val pendingTokenRef = AtomicReference<String?>(null)
        private val pendingLatchRef = AtomicReference<CountDownLatch?>(null)

        val ALLOWED_HOSTS = setOf(
            "verify.proton.me",
            "account.proton.me",
            "account.protonvpn.com",
        )

        private val CAPTCHA_CAPTURE_SCRIPT = """
            (() => {
              if (window !== window.top) return;
              if (window.__freetonCaptchaCaptureInstalled) return;
              window.__freetonCaptchaCaptureInstalled = true;
              const ALLOWED_ORIGIN_RE = /^https:\/\/([a-z0-9-]+\.)*(proton\.me|protonvpn\.com)$/i;
              const TOKEN_KEYS = ["Token","token","verificationToken","HumanVerificationToken","humanVerificationToken"];
              let lastSent = "";
              const forward = (value) => {
                if (typeof value !== "string") return;
                const trimmed = value.trim();
                if (value.length < 20 || value.length > 8192 || trimmed.length < 20 || /^https?:\/\//i.test(trimmed)) return;
                if (value === lastSent) return;
                lastSent = value;
                try { window.FreetonCaptchaBridge?.onToken(value); } catch (_) {}
              };
              window.addEventListener("message", (event) => {
                if (typeof event.origin !== "string" || !ALLOWED_ORIGIN_RE.test(event.origin)) return;
                const data = event.data;
                if (typeof data === "string") {
                  const trimmed = data.trim();
                  if (trimmed.startsWith("{")) {
                    try {
                      const parsed = JSON.parse(trimmed);
                      if (parsed && typeof parsed === "object") {
                        for (const key of TOKEN_KEYS) forward(parsed[key]);
                      }
                    } catch (_) {}
                  } else {
                    forward(data);
                  }
                } else if (data && typeof data === "object") {
                  for (const key of TOKEN_KEYS) forward(data[key]);
                }
              });
            })();
        """.trimIndent()

        fun isAllowedCaptchaUrl(rawUrl: String): Boolean {
            val uri = runCatching { Uri.parse(rawUrl.trim()) }.getOrNull() ?: return false
            if (!"https".equals(uri.scheme, ignoreCase = true)) return false
            val host = uri.host?.lowercase() ?: return false
            return host in ALLOWED_HOSTS
        }

        fun solveBlocking(activity: Activity, url: String, timeoutSeconds: Long = 300): String {
            if (!isAllowedCaptchaUrl(url)) return ""
            pendingTokenRef.set(null)
            val latch = CountDownLatch(1)
            pendingLatchRef.set(latch)
            activity.runOnUiThread {
                val intent = Intent(activity, CaptchaWebViewActivity::class.java).apply {
                    putExtra(EXTRA_URL, url)
                }
                activity.startActivity(intent)
            }
            latch.await(timeoutSeconds, TimeUnit.SECONDS)
            return pendingTokenRef.getAndSet(null).orEmpty()
        }
    }
}
