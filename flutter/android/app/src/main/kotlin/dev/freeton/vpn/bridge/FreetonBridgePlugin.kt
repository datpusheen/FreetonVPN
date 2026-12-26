package dev.freeton.vpn.bridge

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.net.VpnService
import android.os.Build
import android.os.Handler
import android.os.Looper
import androidx.core.content.ContextCompat
import dev.freeton.vpn.captcha.CaptchaWebViewActivity
import dev.freeton.vpn.vpn.FreetonVpnService
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.EventChannel
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import org.json.JSONObject
import java.util.Locale
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Flutter plugin wiring `MethodChannel("dev.freeton.vpn/bridge")` and
 * `EventChannel("dev.freeton.vpn/events")` to `libfreeton_android.so` via JNI.
 */
class FreetonBridgePlugin(
    private val activity: Activity,
    private val onPickConf: (String) -> Unit,
    private val onShareConf: (String, String) -> Boolean,
    private val onInstallApk: (String) -> String?,
) : MethodChannel.MethodCallHandler, EventChannel.StreamHandler, NativeHostCallback {
    private val mainHandler = Handler(Looper.getMainLooper())
    private val credentialStore = AndroidCredentialStore(activity.applicationContext)
    private var eventSink: EventChannel.EventSink? = null
    private var started = false

    private var pendingVpnLatch: CountDownLatch? = null
    private val pendingVpnGranted = AtomicBoolean(false)

    fun attach(flutterEngine: FlutterEngine) {
        val messenger = flutterEngine.dartExecutor.binaryMessenger
        MethodChannel(messenger, METHOD_CHANNEL).setMethodCallHandler(this)
        EventChannel(messenger, EVENT_CHANNEL).setStreamHandler(this)
    }

    fun onVpnPermissionResult(granted: Boolean) {
        pendingVpnGranted.set(granted)
        pendingVpnLatch?.countDown()
        pendingVpnLatch = null
    }

    fun deliverImportedConf(kind: String, content: String) {
        val cmd = JSONObject()
            .put("type", "import_conf_content")
            .put("kind", kind)
            .put("content", content)
            .toString()
        runCatching { FreetonNativeBridge.nativeSendCommand(cmd) }
    }

    override fun onListen(arguments: Any?, events: EventChannel.EventSink?) {
        eventSink = events
    }

    override fun onCancel(arguments: Any?) {
        eventSink = null
    }

    override fun onMethodCall(call: MethodCall, result: MethodChannel.Result) {
        when (call.method) {
            "start" -> {
                startEngine()
                result.success(null)
            }
            "sendCommand" -> {
                val cmdJson = call.arguments as? String
                if (cmdJson == null) {
                    result.error("INVALID_ARG", "Expected JSON string command", null)
                    return
                }
                if (!started) {
                    startEngine()
                }
                val rc = runCatching { FreetonNativeBridge.nativeSendCommand(cmdJson) }.getOrDefault(-1)
                if (rc == 0) {
                    result.success(null)
                } else {
                    result.error("BRIDGE_SEND_FAILED", "nativeSendCommand returned $rc", null)
                }
            }
            "restart" -> {
                runCatching { FreetonNativeBridge.nativeShutdown() }
                started = false
                startEngine()
                result.success(null)
            }
            "dispose" -> {
                runCatching { FreetonNativeBridge.nativeShutdown() }
                started = false
                result.success(null)
            }
            else -> result.notImplemented()
        }
    }

    private fun startEngine() {
        if (started) return
        if (!FreetonNativeBridge.ensureLoaded()) {
            onBridgeEvent(
                JSONObject()
                    .put("type", "error")
                    .put("command", "start")
                    .put("message", "Không nạp được thư viện lõi Android (libfreeton_android.so).")
                    .toString(),
            )
            return
        }
        val cacheDir = activity.filesDir.absolutePath
        val rc = FreetonNativeBridge.nativeInit(this, cacheDir, "mobile")
        started = rc == 0
        if (!started) {
            onBridgeEvent(
                JSONObject()
                    .put("type", "error")
                    .put("command", "start")
                    .put("message", "Không thể khởi tạo engine VPN (mã $rc).")
                    .toString(),
            )
        }
    }

    override fun onBridgeEvent(eventJson: String) {
        mainHandler.post {
            eventSink?.success(eventJson)
        }
    }

    override fun credGet(service: String, username: String): String? =
        credentialStore.get(service, username)

    override fun credSet(service: String, username: String, value: String): Boolean =
        credentialStore.set(service, username, value)

    override fun credDelete(service: String, username: String): Boolean =
        credentialStore.delete(service, username)

    override fun tunnelConnect(specJson: String): String {
        val prepareIntent = VpnService.prepare(activity)
        if (prepareIntent != null) {
            val latch = CountDownLatch(1)
            pendingVpnGranted.set(false)
            pendingVpnLatch = latch
            mainHandler.post {
                runCatching {
                    activity.startActivityForResult(prepareIntent, REQ_VPN_PERMISSION)
                }.onFailure {
                    pendingVpnLatch?.countDown()
                    pendingVpnLatch = null
                }
            }
            latch.await(120, TimeUnit.SECONDS)
            if (!pendingVpnGranted.get()) {
                return JSONObject()
                    .put("ok", false)
                    .put("code", "PERMISSION_DENIED")
                    .put("message", "Bạn đã từ chối cấp quyền VPN cho Freeton VPN. Hãy bật lại để kết nối.")
                    .toString()
            }
        }

        val connectFuture = FreetonVpnService.prepareConnectResult()
        val intent = Intent(activity, FreetonVpnService::class.java).apply {
            action = FreetonVpnService.ACTION_CONNECT
            putExtra(FreetonVpnService.EXTRA_SPEC_JSON, specJson)
        }
        ContextCompat.startForegroundService(activity, intent)
        return runCatching {
            connectFuture.get(15, TimeUnit.SECONDS)
        }.getOrElse {
            JSONObject()
                .put("ok", false)
                .put("code", "HANDSHAKE_TIMEOUT")
                .put("message", "Hết thời gian chờ bắt tay WireGuard. Hãy thử lại hoặc đổi máy chủ.")
                .toString()
        }
    }

    override fun tunnelDisconnect(): String {
        val intent = Intent(activity, FreetonVpnService::class.java).apply {
            action = FreetonVpnService.ACTION_DISCONNECT
        }
        runCatching { activity.startService(intent) }
        return JSONObject().put("ok", true).toString()
    }

    override fun tunnelGetStatus(): String = FreetonVpnService.currentStatusJson()

    override fun tunnelUpdateState(stateJson: String) {
        FreetonVpnService.applyEngineVerifiedState(activity.applicationContext, stateJson)
    }

    override fun solveCaptcha(url: String, tokenHint: String): String =
        CaptchaWebViewActivity.solveBlocking(activity, url)

    override fun pickConfFile(kind: String) {
        mainHandler.post { onPickConf(kind) }
    }

    override fun shareConfFile(filename: String, content: String): Boolean =
        onShareConf(filename, content)

    override fun openUrl(url: String): Boolean {
        val uri = runCatching { Uri.parse(url.trim()) }.getOrNull() ?: return false
        if (!"https".equals(uri.scheme, ignoreCase = true) || uri.host.isNullOrBlank()) {
            return false
        }
        return runCatching {
            val intent = Intent(Intent.ACTION_VIEW, uri).apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            activity.startActivity(intent)
            true
        }.getOrDefault(false)
    }

    override fun installApk(apkPath: String): String? = onInstallApk(apkPath)

    override fun getSystemAccentColor(): Int {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            return runCatching {
                val color = activity.getColor(android.R.color.system_accent1_200)
                color and 0x00FFFFFF
            }.getOrDefault(-1)
        }
        return -1
    }

    override fun getDeviceCountryCode(): String? {
        val country = Locale.getDefault().country.trim().uppercase(Locale.US)
        return country.takeIf { it.length == 2 }
    }

    companion object {
        const val METHOD_CHANNEL = "dev.freeton.vpn/bridge"
        const val EVENT_CHANNEL = "dev.freeton.vpn/events"
        const val REQ_VPN_PERMISSION = 4201
    }
}
