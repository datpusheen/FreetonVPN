package dev.freeton.vpn

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import androidx.core.view.WindowCompat
import dev.freeton.vpn.bridge.FreetonBridgePlugin
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import java.io.File
import java.nio.charset.StandardCharsets

class MainActivity : FlutterActivity() {
    private var bridgePlugin: FreetonBridgePlugin? = null
    private var pendingImportKind: String = "wg"
    private var pendingExportContent: String? = null
    private var pendingInstallApkPath: String? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        WindowCompat.setDecorFitsSystemWindows(window, false)
        requestNotificationPermissionIfNeeded()
    }

    private fun requestNotificationPermissionIfNeeded() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            val granted = ContextCompat.checkSelfPermission(
                this,
                Manifest.permission.POST_NOTIFICATIONS,
            ) == PackageManager.PERMISSION_GRANTED
            if (!granted) {
                runCatching {
                    ActivityCompat.requestPermissions(
                        this,
                        arrayOf(Manifest.permission.POST_NOTIFICATIONS),
                        REQ_POST_NOTIFICATIONS,
                    )
                }
            }
        }
    }

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        val plugin = FreetonBridgePlugin(
            activity = this,
            onPickConf = ::launchPickConfDocument,
            onShareConf = ::launchSaveConfDocument,
            onInstallApk = ::launchApkInstaller,
        )
        plugin.attach(flutterEngine)
        bridgePlugin = plugin
    }

    private fun launchPickConfDocument(kind: String) {
        pendingImportKind = kind
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "*/*"
        }
        runCatching { startActivityForResult(intent, REQ_PICK_CONF) }
    }

    private fun launchSaveConfDocument(filename: String, content: String): Boolean {
        pendingExportContent = content
        val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "text/plain"
            putExtra(Intent.EXTRA_TITLE, filename)
        }
        return runCatching {
            runOnUiThread { startActivityForResult(intent, REQ_SAVE_CONF) }
            true
        }.getOrDefault(false)
    }

    private fun launchApkInstaller(apkPath: String): String? {
        val updatesDir = runCatching { File(filesDir, "updates").canonicalFile }.getOrNull()
            ?: return "Không xác định được thư mục cập nhật."
        val apkFile = runCatching { File(apkPath).canonicalFile }.getOrNull()
            ?: return "Đường dẫn tệp APK không hợp lệ."

        if (!apkFile.exists() || !apkFile.isFile) {
            return "Không tìm thấy tệp APK đã tải."
        }
        if (!apkFile.name.endsWith(".apk", ignoreCase = true)) {
            return "Tệp cập nhật không phải định dạng APK hợp lệ."
        }
        val expectedPrefix = "${updatesDir.path}${File.separator}"
        if (!apkFile.path.startsWith(expectedPrefix)) {
            return "Tệp APK nằm ngoài thư mục cập nhật được phép."
        }

        if (!packageManager.canRequestPackageInstalls()) {
            pendingInstallApkPath = apkFile.absolutePath
            val settingsIntent = Intent(
                Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                Uri.parse("package:$packageName"),
            )
            return runCatching {
                runOnUiThread { startActivityForResult(settingsIntent, REQ_UNKNOWN_APP_SOURCES) }
                null
            }.getOrElse { e ->
                "Không thể mở cài đặt quyền cài ứng dụng: ${e.message}"
            }
        }

        return runCatching {
            val uri = FileProvider.getUriForFile(this, "$packageName.fileprovider", apkFile)
            val installIntent = Intent(Intent.ACTION_VIEW).apply {
                setDataAndType(uri, "application/vnd.android.package-archive")
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            runOnUiThread { startActivity(installIntent) }
            null
        }.getOrElse { e ->
            "Không thể mở trình cài đặt gói Android: ${e.message}"
        }
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        when (requestCode) {
            FreetonBridgePlugin.REQ_VPN_PERMISSION -> {
                bridgePlugin?.onVpnPermissionResult(resultCode == Activity.RESULT_OK)
            }
            REQ_PICK_CONF -> {
                if (resultCode != Activity.RESULT_OK) return
                val uri = data?.data ?: return
                val content = runCatching {
                    contentResolver.openInputStream(uri)?.use { stream ->
                        val bytes = stream.readNBytes(MAX_CONF_BYTES)
                        String(bytes, StandardCharsets.UTF_8)
                    }
                }.getOrNull() ?: return
                bridgePlugin?.deliverImportedConf(pendingImportKind, content)
            }
            REQ_SAVE_CONF -> {
                val content = pendingExportContent
                pendingExportContent = null
                if (resultCode != Activity.RESULT_OK || content == null) return
                val uri = data?.data ?: return
                runCatching {
                    contentResolver.openOutputStream(uri)?.use { out ->
                        out.write(content.toByteArray(StandardCharsets.UTF_8))
                    }
                }
            }
            REQ_UNKNOWN_APP_SOURCES -> {
                val apkPath = pendingInstallApkPath
                pendingInstallApkPath = null
                if (apkPath != null && packageManager.canRequestPackageInstalls()) {
                    launchApkInstaller(apkPath)
                }
            }
        }
    }

    companion object {
        private const val REQ_PICK_CONF = 4202
        private const val REQ_SAVE_CONF = 4203
        private const val REQ_POST_NOTIFICATIONS = 4204
        private const val REQ_UNKNOWN_APP_SOURCES = 4205
        private const val MAX_CONF_BYTES = 64 * 1024
    }
}
