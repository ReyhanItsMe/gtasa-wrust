package id.sarust.app

import android.app.Activity
import android.content.Intent
import android.content.SharedPreferences
import android.content.pm.PackageManager
import android.content.res.ColorStateList
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Typeface
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.os.Handler
import android.os.Looper
import android.provider.DocumentsContract
import android.provider.Settings
import android.view.Gravity
import android.view.View
import android.view.WindowManager
import android.widget.Button
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.ScrollView
import android.widget.Space
import android.widget.TextView
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Alur masuk sarust (landscape, layar penuh sejak awal):
 *
 *   1. Intro "Created by" — logo Prixma Studio (fade + zoom halus)
 *   2. Intro "with Rust"  — logo Rust (fade + zoom halus; ketuk = skip)
 *   3. Teks lisensi       — legal text + blok versi di bawahnya
 *   4. Menu Izin          — gerbang izin: belum diberikan -> menu izin;
 *                           sudah diberikan -> "silakan relog" -> menu utama
 *   5. Loading            — modpack, OBB, data mod, engine (folder otomatis dibuat)
 *   6. Gerbang OBB        — belum ada OBB: halaman kompiler + muat ulang
 *                           (relog); ada OBB: menu game bergaya game acuan
 *                           (TERUSKAN / MULAI BARU / MUAT / SETELAN) yang
 *                           memuat aset dari OBB milik user
 *
 * OBB disimpan di Android/obb/id.sarust.app/main.<versi>.id.sarust.app.obb;
 * mod di Android/data/id.sarust.app/files/mods/; save di files/saves/;
 * log crash di /sarust/logs/. Loader sudah termuat dari APK.
 */
class MainActivity : Activity() {

    private enum class Stage { INTRO_PRIXMA, INTRO_RUST, LICENSE, PERMISSION, LOADING, MENU }

    private var stage: Stage = Stage.INTRO_PRIXMA
    private lateinit var statusText: TextView
    private val handler = Handler(Looper.getMainLooper())

    // Kompiler aset (halaman Setelan).
    private var srcPath: String = ""
    private var compiling = false
    private lateinit var srcLabel: TextView
    private lateinit var compileBtn: Button
    private lateinit var compileBar: ProgressBar
    private lateinit var compileStatus: TextView

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        @Suppress("DEPRECATION")
        window.addFlags(
            WindowManager.LayoutParams.FLAG_FULLSCREEN or
                WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON
        )
        pasangCrashLog()
        showIntroPrixma()
    }

    /**
     * Catat crash tak tertangani ke /sarust/logs/crash-<waktu>.txt, dan
     * beritahu native (folder log + panic hook) lewat nativeInit.
     */
    private fun pasangCrashLog() {
        try {
            val logs = File(sarustDir(), "logs")
            logs.mkdirs()
            System.loadLibrary("sarust")
            nativeInit(logs.absolutePath)
        } catch (_: Throwable) {
        }
        Thread.setDefaultUncaughtExceptionHandler { t, e ->
            try {
                val logs = File(sarustDir(), "logs")
                logs.mkdirs()
                val ts = java.text.SimpleDateFormat("yyyyMMdd-HHmmss", java.util.Locale.US)
                    .format(java.util.Date())
                val sw = java.io.StringWriter()
                e.printStackTrace(java.io.PrintWriter(sw))
                File(logs, "crash-$ts.txt").writeText(
                    "waktu   : $ts\n" +
                        "thread  : $t\n" +
                        "stage   : $stage\n" +
                        "compile : $compiling\n" +
                        "asal    : $srcPath\n" +
                        "output  : ${obbTargetPath()}\n\n$sw"
                )
            } catch (_: Throwable) {
            }
            android.os.Process.killProcess(android.os.Process.myPid())
        }
    }

    override fun onResume() {
        super.onResume()
        // Kembali dari layar pengaturan izin -> perbarui gerbang izin.
        if (stage == Stage.PERMISSION) showPermissionGate()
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
        if (stage == Stage.PERMISSION) showPermissionGate()
        else if (::statusText.isInitialized && stage == Stage.MENU) refreshStatus()
    }

    // =====================================================================
    // Panggung 1-2: intro (fade + zoom halus, ketuk = skip)
    // =====================================================================

    private fun showIntroPrixma() {
        stage = Stage.INTRO_PRIXMA
        val root = baseLayout()
        val content = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
        }
        content.addView(mkText("Created by", 15f, 0xFFB8B8B8.toInt()))
        content.addView(spacer(20))
        content.addView(ImageView(this).apply {
            setImageResource(R.drawable.prixma_logo)
            adjustViewBounds = true
            scaleType = ImageView.ScaleType.FIT_CENTER
            layoutParams = LinearLayout.LayoutParams(dp(520), dp(186))
        })
        root.addView(content)
        setContentView(root)
        fadeZoomIn(content)
        root.skipOnTap { showIntroRust() }
        handler.postDelayed({ showIntroRust() }, 2200)
    }

    private fun showIntroRust() {
        stage = Stage.INTRO_RUST
        val root = baseLayout()
        val content = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
        }
        content.addView(ImageView(this).apply {
            setImageResource(R.drawable.rust_logo)
            layoutParams = LinearLayout.LayoutParams(dp(150), dp(156))
        })
        content.addView(spacer(16))
        content.addView(mkText("with Rust", 24f, Color.WHITE, bold = true))
        root.addView(content)
        setContentView(root)
        fadeZoomIn(content)
        root.skipOnTap { showLicense() }
        handler.postDelayed({ showLicense() }, 2200)
    }

    /** Fade-in + zoom halus (0,90 -> 1,0) untuk intro. */
    private fun fadeZoomIn(view: View) {
        view.alpha = 0f
        view.scaleX = 0.90f
        view.scaleY = 0.90f
        view.animate()
            .alpha(1f)
            .scaleX(1f)
            .scaleY(1f)
            .setDuration(750)
            .start()
    }

    // =====================================================================
    // Panggung 3: teks lisensi + blok versi di bawahnya
    // =====================================================================

    private fun showLicense() {
        stage = Stage.LICENSE
        val root = baseLayout()
        root.addView(mkText("Informasi Hukum  ·  Legal Notice", 15f, 0xFFE0E0E0.toInt(), bold = true))
        root.addView(spacer(14))

        val scrollContent = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
        }
        scrollContent.addView(TextView(this).apply {
            text = LEGAL_TEXT
            textSize = 11f
            setTextColor(0xFFC9C9C9.toInt())
            setLineSpacing(3f, 1.18f)
            gravity = Gravity.CENTER
        })
        scrollContent.addView(spacer(18))
        scrollContent.addView(TextView(this).apply {
            text = versionInfo()
            textSize = 10f
            setTextColor(0xFF9E9E9E.toInt())
            setLineSpacing(2f, 1.15f)
            gravity = Gravity.CENTER
        })

        root.addView(ScrollView(this).apply {
            isFillViewport = true
            addView(scrollContent)
            layoutParams = LinearLayout.LayoutParams(dp(780), dp(310))
        })
        setContentView(root)
        root.skipOnTap { showPermissionGate() }
        handler.postDelayed({ showPermissionGate() }, 5200)
    }

    /** Blok versi di kaki teks lisensi: app, engine, format, perangkat, dll. */
    @Suppress("DEPRECATION")
    private fun versionInfo(): String {
        val vName: String
        val vCode: Long
        try {
            val pm = packageManager.getPackageInfo(packageName, 0)
            vName = pm.versionName ?: "?"
            vCode = if (Build.VERSION.SDK_INT >= 28) pm.longVersionCode else pm.versionCode.toLong()
        } catch (e: Exception) {
            return "Versi tidak tersedia"
        }
        val abi = Build.SUPPORTED_ABIS.firstOrNull() ?: "?"
        return "─────────────\n" +
            "Versi aplikasi : $vName (build $vCode)\n" +
            "Engine native  : ${describeNativeVersion()}\n" +
            "Format arsip   : v1   ·   Plugin API : v1   ·   Packer : $vName\n" +
            "Perangkat      : Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT}), $abi\n" +
            "Dibangun dengan Rust · kode MIT · logo Rust © Mozilla (CC BY 4.0)"
    }

    // =====================================================================
    // Panggung 4: Menu Izin (gerbang sebelum loading)
    // =====================================================================

    private fun showPermissionGate() {
        stage = Stage.PERMISSION
        val root = baseLayout()
        root.addView(mkText("Menu Izin", 26f, Color.WHITE, bold = true))
        root.addView(spacer(14))

        val info = TextView(this).apply {
            textSize = 14f
            setTextColor(0xFFE0E0E0.toInt())
            gravity = Gravity.CENTER
        }
        root.addView(info)
        root.addView(spacer(10))
        val folderInfo = mkText("", 11f, 0xFF9A9A9A.toInt())
        root.addView(folderInfo)
        root.addView(spacer(18))

        val row = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER
        }

        if (hasFilePermission()) {
            // Izin sudah diberikan: siapkan folder tujuan, minta "relog".
            ensureFolders()
            info.text = "Izin diberikan ✓\n\nSilakan relog untuk masuk ke menu utama."
            folderInfo.text = folderStatus()
            row.addView(Button(this).apply {
                text = "Relog → Menu Utama"
                setOnClickListener {
                    ensureFolders()
                    showLoading()
                }
            })
            row.addView(spacer(12))
            row.addView(Button(this).apply {
                text = "Periksa ulang"
                setOnClickListener { showPermissionGate() }
            })
        } else {
            info.text = "Izin belum diberikan.\n\n" +
                "sarust butuh izin akses file untuk membaca OBB dan mod milikmu.\n" +
                "Setelah izin diberikan, kembali ke aplikasi — menu ini akan memperbarui sendiri."
            folderInfo.text = "Folder obb/ data/ plugins/ dibuat otomatis setelah izin diberikan."
            row.addView(Button(this).apply {
                text = "Minta izin akses file"
                setOnClickListener { requestFilePermission() }
            })
            row.addView(spacer(12))
            row.addView(Button(this).apply {
                text = "Buka pengaturan izin"
                setOnClickListener { openPermissionSettings() }
            })
            row.addView(spacer(12))
            row.addView(Button(this).apply {
                text = "Periksa ulang"
                setOnClickListener { showPermissionGate() }
            })
        }
        root.addView(row)
        setContentView(root)
    }

    // =====================================================================
    // Panggung 5: loading (folder tujuan dipastikan ada di sini)
    // =====================================================================

    private fun showLoading() {
        stage = Stage.LOADING
        ensureFolders()
        val root = baseLayout()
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
                cekDanMasuk()
                return
            }
            status.text = LOADING_STEPS[i]
            bar.progress = (i + 1) * 100
            handler.postDelayed({ step(i + 1) }, 550)
        }
        step(0)
    }

    // =====================================================================
    // Panggung 6: menu utama
    // =====================================================================

    // =====================================================================
    // Panggung 6: menu game (gaya game acuan; aset dari OBB milik user)
    // =====================================================================

    /**
     * Gerbang masuk setelah loading:
     * - OBB belum ada  -> halaman kompiler (nyatu dengan muat ulang/relog)
     * - OBB terdeteksi -> menu game yang sudah memuat aset dari OBB
     */
    private fun cekDanMasuk() {
        if (deteksiObb() != null) showMenuGame() else showPageKompiler()
    }

    private data class AsetGame(val latar: String?, val tombol: String?)

    private fun showMenuGame() {
        stage = Stage.MENU
        val rootMuat = baseLayout()
        rootMuat.gravity = Gravity.CENTER
        rootMuat.addView(mkText("Memuat aset menu…", 14f, 0xFFE0E0E0.toInt()))
        setContentView(rootMuat)
        Thread {
            val aset = muatAsetGame()
            runOnUiThread { gambarMenuGame(aset) }
        }.start()
    }

    /** Cari & dekode aset UI dari OBB — nama ditemukan saat runtime. */
    private fun muatAsetGame(): AsetGame {
        val obb = deteksiObb() ?: return AsetGame(null, null)
        return try {
            System.loadLibrary("sarust")
            val polaLatar = listOf("loadsc", "splash", "title", "menu", "front", "loading")
            val polaTombol = listOf("btn", "button", "fegen", "panl", "panel", "play")
            var latar: Triple<Int, String, String>? = null
            var tombol: Triple<Int, String, String>? = null
            for (db in nativeAsetDb(obb.absolutePath).lines().filter { it.isNotBlank() }) {
                for (n in nativeAsetDaftarTekstur(obb.absolutePath, db).lines().filter { it.isNotBlank() }) {
                    val ln = n.lowercase()
                    polaLatar.forEachIndexed { i, p ->
                        if (ln.contains(p) && (latar == null || i < latar!!.first)) {
                            latar = Triple(i, db, n)
                        }
                    }
                    polaTombol.forEachIndexed { i, p ->
                        if (ln.contains(p) && (tombol == null || i < tombol!!.first)) {
                            tombol = Triple(i, db, n)
                        }
                    }
                }
            }
            fun muat(k: Triple<Int, String, String>?): String? {
                if (k == null) return null
                val out = File(cacheDir, "aset-${k.third}.png")
                if (out.isFile && out.length() > 0) return out.absolutePath
                val rc = nativeAsetTeksturPng(obb.absolutePath, k.second, k.third, out.absolutePath)
                return if (rc == 0) out.absolutePath else null
            }
            AsetGame(muat(latar), muat(tombol))
        } catch (t: Throwable) {
            AsetGame(null, null)
        }
    }

    private fun gambarMenuGame(aset: AsetGame) {
        val root = FrameLayout(this)

        // Latar: tekstur dari OBB bila ada, else warna gelap polos.
        if (aset.latar != null) {
            root.addView(ImageView(this).apply {
                scaleType = ImageView.ScaleType.FIT_XY
                setImageBitmap(BitmapFactory.decodeFile(aset.latar))
            }, FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT,
                FrameLayout.LayoutParams.MATCH_PARENT
            ))
        } else {
            root.addView(View(this).apply {
                setBackgroundColor(0xFF15171D.toInt())
            }, FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT,
                FrameLayout.LayoutParams.MATCH_PARENT
            ))
        }

        val isi = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL
        }
        isi.addView(View(this), LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f
        ))

        val baris = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER
        }
        baris.addView(btnGame("TERUSKAN", aset.tombol) { showPageGame() })
        baris.addView(btnGame("MULAI BARU", aset.tombol) { showPageGame() })
        baris.addView(btnGame("MUAT PERMAINAN", aset.tombol) { showPageLoad() })
        baris.addView(btnGame("SETELAN", aset.tombol) { showPageSetelan() })
        isi.addView(baris)
        isi.addView(spacer(6))
        isi.addView(btnMenu("MOD — menyusul") {
            toast("Menu mod sedang disiapkan — menyusul.")
        })
        isi.addView(spacer(10))
        isi.addView(mkText(
            "Masuk menu berhasil — aset dimuat dari OBB milikmu",
            10f, 0xFFDDDDDD.toInt()
        ))
        isi.addView(spacer(12))

        root.addView(isi, FrameLayout.LayoutParams(
            FrameLayout.LayoutParams.MATCH_PARENT,
            FrameLayout.LayoutParams.MATCH_PARENT
        ))

        // Penanda kecil milik kita (kiri atas).
        root.addView(mkText("sarust", 12f, 0xFF8CE99A.toInt(), bold = true),
            FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.WRAP_CONTENT,
                FrameLayout.LayoutParams.WRAP_CONTENT
            ).apply {
                gravity = Gravity.TOP or Gravity.START
                setMargins(dp(16), dp(12), 0, 0)
            })

        setContentView(root)
        cobaFontObb(root)
    }

    /** Tombol menu bergaya game: panel belah-dua (atau tekstur tombol dari OBB). */
    private fun btnGame(label: String, bgPath: String?, onClick: () -> Unit): FrameLayout {
        val wrap = FrameLayout(this).apply {
            layoutParams = LinearLayout.LayoutParams(dp(300), dp(64)).apply {
                setMargins(dp(8), 0, dp(8), 0)
            }
        }
        val lpIsi = FrameLayout.LayoutParams(
            FrameLayout.LayoutParams.MATCH_PARENT,
            FrameLayout.LayoutParams.MATCH_PARENT
        )
        if (bgPath != null) {
            wrap.addView(ImageView(this).apply {
                scaleType = ImageView.ScaleType.FIT_XY
                setImageBitmap(BitmapFactory.decodeFile(bgPath))
            }, lpIsi)
        } else {
            wrap.addView(PanelView(this, 0xFFDCDCDC.toInt(), 0xFF8F8F8F.toInt()), lpIsi)
        }
        wrap.addView(
            mkText(label, 15f, 0xFF141414.toInt(), bold = true),
            FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.WRAP_CONTENT,
                FrameLayout.LayoutParams.WRAP_CONTENT,
                Gravity.CENTER
            )
        )
        wrap.setOnClickListener { onClick() }
        return wrap
    }

    /** Panel tombol belah-dua diagonal (fallback bila tekstur tombol tidak ada). */
    private class PanelView(
        context: android.content.Context,
        private val muda: Int,
        private val tua: Int,
    ) : View(context) {
        override fun onDraw(canvas: Canvas) {
            val w = width.toFloat()
            val h = height.toFloat()
            val p = Paint()
            p.color = tua
            canvas.drawRect(0f, 0f, w, h, p)
            p.color = muda
            val path = Path()
            path.moveTo(0f, 0f)
            path.lineTo(w * 0.55f, 0f)
            path.lineTo(w * 0.35f, h)
            path.lineTo(0f, h)
            path.close()
            canvas.drawPath(path, p)
        }
    }

    // =====================================================================
    // Halaman: START GAME (loading -> placeholder gameplay)
    // =====================================================================

    private fun showPageGame() {
        val root = baseLayout()
        root.gravity = Gravity.CENTER
        val body = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
        }
        val spinner = ProgressBar(this)
        body.addView(spinner)
        body.addView(spacer(12))
        val teks = mkText("Memuat data…", 16f, 0xFFFFFFFF.toInt(), bold = true)
        body.addView(teks)
        body.addView(spacer(6))
        body.addView(mkText("Mohon tunggu, data sedang disiapkan.", 11f, 0xFFB5B5B5.toInt()))
        root.addView(body)
        setContentView(root)

        val obb = deteksiObb()
        if (obb == null) {
            spinner.visibility = View.GONE
            teks.text = "OBB tidak terdeteksi"
            teks.setTextColor(0xFFFF6B6B.toInt())
            body.addView(spacer(10))
            body.addView(mkText(
                "Tidak ada berkas main.<versi>.id.sarust.app.obb di\n${obbDir().absolutePath}",
                11f, 0xFFB5B5B5.toInt()
            ))
            body.addView(spacer(14))
            body.addView(btnMenu("KEMBALI KE MENU") { showMenuGame() })
            return
        }

        val tahap = listOf(
            "Memindai OBB…",
            "Memuat data modpack…",
            "Menyiapkan gameplay…",
        )
        handler.post(object : Runnable {
            var i = 0
            override fun run() {
                if (i < tahap.size) {
                    teks.text = tahap[i]
                    i++
                    handler.postDelayed(this, 550)
                } else {
                    showHalamanGame()
                }
            }
        })
    }

    /** Placeholder gameplay — diganti engine sungguhan di iterasi berikut. */
    private fun showHalamanGame() {
        val root = baseLayout()
        root.gravity = Gravity.CENTER
        val body = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
        }
        body.addView(mkText("GAME DIJALANKAN DI SINI", 28f, 0xFFFFFFFF.toInt(), bold = true))
        body.addView(spacer(8))
        body.addView(mkText(
            "Nantinya area ini digambar engine (dunia + HUD).\nSekadar penanda halaman gameplay.",
            12f, 0xFFB5B5B5.toInt()
        ))
        body.addView(spacer(18))
        body.addView(btnMenu("KEMBALI KE MENU") { showMenuGame() })
        root.addView(body)
        setContentView(root)
    }

    // =====================================================================
    // Halaman: LOAD GAME (deteksi data save)
    // =====================================================================

    private fun showPageLoad() {
        val root = baseLayout()
        root.gravity = Gravity.CENTER_HORIZONTAL
        val scroll = ScrollView(this)
        val body = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
        }
        body.addView(spacer(8))
        body.addView(mkText("LOAD GAME", 24f, 0xFFFFFFFF.toInt(), bold = true))
        body.addView(spacer(12))

        val saves = scanSaves()
        if (saves.isEmpty()) {
            body.addView(mkText("Belum ada data save terdeteksi.", 13f, 0xFFFFB86B.toInt(), bold = true))
            body.addView(spacer(6))
            body.addView(mkText(
                "Letak save: ${File(dataDir(), "saves").absolutePath}\nSimpan file save di situ agar terdeteksi.",
                10f, 0xFFB5B5B5.toInt()
            ))
        } else {
            body.addView(mkText("${saves.size} save terdeteksi:", 12f, 0xFF8CE99A.toInt()))
            body.addView(spacer(6))
            val tanggal = SimpleDateFormat("dd/MM/yyyy HH:mm", Locale.US)
            for (f in saves) {
                body.addView(mkText(
                    "• ${f.name}  —  ${fmtSize(f.length())}  —  ${tanggal.format(Date(f.lastModified()))}",
                    11f, 0xFFE0E0E0.toInt()
                ))
                body.addView(spacer(2))
            }
        }
        body.addView(spacer(16))
        body.addView(btnMenu("MUAT ULANG") { showPageLoad() })
        body.addView(spacer(8))
        body.addView(btnMenu("KEMBALI KE MENU") { showMenuGame() })
        scroll.addView(body)
        root.addView(scroll)
        setContentView(root)
    }

    // =====================================================================
    // Halaman: SETELAN (info, aset/font dari OBB, kompiler, izin)
    // =====================================================================

    private fun showPageSetelan() {
        val root = baseLayout()
        root.gravity = Gravity.CENTER_HORIZONTAL
        val scroll = ScrollView(this)
        val body = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
        }
        body.addView(spacer(8))
        body.addView(mkText("SETELAN", 24f, 0xFFFFFFFF.toInt(), bold = true))
        body.addView(spacer(10))

        val obb = deteksiObb()
        val info = StringBuilder()
        info.append("Versi app        : ${BuildConfig.VERSION_NAME} (kode ${BuildConfig.VERSION_CODE})\n")
        info.append("Engine native    : ").append(describeNativeVersion()).append('\n')
        info.append("Izin akses file  : ").append(if (hasFilePermission()) "OK" else "BELUM").append('\n')
        info.append("OBB              : ")
            .append(obb?.let { "${it.name} (${fmtSize(it.length())})" } ?: "TIDAK TERDETEKSI").append('\n')
        info.append("Mod terdeteksi   : ").append(scanMods().size).append(" berkas\n")
        info.append("Save terdeteksi  : ").append(scanSaves().size).append(" berkas\n")
        info.append('\n')
        info.append("Folder OBB  : ").append(obbDir().absolutePath).append('\n')
        info.append("Folder data : ").append(dataDir().absolutePath).append('\n')
        info.append("Folder log  : ").append(File(sarustDir(), "logs").absolutePath)
        body.addView(mkText(info.toString(), 11f, 0xFFE0E0E0.toInt()))
        body.addView(spacer(12))

        statusText = TextView(this).apply {
            textSize = 11f
            setTextColor(0xFFB5B5B5.toInt())
            gravity = Gravity.START
            layoutParams = LinearLayout.LayoutParams(dp(640), LinearLayout.LayoutParams.WRAP_CONTENT)
        }
        body.addView(statusText)
        body.addView(spacer(10))

        body.addView(btnMenu("MUAT ASET & FONT DARI OBB") { muatAsetDariObb() })
        body.addView(spacer(8))
        body.addView(btnMenu("KOMPILER DATA MODPACK") { showPageKompiler() })
        body.addView(spacer(8))

        val izin = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER
        }
        izin.addView(Button(this).apply {
            text = "Minta izin akses file"
            setOnClickListener { requestFilePermission() }
        })
        izin.addView(spacer(10))
        izin.addView(Button(this).apply {
            text = "Buka pengaturan izin"
            setOnClickListener { openPermissionSettings() }
        })
        body.addView(izin)
        body.addView(spacer(8))
        body.addView(btnMenu("PERIKSA ULANG") { refreshStatus() })
        body.addView(spacer(8))
        body.addView(btnMenu("KEMBALI KE MENU") { showMenuGame() })
        body.addView(spacer(10))

        scroll.addView(body)
        root.addView(scroll)
        setContentView(root)
        refreshStatus()
        cobaFontObb(root)
    }

    /** Tombol menu berukuran seragam. */
    private fun btnMenu(label: String, onClick: () -> Unit): Button = Button(this).apply {
        text = label
        textSize = 14f
        layoutParams = LinearLayout.LayoutParams(dp(360), LinearLayout.LayoutParams.WRAP_CONTENT)
        setOnClickListener { onClick() }
    }

    private fun toast(pesan: String) {
        android.widget.Toast.makeText(this, pesan, android.widget.Toast.LENGTH_SHORT).show()
    }

    // =====================================================================
    // Deteksi OBB, mod, save (folder aplikasi sendiri — tanpa izin khusus)
    // =====================================================================

    private var obbDirTersimpan: File? = null

    /**
     * Semua kandidat folder OBB: hasil API getObbDirs() (Android/obb/<paket> —
     * dijamin bisa ditulis aplikasi), lalu fallback folder app-specific
     * (beberapa perangkat menolak Android/obb lewat path mentah).
     */
    private fun daftarDirObb(): List<File> {
        val hasil = ArrayList<File>()
        try {
            getObbDirs()?.filterNotNullTo(hasil)
        } catch (_: Exception) {
        }
        getExternalFilesDir(null)?.let { hasil.add(File(it, "obb")) }
        hasil.add(File(Environment.getExternalStorageDirectory(), "Android/obb/$packageName"))
        // Unikkan berdasarkan path absolut.
        return hasil.distinctBy { it.absolutePath }
    }

    /** Folder OBB yang dipakai untuk menulis hasil kompiler (hasil uji tulis). */
    private fun obbDir(): File {
        obbDirTersimpan?.let { return it }
        val dipilih = daftarDirObb().firstOrNull { ujiTulis(it) }
            ?: daftarDirObb().first()
        obbDirTersimpan = dipilih
        return dipilih
    }

    /** Pastikan folder bisa dibuat & ditulis (probe buat-hapus berkas). */
    private fun ujiTulis(dir: File): Boolean = try {
        dir.mkdirs()
        val probe = File(dir, ".probe-sarust")
        val ok = probe.createNewFile()
        if (ok) probe.delete()
        ok && dir.isDirectory
    } catch (_: Exception) {
        false
    }

    /** Folder data milik aplikasi: Android/data/id.sarust.app/files/. */
    private fun dataDir(): File =
        getExternalFilesDir(null)
            ?: File(Environment.getExternalStorageDirectory(), "Android/data/$packageName/files")

    /**
     * Cari OBB dengan penamaan standar: main.<versi>.id.sarust.app.obb.
     * Bila tidak ada yang persis, longgarkan ke *.id.sarust.app.obb.
     */
    private fun deteksiObb(): File? {
        val utama = Regex("""main\.\d+\.id\.sarust\.app\.obb""")
        val semua = daftarDirObb().flatMap { dir ->
            dir.listFiles()?.filter { it.isFile && it.name.endsWith(".obb") } ?: emptyList()
        }
        return semua.filter { utama.matches(it.name) }.maxByOrNull { it.lastModified() }
            ?: semua.filter { it.name.endsWith(".id.sarust.app.obb") }.maxByOrNull { it.lastModified() }
    }

    /** Path tujuan baku hasil kompiler: main.<versi>.id.sarust.app.obb. */
    private fun obbTargetPath(): String =
        File(obbDir(), "main.${BuildConfig.VERSION_CODE}.id.sarust.app.obb").absolutePath

    /** Scan mod biasa (.so, .dll, .cfg, .dff, dst.) di files/mods/. */
    private fun scanMods(): List<File> {
        val dir = File(dataDir(), "mods")
        if (!dir.isDirectory) return emptyList()
        return dir.walkTopDown().maxDepth(5).filter { it.isFile }.toList()
    }

    /** Scan data save di files/saves/. */
    private fun scanSaves(): List<File> {
        val dir = File(dataDir(), "saves")
        if (!dir.isDirectory) return emptyList()
        return dir.walkTopDown().maxDepth(3).filter { it.isFile }.toList()
            .sortedByDescending { it.lastModified() }
    }

    private fun fmtSize(bytes: Long): String = when {
        bytes >= 1024 * 1024 -> "%.1f MB".format(Locale.US, bytes / 1048576.0)
        bytes >= 1024 -> "%.1f KB".format(Locale.US, bytes / 1024.0)
        else -> "$bytes B"
    }

    /** Ambil font (.ttf/.otf) dari OBB bila ada, pasang ke seluruh tampilan. */
    private fun muatAsetDariObb() {
        val obb = deteksiObb()
        if (obb == null) {
            statusText.text = "OBB tidak terdeteksi — tidak ada aset yang bisa diambil."
            return
        }
        val fontDanJumlah = try {
            System.loadLibrary("sarust")
            val f = (nativeAsetCari(obb.absolutePath, ".ttf") + "\n" +
                    nativeAsetCari(obb.absolutePath, ".otf"))
                .lines().filter { it.isNotBlank() }
            val t = nativeAsetCari(obb.absolutePath, "texdb/").lines().filter { it.isNotBlank() }.size
            Pair(f, t)
        } catch (t: Throwable) {
            statusText.text = "Native belum termuat: $t"
            return
        }
        val font = fontDanJumlah.first
        val jumlah = fontDanJumlah.second
        if (font.isNotEmpty()) {
            val out = File(cacheDir, "ui-font.ttf")
            val rc = nativeAsetEkstrak(obb.absolutePath, font[0], out.absolutePath)
            if (rc == 0) {
                val tf = Typeface.createFromFile(out)
                terapkanFont(window.decorView, tf)
                statusText.text =
                    "Font '${font[0]}' dari OBB terpasang. Basis tekstur di OBB: $jumlah."
                return
            }
        }
        statusText.text = "Font TTF tidak ada di OBB (font game berbasis tekstur — wajar)." +
                "\nBasis tekstur terdeteksi di OBB: $jumlah. Ekstrak aset lain menyusul."
    }

    /** Terapkan typeface ke seluruh TextView turunan. */
    private fun terapkanFont(view: View, tf: Typeface) {
        if (view is TextView) view.typeface = tf
        if (view is android.view.ViewGroup) {
            for (i in 0 until view.childCount) terapkanFont(view.getChildAt(i), tf)
        }
    }

    /** Coba pasang font hasil ekstrak sebelumnya (bila ada). */
    private fun cobaFontObb(root: View) {
        val f = File(cacheDir, "ui-font.ttf")
        if (f.isFile) {
            try {
                terapkanFont(root, Typeface.createFromFile(f))
            } catch (_: Exception) {
            }
        }
    }

    // =====================================================================
    // Halaman: Kompiler data modpack -> main.<versi>.id.sarust.app.obb
    // =====================================================================

    // =====================================================================
    // Halaman: Kompiler data modpack (nyatu dengan muat ulang/relog)
    // =====================================================================

    private fun showPageKompiler() {
        muatPilihan()
        val root = baseLayout()
        root.gravity = Gravity.CENTER_HORIZONTAL
        val scroll = ScrollView(this)
        val body = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
        }

        body.addView(spacer(8))
        body.addView(mkText("Kompiler data modpack", 22f, 0xFFFFFFFF.toInt(), bold = true))
        body.addView(spacer(6))
        val obb = deteksiObb()
        if (obb == null) {
            body.addView(mkText(
                "OBB belum ada — jalankan compile, lalu tekan MUAT ULANG (RELOG).",
                12f, 0xFFFFB86B.toInt(), bold = true
            ))
        } else {
            body.addView(mkText(
                "OBB terdeteksi: ${obb.name} — compile ulang akan menimpanya.",
                11f, 0xFF8CE99A.toInt()
            ))
        }
        body.addView(spacer(4))
        body.addView(mkText(
            "Hasil selalu bernama main.<versi>.id.sarust.app.obb dan langsung\n" +
                "disimpan ke folder OBB aplikasi (Android/obb/id.sarust.app/,\n" +
                "fallback otomatis bila perangkat menolak) — tanpa pilih output.",
            11f, 0xFFB5B5B5.toInt()
        ))
        body.addView(spacer(10))

        body.addView(folderRow("Asal  :", REQ_PICK_SRC))
        body.addView(spacer(8))

        compileBtn = Button(this).apply {
            text = "Mulai compile"
            setOnClickListener { mulaiCompile() }
        }
        body.addView(compileBtn)
        body.addView(spacer(6))

        compileBar = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply {
            max = 100
            layoutParams = LinearLayout.LayoutParams(dp(640), LinearLayout.LayoutParams.WRAP_CONTENT)
        }
        body.addView(compileBar)
        body.addView(spacer(4))

        compileStatus = TextView(this).apply {
            textSize = 11f
            setTextColor(0xFFE0E0E0.toInt())
            gravity = Gravity.START
            text = "Siap. Folder asal = isi data modpack (mis. Android/data/<paket>/files)."
            layoutParams = LinearLayout.LayoutParams(dp(640), LinearLayout.LayoutParams.WRAP_CONTENT)
        }
        body.addView(compileStatus)
        body.addView(spacer(12))

        body.addView(btnMenu("MUAT ULANG (RELOG)") { cekDanMasuk() })
        body.addView(spacer(8))
        body.addView(btnMenu("SETELAN") { showPageSetelan() })
        body.addView(spacer(10))

        scroll.addView(body)
        root.addView(scroll)
        setContentView(root)
    }

    /** Satu baris pemilih folder: label + path + tombol Pilih. */
    private fun folderRow(label: String, reqCode: Int): LinearLayout {
        val row = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            layoutParams = LinearLayout.LayoutParams(dp(640), LinearLayout.LayoutParams.WRAP_CONTENT)
        }
        row.addView(TextView(this).apply {
            text = label
            textSize = 11f
            setTextColor(0xFFB5B5B5.toInt())
            layoutParams = LinearLayout.LayoutParams(dp(64), LinearLayout.LayoutParams.WRAP_CONTENT)
        })
        val pathView = TextView(this).apply {
            textSize = 11f
            setTextColor(0xFFE0E0E0.toInt())
            gravity = Gravity.START
            layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
        }
        // Isi dari nilai tersimpan bila ada, lalu ikat ke field untuk pembaruan.
        pathView.text = if (srcPath.isEmpty()) "(belum dipilih)" else srcPath
        srcLabel = pathView
        row.addView(pathView)
        row.addView(Button(this).apply {
            text = "Pilih"
            textSize = 11f
            setOnClickListener { pickFolder(reqCode) }
        })
        return row
    }

    // =====================================================================
    // Kompiler aset: pilih folder, jalankan build native, tampilkan progres
    // =====================================================================

    private fun pickFolder(reqCode: Int) {
        val i = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE)
        try {
            startActivityForResult(i, reqCode)
        } catch (e: Exception) {
            compileStatus.text = "Tidak ada pemilih folder: ${e.message}"
        }
    }

    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (resultCode != RESULT_OK) return
        val uri = data?.data ?: return
        val path = treeUriToPath(uri)
        if (path == null) {
            compileStatus.text =
                "Folder tidak dikenali — pilih dari penyimpanan internal (biasanya \"Internal storage\")."
            return
        }
        when (requestCode) {
            REQ_PICK_SRC -> {
                srcPath = path
                srcLabel.text = path
                simpanPilihan()
            }
        }
    }

    /** Terjemahkan uri tree SAF (mis. "primary:Download/x") ke path absolut. */
    private fun treeUriToPath(uri: Uri): String? {
        val docId = try {
            DocumentsContract.getTreeDocumentId(uri)
        } catch (e: Exception) {
            return null
        }
        val bagi = docId.split(":", limit = 2)
        if (bagi[0] != "primary") return null
        val base = Environment.getExternalStorageDirectory().absolutePath
        val rel = bagi.getOrElse(1) { "" }
        return if (rel.isEmpty()) base else "$base/$rel"
    }

    private fun prefs(): SharedPreferences = getSharedPreferences("sarust", MODE_PRIVATE)

    private fun simpanPilihan() {
        prefs().edit().putString("src", srcPath).apply()
    }

    private fun muatPilihan() {
        srcPath = prefs().getString("src", "") ?: ""
    }

    private fun mulaiCompile() {
        if (compiling) return
        if (!hasFilePermission()) {
            compileStatus.text = "Berikan izin akses file dulu (tombol di bawah)."
            return
        }
        if (srcPath.isEmpty() || !File(srcPath).isDirectory) {
            compileStatus.text = "Folder asal belum dipilih / tidak ditemukan."
            return
        }
        // Output selalu ke folder OBB aplikasi dengan nama standar — tanpa
        // pilihan; folder dibuat otomatis, dengan fallback bila perangkat
        // menolak Android/obb.
        val dirObb = obbDir()
        if (!ujiTulis(dirObb)) {
            compileStatus.text = "Folder OBB tidak bisa ditulis: ${dirObb.absolutePath}"
            return
        }
        val tujuan = obbTargetPath()
        compiling = true
        compileBtn.isEnabled = false
        compileBar.progress = 0
        compileBar.isIndeterminate = true
        compileStatus.text = "Menyiapkan… (output: $tujuan)"
        handler.post(pollCompile)
        Thread {
            val rc = try {
                System.loadLibrary("sarust")
                nativeBuild(srcPath, tujuan)
            } catch (t: Throwable) {
                -1
            }
            runOnUiThread {
                compiling = false
                compileBtn.isEnabled = true
                compileBar.isIndeterminate = false
                val ringkas = try {
                    nativeBuildSummary()
                } catch (t: Throwable) {
                    t.toString()
                }
                if (rc == 0) {
                    compileBar.progress = compileBar.max
                    compileStatus.text = "Selesai. $ringkas"
                } else if (rc == 2) {
                    compileStatus.text = "Build lain masih berjalan — tunggu selesai."
                } else {
                    compileStatus.text = ringkas.ifEmpty { "Gagal (kode $rc)." }
                }
            }
        }.start()
    }

    private val pollCompile = object : Runnable {
        override fun run() {
            if (!compiling) return
            try {
                val p = nativeBuildProgress().split("|", limit = 4)
                val done = p[0].toIntOrNull() ?: 0
                val total = p[1].toIntOrNull() ?: 0
                val fase = p.getOrElse(2) { "" }
                val pesan = p.getOrElse(3) { "" }
                if (total > 0) {
                    compileBar.isIndeterminate = false
                    compileBar.max = total
                    compileBar.progress = done
                    compileStatus.text = "[$fase] $done/$total — $pesan"
                } else {
                    compileStatus.text = "[$fase] $pesan"
                }
            } catch (_: Throwable) {
            }
            handler.postDelayed(this, 250)
        }
    }

    // =====================================================================
    // Status, izin, dan folder tujuan
    // =====================================================================

    private fun refreshStatus() {
        val sb = StringBuilder()
        sb.append("Izin akses file : ")
            .append(if (hasFilePermission()) "OK" else "BELUM")
            .append('\n')
        sb.append("Engine native   : ").append(describeNativeVersion()).append('\n')
        sb.append('\n')
        sb.append(folderStatus()).append('\n').append('\n')
        sb.append(describeObb())
        statusText.text = sb.toString()
    }

    /**
     * Struktur folder:
     *   Android/data/id.sarust.app/files/{mods, saves} — mod & data save
     *   Android/obb/id.sarust.app/                     — hasil kompiler (OBB)
     *   /sarust/logs/                                  — log crash & panic
     * Dibuat otomatis; kosong tidak apa-apa.
     */
    private fun ensureFolders(): Boolean {
        return try {
            listOf(
                File(dataDir(), "mods"),
                File(dataDir(), "saves"),
                File(sarustDir(), "logs"),
            ).forEach { it.mkdirs() }
            true
        } catch (e: Exception) {
            false
        }
    }

    private fun folderStatus(): String {
        val mods = File(dataDir(), "mods").isDirectory
        val saves = File(dataDir(), "saves").isDirectory
        val logs = File(sarustDir(), "logs").isDirectory
        return if (mods && saves && logs) {
            "Folder siap:\n - ${dataDir().absolutePath}/{mods, saves}\n - ${File(sarustDir(), "logs").absolutePath}"
        } else {
            "Folder belum lengkap (tekan Periksa ulang setelah izin diberikan)"
        }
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
        val obb = deteksiObb()
            ?: return "OBB: TIDAK TERDETEKSI (harap di ${obbDir().absolutePath})"
        return "OBB terdeteksi: ${obb.name} (${fmtSize(obb.length())})"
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

    /** Siapkan folder log crash native + panic hook (sekali panggil). */
    private external fun nativeInit(logDir: String)

    /** Jalankan kompiler aset: 0 = berhasil, 1 = gagal, 2 = sibuk, 3 = argumen salah. */
    private external fun nativeBuild(src: String, dst: String): Int

    /** Progres terkini: "done|total|fase|pesan". */
    private external fun nativeBuildProgress(): String

    /** Ringkasan hasil build terakhir. */
    private external fun nativeBuildSummary(): String

    /** Cari nama aset di OBB yang mengandung `pola` (dipisah baris). */
    private external fun nativeAsetCari(obbPath: String, pola: String): String

    /** Ekstrak satu aset dari OBB ke berkas tujuan: 0 = berhasil. */
    private external fun nativeAsetEkstrak(obbPath: String, nama: String, keluar: String): Int

    /** Daftar basis database tekstur di OBB (dipisah baris). */
    private external fun nativeAsetDb(obbPath: String): String

    /** Daftar nama tekstur dalam satu database (dipisah baris). */
    private external fun nativeAsetDaftarTekstur(obbPath: String, db: String): String

    /** Dekode satu tekstur dari OBB menjadi PNG: 0 = berhasil. */
    private external fun nativeAsetTeksturPng(
        obbPath: String,
        db: String,
        nama: String,
        keluar: String,
    ): Int

    // =====================================================================
    // Pembantu tampilan
    // =====================================================================

    private fun baseLayout(): LinearLayout = LinearLayout(this).apply {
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
        private const val REQ_PICK_SRC = 1002
        private const val REQ_PICK_DST = 1003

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
            "Engine sarust ditulis dari nol dalam Rust melalui proses implementasi independen: perilaku " +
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
