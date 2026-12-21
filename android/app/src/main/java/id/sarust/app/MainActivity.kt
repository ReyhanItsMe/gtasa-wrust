package id.sarust.app

import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.provider.Settings
import android.view.Gravity
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import java.io.File

/**
 * Layar setup sarust:
 *  - meminta izin akses file (Android 11+: semua file),
 *  - memeriksa keberadaan arsip OBB di /storage/emulated/0/sarust/obb,
 *  - menampilkan versi engine native (libsarust.so),
 *  - mengarahkan ke pengaturan bila izin belum diberikan.
 *
 * Dibuat dengan framework Android murni (tanpa androidx) agar rantai build
 * M0 sederhana. UI final dengan skin dari file konfigurasi menyusul.
 */
class MainActivity : Activity() {

    private lateinit var statusText: TextView

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(64, 96, 64, 64)
        }

        root.addView(TextView(this).apply {
            text = "sarust — setup"
            textSize = 28f
        })

        root.addView(TextView(this).apply {
            text = "Proyek penggemar tidak resmi. Membutuhkan salinan game yang sah. " +
                "Tidak menyertakan kode atau aset pihak ketiga."
            textSize = 13f
            setPadding(0, 12, 0, 36)
        })

        statusText = TextView(this).apply {
            textSize = 15f
            setPadding(0, 0, 0, 36)
        }
        root.addView(statusText)

        root.addView(Button(this).apply {
            text = "Minta izin akses file"
            setOnClickListener { requestFilePermission() }
        })
        root.addView(Button(this).apply {
            text = "Buka pengaturan izin"
            setOnClickListener { openPermissionSettings() }
        })
        root.addView(Button(this).apply {
            text = "Periksa ulang"
            setOnClickListener { refreshStatus() }
        })

        setContentView(ScrollView(this).apply { addView(root) })
    }

    override fun onResume() {
        super.onResume()
        refreshStatus()
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        refreshStatus()
    }

    private fun refreshStatus() {
        val sb = StringBuilder()
        sb.append("Izin akses file : ")
            .append(if (hasFilePermission()) "OK" else "BELUM")
            .append('\n')
        sb.append("Engine native   : ").append(describeNativeVersion()).append('\n')
        sb.append('\n')
        sb.append(describeObb())
        statusText.text = sb.toString()
    }

    private fun hasFilePermission(): Boolean =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            Environment.isExternalStorageManager()
        } else {
            checkSelfPermission(android.Manifest.permission.READ_EXTERNAL_STORAGE) ==
                PackageManager.PERMISSION_GRANTED
        }

    private fun requestFilePermission() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            openPermissionSettings()
        } else {
            requestPermissions(
                arrayOf(android.Manifest.permission.READ_EXTERNAL_STORAGE),
                REQ_STORAGE
            )
        }
    }

    private fun openPermissionSettings() {
        val intent = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            Intent(
                Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
                Uri.parse("package:$packageName")
            )
        } else {
            Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:$packageName"))
        }
        try {
            startActivity(intent)
        } catch (e: Exception) {
            startActivity(Intent(Settings.ACTION_SETTINGS))
        }
    }

    private fun sarustDir(): File = File(Environment.getExternalStorageDirectory(), "sarust")

    private fun describeObb(): String {
        if (!hasFilePermission()) {
            return "OBB: tidak bisa diperiksa (izin belum diberikan)"
        }
        val obbDir = File(sarustDir(), "obb")
        if (!obbDir.isDirectory) {
            return "OBB: folder ${obbDir.absolutePath} belum ada.\n" +
                "Jalankan packer di PC lalu salin hasilnya ke folder itu."
        }
        val files = obbDir.listFiles()?.sortedBy { it.name } ?: emptyList()
        if (files.isEmpty()) {
            return "OBB: folder kosong — jalankan packer lalu salin hasilnya ke sini."
        }
        return files.joinToString("\n", prefix = "OBB ditemukan:\n") {
            " - ${it.name} (${it.length() / (1024 * 1024)} MB)"
        }
    }

    private fun describeNativeVersion(): String {
        val v = nativeVersion()
        return if (v < 0) {
            "tidak termuat (libsarust.so belum ada?)"
        } else {
            "${v / 10000}.${(v / 100) % 100}.${v % 100} (kode $v)"
        }
    }

    private fun nativeVersion(): Int = try {
        System.loadLibrary("sarust")
        nativeEngineVersion()
    } catch (t: Throwable) {
        -1
    }

    /** Didefinisikan di crates/android-entry (lib "sarust" -> libsarust.so). */
    private external fun nativeEngineVersion(): Int

    companion object {
        private const val REQ_STORAGE = 1001
    }
}
