package id.sarust.app

import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.ColorStateList
import android.graphics.Color
import android.graphics.Typeface
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.view.Gravity
import android.view.WindowManager
import android.widget.Button
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.ScrollView
import android.widget.Space
import android.widget.TextView
import java.io.File

/**
 * Alur masuk sarust (landscape dari awal):
 *
 *   1. Intro "Created by" — logo Prixma Studio (putih murni)
 *   2. Intro "with Rust"  — logo Rust (satu per satu, tidak sekaligus)
 *   3. Teks lisensi — jenis teks yang jarang dibaca, muncul beberapa detik
 *   4. Loading — modpack, OBB, data mod, engine (simulasi untuk M0)
 *   5. Menu — "Masuk menu berhasil" + panel setup (izin, OBB, versi native)
 *
 * Menu penuh dan start game menyusul di milestone berikutnya.
 */
class MainActivity : Activity() {

    private lateinit var statusText: TextView
    private val handler = Handler(Looper.getMainLooper())

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Layar penuh sejak awal — intro terasa seperti boot game.
        @Suppress("DEPRECATION")
        window.addFlags(
            WindowManager.LayoutParams.FLAG_FULLSCREEN or
                WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON
        )
        showIntroPrixma()
    }

    override fun onDestroy() {
        handler.removeCallbacksAndMessages(null)
        super.onDestroy()
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (::statusText.isInitialized) refreshStatus()
    }

    // =====================================================================
    // Panggung 1-2: intro (satu per satu)
    // =====================================================================

    private fun showIntroPrixma() {
        val root = stageLayout()
        root.addView(mkText("Created by", 15f, 0xFFB8B8B8.toInt()))
        root.addView(spacer(20))
        root.addView(ImageView(this).apply {
            setImageResource(R.drawable.prixma_logo)
            adjustViewBounds = true
            scaleType = ImageView.ScaleType.FIT_CENTER
            layoutParams = LinearLayout.LayoutParams(dp(520), dp(186))
        })
        setContentView(root)
        root.skipOnTap { showIntroRust() }
        handler.postDelayed({ showIntroRust() }, 2200)
    }

    private fun showIntroRust() {
        val root = stageLayout()
        root.addView(ImageView(this).apply {
            setImageResource(R.drawable.ic_rust)
            imageTintList = ColorStateList.valueOf(Color.WHITE)
            layoutParams = LinearLayout.LayoutParams(dp(120), dp(120))
        })
        root.addView(spacer(18))
        root.addView(mkText("with Rust", 24f, Color.WHITE, bold = true))
        setContentView(root)
        root.skipOnTap { showLicense() }
        handler.postDelayed({ showLicense() }, 2200)
    }

    // =====================================================================
    // Panggung 3: teks lisensi (jarang dibaca, beberapa detik saja)
    // =====================================================================

    private fun showLicense() {
        val root = stageLayout()
        root.addView(mkText("Informasi Hukum  ·  Legal Notice", 15f, 0xFFE0E0E0.toInt(), bold = true))
        root.addView(spacer(16))
        val body = TextView(this).apply {
            text = LEGAL_TEXT
            textSize = 11f
            setTextColor(0xFFC9C9C9.toInt())
            setLineSpacing(3f, 1.18f)
            gravity = Gravity.CENTER
            layoutParams = LinearLayout.LayoutParams(dp(760), LinearLayout.LayoutParams.WRAP_CONTENT)
        }
        root.addView(ScrollView(this).apply {
            isFillViewport = true
            addView(body)
            layoutParams = LinearLayout.LayoutParams(dp(780), dp(300))
        })
        setContentView(root)
        root.skipOnTap { showLoading() }
        handler.postDelayed({ showLoading() }, 5200)
    }

    // =====================================================================
    // Panggung 4: loading (modpack, OBB, data mod, ...)
    // =====================================================================

    private fun showLoading() {
        val root = stageLayout()
        root.addView(ImageView(this).apply {
            setImageResource(R.mipmap.ic_launcher)
            layoutParams = LinearLayout.LayoutParams(dp(96), dp(96))
        })
        root.addView(spacer(16))
        val status = TextView(this).apply {
            text = LOADING_STEPS[0]
            textSize = 15f
            setTextColor(0xFFE8E8E8.toInt())
            gravity = Gravity.CENTER
        }
        root.addView(status)
        root.addView(spacer(14))
        val bar = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply {
            max = LOADING_STEPS.size * 100
            progress = 0
            progressTintList = ColorStateList.valueOf(Color.WHITE)
            layoutParams = LinearLayout.LayoutParams(dp(420), LinearLayout.LayoutParams.WRAP_CONTENT)
        }
        root.addView(bar)
        root.addView(spacer(8))
        root.addView(mkText("Mohon tunggu…", 11f, 0xFF9A9A9A.toInt()))
        setContentView(root)

        fun step(i: Int) {
            if (i >= LOADING_STEPS.size) {
                showMenu()
                return
            }
            status.text = LOADING_STEPS[i]
            bar.progress = (i + 1) * 100
            handler.postDelayed({ step(i + 1) }, 550)
        }
        step(0)
    }

    // =====================================================================
    // Panggung 5: menu (masuk menu berhasil + panel setup)
    // =====================================================================

    private fun showMenu() {
        val root = stageLayout()
        root.gravity = Gravity.CENTER_HORIZONTAL
        root.addView(ImageView(this).apply {
            setImageResource(R.mipmap.ic_launcher)
            layoutParams = LinearLayout.LayoutParams(dp(84), dp(84))
        })
        root.addView(spacer(12))
        root.addView(mkText("Masuk menu berhasil", 28f, 0xFF8CE99A.toInt(), bold = true))
        root.addView(spacer(6))
        root.addView(mkText(
            "Alur loading awal selesai. Menu penuh dan start game menyusul di milestone berikutnya.",
            12f, 0xFFB5B5B5.toInt()
        ))
        root.addView(spacer(18))

        statusText = TextView(this).apply {
            textSize = 13f
            setTextColor(0xFFE0E0E0.toInt())
            gravity = Gravity.START
            layoutParams = LinearLayout.LayoutParams(dp(560), LinearLayout.LayoutParams.WRAP_CONTENT)
        }
        root.addView(statusText)
        root.addView(spacer(14))

        val buttons = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER
        }
        buttons.addView(Button(this).apply {
            text = "Minta izin akses file"
            setOnClickListener { requestFilePermission() }
        })
        buttons.addView(spacer(12))
        buttons.addView(Button(this).apply {
            text = "Buka pengaturan izin"
            setOnClickListener { openPermissionSettings() }
        })
        buttons.addView(spacer(12))
        buttons.addView(Button(this).apply {
            text = "Periksa ulang"
            setOnClickListener { refreshStatus() }
        })
        root.addView(buttons)

        setContentView(root)
        refreshStatus()
    }

    // =====================================================================
    // Panel setup: izin, cek OBB, versi engine native
    // =====================================================================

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

    // =====================================================================
    // Pembantu tampilan
    // =====================================================================

    private fun stageLayout(): LinearLayout = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        gravity = Gravity.CENTER
        setBackgroundResource(R.drawable.bg_intro)
        setPadding(dp(48), dp(40), dp(48), dp(40))
    }

    private fun mkText(s: String, sp: Float, color: Int, bold: Boolean = false): TextView =
        TextView(this).apply {
            text = s
            textSize = sp
            setTextColor(color)
            gravity = Gravity.CENTER
            if (bold) typeface = Typeface.DEFAULT_BOLD
        }

    private fun spacer(h: Int): Space =
        Space(this).apply {
            layoutParams = LinearLayout.LayoutParams(dp(8), dp(h))
        }

    private fun dp(v: Int): Int = (v * resources.displayMetrics.density).toInt()

    /** Ketuk = langsung ke panggung berikutnya (tanpa menunggu timer). */
    private fun LinearLayout.skipOnTap(next: () -> Unit) {
        setOnClickListener {
            handler.removeCallbacksAndMessages(null)
            next()
        }
    }

    companion object {
        private const val REQ_STORAGE = 1001

        private val LOADING_STEPS = listOf(
            "Memeriksa izin penyimpanan…",
            "Memeriksa ketersediaan OBB…",
            "Memuat modpack…",
            "Mengambil data mod…",
            "Menyiapkan engine Rust…",
            "Memuat shader dan menu…"
        )

        private const val LEGAL_TEXT =
            "sarust adalah proyek penggemar tidak resmi (unofficial fan project).\n\n" +
            "Proyek ini tidak berafiliasi dengan, didukung, atau disponsori oleh pemilik " +
            "hak cipta game yang datanya digunakan. Seluruh merek dagang adalah milik " +
            "pemiliknya masing-masing.\n\n" +
            "Aplikasi ini tidak mendistribusikan kode maupun aset pihak ketiga. Untuk " +
            "menggunakan sarust kamu wajib memiliki salinan game yang sah. Data game dan " +
            "mod yang kamu miliki hanya diproses di perangkatmu sendiri.\n\n" +
            "Engine sarust ditulis dari nol dalam Rust melalui proses clean-room: perilaku " +
            "game diamati sebagai kotak hitam, dicatat sebagai angka dan spesifikasi, lalu " +
            "diimplementasikan sendiri.\n\n" +
            "Kode berlisensi MIT (lihat berkas LICENSE di repositori). Logo Rust © Mozilla, " +
            "digunakan di bawah lisensi CC BY 4.0.\n\n" +
            "This is an unofficial fan project. Not affiliated with, endorsed, or sponsored " +
            "by the owners of the original game. A legitimate copy of the game is required. " +
            "No third-party code or assets are distributed with this software. All " +
            "trademarks are property of their respective owners.\n\n" +
            "Kamu membaca sampai akhir. Hampir tidak ada yang melakukannya."
    }
}
