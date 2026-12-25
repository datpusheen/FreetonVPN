package dev.freeton.vpn.vpn

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.net.ConnectivityManager
import android.net.Network
import android.net.VpnService
import android.os.Build
import androidx.core.app.NotificationCompat
import com.wireguard.android.backend.GoBackend
import com.wireguard.android.backend.Tunnel
import com.wireguard.config.Config
import com.wireguard.config.InetEndpoint
import com.wireguard.config.InetNetwork
import com.wireguard.config.Interface
import com.wireguard.config.Peer
import dev.freeton.vpn.MainActivity
import dev.freeton.vpn.bridge.FreetonNativeBridge
import org.json.JSONObject
import java.net.InetAddress
import java.util.concurrent.CompletableFuture
import java.util.concurrent.Executors
import java.util.concurrent.Future
import java.util.concurrent.atomic.AtomicLong
import java.util.concurrent.atomic.AtomicReference

/**
 * Strongly typed WireGuard spec parsed from `ValidatedTunnelSpec` JSON in `freeton-core`.
 */
data class TunnelSpecData(
    val serverName: String,
    val country: String,
    val domain: String,
    val entryIp: String,
    val serverPubkey: String,
    val privateKey: String,
    val address: String,
    val dns: String,
    val port: Int,
    val allowedIps: String,
    val mtu: Int,
)

/**
 * Pure Kotlin helpers isolated from Android framework calls so JVM unit tests verify mapping & state logic.
 */
object WireGuardSpecMapper {
    fun parseSpecJson(specJson: String): TunnelSpecData {
        val obj = JSONObject(specJson)
        val serverName = obj.getString("server_name")
        val country = obj.optString("country", "")
        val domain = obj.optString("domain", "")
        val entryIp = obj.getString("entry_ip")
        val serverPubkey = obj.getString("server_pubkey")
        val privateKey = obj.getString("private_key")
        val address = obj.getString("address")
        val dns = obj.getString("dns")
        val port = obj.getInt("port")
        val allowedIps = obj.optString("allowed_ips", "0.0.0.0/0")
        val mtu = obj.optInt("mtu", 1380)

        require(entryIp.isNotBlank()) { "entry_ip must not be empty" }
        require(port in 1..65535) { "port must be in 1..65535" }
        require(mtu in 576..1500) { "mtu out of valid range" }

        return TunnelSpecData(
            serverName = serverName,
            country = country,
            domain = domain,
            entryIp = entryIp,
            serverPubkey = serverPubkey,
            privateKey = privateKey,
            address = address,
            dns = dns,
            port = port,
            allowedIps = allowedIps,
            mtu = mtu,
        )
    }

    fun toWgQuickConfigText(spec: TunnelSpecData): String {
        return buildString {
            appendLine("[Interface]")
            appendLine("PrivateKey = ${spec.privateKey}")
            appendLine("Address = ${spec.address}")
            if (spec.dns.isNotBlank()) {
                appendLine("DNS = ${spec.dns}")
            }
            appendLine("MTU = ${spec.mtu}")
            appendLine()
            appendLine("[Peer]")
            appendLine("PublicKey = ${spec.serverPubkey}")
            appendLine("AllowedIPs = ${spec.allowedIps}")
            appendLine("Endpoint = ${spec.entryIp}:${spec.port}")
            appendLine("PersistentKeepalive = 25")
        }
    }

    fun buildTunnelConfig(spec: TunnelSpecData): Config {
        val ifaceBuilder = Interface.Builder()
            .parsePrivateKey(spec.privateKey)
            .setMtu(spec.mtu)
        spec.address.split(',').map(String::trim).filter(String::isNotEmpty).forEach { cidr ->
            ifaceBuilder.addAddress(InetNetwork.parse(cidr))
        }
        spec.dns.split(',').map(String::trim).filter(String::isNotEmpty).forEach { dns ->
            ifaceBuilder.addDnsServer(InetAddress.getByName(dns))
        }

        val peerBuilder = Peer.Builder()
            .parsePublicKey(spec.serverPubkey)
            .setEndpoint(InetEndpoint.parse("${spec.entryIp}:${spec.port}"))
            .setPersistentKeepalive(25)
        spec.allowedIps.split(',').map(String::trim).filter(String::isNotEmpty).forEach { cidr ->
            peerBuilder.addAllowedIp(InetNetwork.parse(cidr))
        }

        return Config.Builder()
            .setInterface(ifaceBuilder.build())
            .addPeer(peerBuilder.build())
            .build()
    }
}

object HandshakeVerifier {
    fun isFreshHandshake(latestHandshakeEpochMillis: Long, startedAtEpochMillis: Long): Boolean {
        return latestHandshakeEpochMillis > 0L && latestHandshakeEpochMillis >= startedAtEpochMillis
    }

    fun disconnectedJson(): String = "\"Disconnected\""
    fun connectingJson(): String = "\"Connecting\""

    fun activeInfoJson(spec: TunnelSpecData, connectedAtUnix: Long): JSONObject {
        return JSONObject()
            .put("server_name", spec.serverName)
            .put("country", spec.country)
            .put("entry_ip", spec.entryIp)
            .put("x25519_pubkey", spec.serverPubkey)
            .put("address", spec.address)
            .put("dns", spec.dns)
            .put("port", spec.port)
            .put("connected_at_unix", connectedAtUnix)
    }

    fun verifyingJson(spec: TunnelSpecData, connectedAtUnix: Long): String {
        return JSONObject()
            .put("Verifying", activeInfoJson(spec, connectedAtUnix))
            .toString()
    }

    fun unverifiedJson(spec: TunnelSpecData, connectedAtUnix: Long, reason: String): String {
        val inner = JSONObject()
            .put("info", activeInfoJson(spec, connectedAtUnix))
            .put("reason", reason)
        return JSONObject().put("Unverified", inner).toString()
    }
}

/**
 * Tracks active connect generation IDs so rapid toggles, server switches, or revocations
 * immediately invalidate stale handshake polling loops without overwriting newer state.
 */
class ConnectGenerationTracker {
    private val counter = AtomicLong(0L)

    fun next(): Long = counter.incrementAndGet()

    fun cancelAll(): Long = counter.incrementAndGet()

    fun isCurrent(generation: Long): Boolean = counter.get() == generation
}

/**
 * Android VpnService backed by `com.wireguard.android:tunnel` (`GoBackend`).
 * Never logs private keys, tokens, or raw `.conf` contents.
 */
class FreetonVpnService : VpnService() {
    private val connectExecutor = Executors.newSingleThreadExecutor()
    private val controlExecutor = Executors.newSingleThreadExecutor()
    private val generationTracker = ConnectGenerationTracker()
    private val inFlightConnect = AtomicReference<Future<*>?>(null)
    private var connectivityManager: ConnectivityManager? = null
    private var networkCallback: ConnectivityManager.NetworkCallback? = null

    private val wgTunnel = object : Tunnel {
        override fun getName(): String = TUNNEL_NAME
        override fun onStateChange(newState: Tunnel.State) {
            // Engine transitions are driven by explicit handshake verification & revoke callbacks.
        }
    }

    override fun onCreate() {
        super.onCreate()
        ensureNotificationChannel()
        connectivityManager = getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
        registerNetworkObserver()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_DISCONNECT -> {
                generationTracker.cancelAll()
                inFlightConnect.getAndSet(null)?.cancel(true)
                activeSpec = null
                val disconnected = HandshakeVerifier.disconnectedJson()
                updateState(disconnected)
                completePendingConnect(disconnected)
                stopForeground(STOP_FOREGROUND_REMOVE)
                controlExecutor.execute {
                    runCatching { backendOrNull?.setState(wgTunnel, Tunnel.State.DOWN, null) }
                    stopSelf()
                }
            }
            ACTION_CONNECT -> {
                val specJson = intent.getStringExtra(EXTRA_SPEC_JSON)
                if (!specJson.isNullOrBlank()) {
                    val gen = generationTracker.next()
                    inFlightConnect.getAndSet(null)?.cancel(true)
                    startForeground(NOTIFICATION_ID, buildNotification("Đang kết nối VPN...", null))
                    val task = connectExecutor.submit { connectInternal(specJson, gen) }
                    inFlightConnect.set(task)
                }
            }
        }
        return START_NOT_STICKY
    }

    override fun onRevoke() {
        generationTracker.cancelAll()
        inFlightConnect.getAndSet(null)?.cancel(true)
        activeSpec = null
        val disconnected = HandshakeVerifier.disconnectedJson()
        currentStateJson.set(disconnected)
        completePendingConnect(disconnected)
        FreetonNativeBridge.notifyTunnelStateSafe(disconnected)
        val revokeEvent = JSONObject()
            .put("type", "error")
            .put("command", "vpn_revoke")
            .put(
                "message",
                "Quyền VPN đã bị thu hồi bởi hệ thống hoặc ứng dụng VPN khác. Bấm để kết nối lại.",
            )
            .toString()
        FreetonNativeBridge.notifyTunnelStateSafe(revokeEvent)
        stopForeground(STOP_FOREGROUND_REMOVE)
        controlExecutor.execute {
            runCatching { backendOrNull?.setState(wgTunnel, Tunnel.State.DOWN, null) }
            stopSelf()
        }
        super.onRevoke()
    }

    override fun onDestroy() {
        generationTracker.cancelAll()
        inFlightConnect.getAndSet(null)?.cancel(true)
        unregisterNetworkObserver()
        connectExecutor.shutdownNow()
        controlExecutor.shutdownNow()
        super.onDestroy()
    }

    private fun connectInternal(specJson: String, generation: Long) {
        if (!generationTracker.isCurrent(generation)) return
        val spec = runCatching { WireGuardSpecMapper.parseSpecJson(specJson) }.getOrNull()
        if (spec == null) {
            if (!generationTracker.isCurrent(generation)) return
            val err = JSONObject()
                .put("ok", false)
                .put("code", "INVALID_SPEC")
                .put("message", "Cấu hình VPN không hợp lệ.")
                .toString()
            updateState(HandshakeVerifier.disconnectedJson())
            completePendingConnect(err)
            stopForeground(STOP_FOREGROUND_REMOVE)
            return
        }

        val backend = getOrCreateBackend(applicationContext)
        val startedAtMs = System.currentTimeMillis()
        val connectedAtUnix = startedAtMs / 1000L
        if (!generationTracker.isCurrent(generation)) return
        activeSpec = spec
        updateState(HandshakeVerifier.connectingJson())

        val config = runCatching { WireGuardSpecMapper.buildTunnelConfig(spec) }.getOrNull()
        if (config == null) {
            if (!generationTracker.isCurrent(generation)) return
            activeSpec = null
            val err = JSONObject()
                .put("ok", false)
                .put("code", "INVALID_CONFIG")
                .put("message", "Không tạo được cấu hình WireGuard trên Android.")
                .toString()
            updateState(HandshakeVerifier.disconnectedJson())
            completePendingConnect(err)
            stopForeground(STOP_FOREGROUND_REMOVE)
            return
        }

        if (!generationTracker.isCurrent(generation)) return
        val upResult = runCatching { backend.setState(wgTunnel, Tunnel.State.UP, config) }
        if (upResult.isFailure) {
            if (!generationTracker.isCurrent(generation)) return
            activeSpec = null
            val err = JSONObject()
                .put("ok", false)
                .put("code", "TUNNEL_FAILED")
                .put("message", "Không thể khởi chạy WireGuard tunnel trên Android.")
                .toString()
            updateState(HandshakeVerifier.disconnectedJson())
            completePendingConnect(err)
            stopForeground(STOP_FOREGROUND_REMOVE)
            return
        }

        // Poll WireGuard handshake timestamp before reporting Verifying (engine then verifies DNS).
        val deadlineMs = startedAtMs + HANDSHAKE_TIMEOUT_MS
        var handshakeOk = false
        while (System.currentTimeMillis() < deadlineMs) {
            if (!generationTracker.isCurrent(generation)) {
                return
            }
            val stats = runCatching { backend.getStatistics(wgTunnel) }.getOrNull()
            val latestHandshake = stats?.peers()?.maxOfOrNull { peer ->
                stats.peer(peer)?.latestHandshakeEpochMillis ?: 0L
            } ?: 0L
            if (HandshakeVerifier.isFreshHandshake(latestHandshake, startedAtMs)) {
                handshakeOk = true
                break
            }
            try {
                Thread.sleep(250L)
            } catch (_: InterruptedException) {
                return
            }
        }

        if (!generationTracker.isCurrent(generation)) return
        val label = if (spec.country.isNotBlank()) "${spec.serverName} (${spec.country})" else spec.serverName
        val nm = getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager
        if (handshakeOk) {
            // Transition Connecting -> Verifying; freeton-engine completes DNS-over-tunnel verification.
            val verifying = HandshakeVerifier.verifyingJson(spec, connectedAtUnix)
            updateState(verifying)
            nm?.notify(NOTIFICATION_ID, buildNotification("Đang xác minh kết nối...", label))
            completePendingConnect(verifying)
        } else {
            val unverified = HandshakeVerifier.unverifiedJson(
                spec,
                connectedAtUnix,
                "Chưa nhận được bắt tay WireGuard từ máy chủ. Hãy thử lại hoặc đổi máy chủ.",
            )
            updateState(unverified)
            nm?.notify(NOTIFICATION_ID, buildNotification("VPN chưa xác minh", label))
            completePendingConnect(unverified)
        }
    }

    private fun updateState(stateJson: String) {
        currentStateJson.set(stateJson)
        FreetonNativeBridge.notifyTunnelStateSafe(stateJson)
    }

    private fun registerNetworkObserver() {
        val cm = connectivityManager ?: return
        val cb = object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) {
                val spec = activeSpec ?: return
                val stats = runCatching { backendOrNull?.getStatistics(wgTunnel) }.getOrNull()
                val latest = stats?.peers()?.maxOfOrNull { peer ->
                    stats.peer(peer)?.latestHandshakeEpochMillis ?: 0L
                } ?: 0L
                if (latest == 0L || System.currentTimeMillis() - latest > NETWORK_STALE_MS) {
                    updateState(
                        HandshakeVerifier.unverifiedJson(
                            spec,
                            System.currentTimeMillis() / 1000L,
                            "Mạng đã thay đổi — đang chờ xác minh lại kết nối VPN.",
                        ),
                    )
                }
            }

            override fun onLost(network: Network) {
                val spec = activeSpec ?: return
                updateState(
                    HandshakeVerifier.unverifiedJson(
                        spec,
                        System.currentTimeMillis() / 1000L,
                        "Mất kết nối mạng gốc — đang chờ khôi phục.",
                    ),
                )
            }
        }
        networkCallback = cb
        runCatching { cm.registerDefaultNetworkCallback(cb) }
    }

    private fun unregisterNetworkObserver() {
        val cb = networkCallback ?: return
        runCatching { connectivityManager?.unregisterNetworkCallback(cb) }
        networkCallback = null
    }

    private fun ensureNotificationChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val channel = NotificationChannel(
                CHANNEL_ID,
                "Trạng thái Freeton VPN",
                NotificationManager.IMPORTANCE_LOW,
            ).apply {
                description = "Hiển thị trạng thái kết nối VPN và nút ngắt nhanh."
            }
            val nm = getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager
            nm?.createNotificationChannel(channel)
        }
    }

    private fun buildNotification(title: String, detail: String?): Notification =
        buildStatusNotification(this, title, detail)

    companion object {
        const val TUNNEL_NAME = "FreetonVPN"
        const val ACTION_CONNECT = "dev.freeton.vpn.action.CONNECT"
        const val ACTION_DISCONNECT = "dev.freeton.vpn.action.DISCONNECT"
        const val EXTRA_SPEC_JSON = "spec_json"
        private const val CHANNEL_ID = "freeton_vpn_status"
        private const val NOTIFICATION_ID = 4101
        private const val HANDSHAKE_TIMEOUT_MS = 8_000L
        private const val NETWORK_STALE_MS = 30_000L

        @Volatile
        private var backendOrNull: GoBackend? = null

        @Volatile
        private var activeSpec: TunnelSpecData? = null

        private val currentStateJson = AtomicReference(HandshakeVerifier.disconnectedJson())
        private val pendingConnectFuture = AtomicReference<CompletableFuture<String>?>(null)

        fun prepareConnectResult(): CompletableFuture<String> {
            val future = CompletableFuture<String>()
            pendingConnectFuture.getAndSet(future)?.complete(HandshakeVerifier.disconnectedJson())
            return future
        }

        private fun completePendingConnect(resultJson: String) {
            pendingConnectFuture.getAndSet(null)?.complete(resultJson)
        }

        private fun buildStatusNotification(context: Context, title: String, detail: String?): Notification {
            val openIntent = Intent(context, MainActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
            }
            val openPi = PendingIntent.getActivity(
                context,
                1,
                openIntent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
            val disconnectIntent = Intent(context, FreetonVpnService::class.java).apply {
                action = ACTION_DISCONNECT
            }
            val disconnectPi = PendingIntent.getService(
                context,
                0,
                disconnectIntent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
            return NotificationCompat.Builder(context, CHANNEL_ID)
                .setSmallIcon(android.R.drawable.ic_lock_lock)
                .setContentTitle(title)
                .setContentText(detail ?: "Freeton VPN")
                .setContentIntent(openPi)
                .setOngoing(true)
                .setOnlyAlertOnce(true)
                .addAction(0, "Ngắt kết nối", disconnectPi)
                .build()
        }

        fun applyEngineVerifiedState(context: Context, stateJson: String) {
            currentStateJson.set(stateJson)
            val nm = context.getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager ?: return
            val obj = runCatching { JSONObject(stateJson) }.getOrNull()
            val spec = activeSpec
            val label = spec?.let {
                if (it.country.isNotBlank()) "${it.serverName} (${it.country})" else it.serverName
            }
            when {
                obj?.has("Connected") == true -> {
                    nm.notify(NOTIFICATION_ID, buildStatusNotification(context, "Đã kết nối VPN", label))
                }
                obj?.has("Unverified") == true -> {
                    nm.notify(NOTIFICATION_ID, buildStatusNotification(context, "VPN chưa xác minh", label))
                }
                stateJson.contains("Disconnected") -> {
                    nm.cancel(NOTIFICATION_ID)
                }
            }
        }

        fun getOrCreateBackend(context: Context): GoBackend {
            return backendOrNull ?: synchronized(this) {
                backendOrNull ?: GoBackend(context.applicationContext).also { backendOrNull = it }
            }
        }

        fun currentStatusJson(): String = currentStateJson.get()
    }
}
