package dev.freeton.vpn.bridge

/**
 * Callback interface invoked from Rust (`libfreeton_android.so`) over JNI.
 */
interface NativeHostCallback {
    fun onBridgeEvent(eventJson: String)
    fun credGet(service: String, username: String): String?
    fun credSet(service: String, username: String, value: String): Boolean
    fun credDelete(service: String, username: String): Boolean
    fun tunnelConnect(specJson: String): String
    fun tunnelDisconnect(): String
    fun tunnelGetStatus(): String
    fun tunnelUpdateState(stateJson: String)
    fun solveCaptcha(url: String, tokenHint: String): String
    fun pickConfFile(kind: String)
    fun shareConfFile(filename: String, content: String): Boolean
    fun openUrl(url: String): Boolean
    fun installApk(apkPath: String): String?
    fun getSystemAccentColor(): Int
    fun getDeviceCountryCode(): String?
}

object FreetonNativeBridge {
    @Volatile
    private var loaded: Boolean = false

    @Synchronized
    fun ensureLoaded(): Boolean {
        if (loaded) return true
        loaded = runCatching {
            System.loadLibrary("freeton_android")
            true
        }.getOrDefault(false)
        return loaded
    }

    fun notifyTunnelStateSafe(stateJson: String) {
        if (!loaded) return
        runCatching { nativeNotifyTunnelState(stateJson) }
    }

    external fun nativeInit(
        callback: NativeHostCallback,
        cacheDir: String,
        platformTag: String,
    ): Int

    external fun nativeSendCommand(commandJson: String): Int
    external fun nativeNotifyTunnelState(stateJson: String): Int
    external fun nativeShutdown()
}
