package id.sarust.app

import android.app.Activity
import android.content.Intent
import android.content.SharedPreferences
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
import android.provider.DocumentsContract
import android.provider.Settings
import android.view.Gravity
import android.view.View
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
 * Alur masuk sarust (landscape, layar penuh sejak awal):
 *
 *   1. Intro "Created by" — logo Prixma Studio (fade + zoom halus)
 *   2. Intro "with Rust"  — logo Rust (fade + zoom halus; ketuk = skip)
 *   3. Teks lisensi       — legal text + blok versi di bawahnya
 *   4. Menu Izin          — gerbang izin: belum diberikan -> menu izin;
 *                           sudah diberikan -> "silakan relog" -> menu utama
 *   5. Loading            — modpack, OBB, data mod, engine (folder otomatis dibuat)
 *   6. Menu               — "Masuk menu berhasil"
 *
 * Folder tujuan (/sarust/{obb,data,plugins}) dibuat otomatis begitu izin
 * diberikan — kosong tidak apa-apa, yang penting struktur sesuai spesifikasi.
 */
class MainActivity : Activity() {

    private enum class Stage { INTRO_PRIXMA, INTRO_RUST, LICENSE, PERMISSION, LOADING, MENU }

    private var stage: Stage = Stage.INTRO_PRIXMA
    private lateinit var statusText: TextView
    private val handler = Handler(Looper.getMainLooper())

    // Kompiler aset (menu utama).
    private var srcPath: String = ""
    private var dstPath: String = ""
    private var compiling = false
    private lateinit var srcLabel: TextView
    private lateinit var dstLabel: TextView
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
                        "output  : $dstPath\n\n$sw"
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
    // Panggung 6: menu utama
    // =====================================================================

    private fun showMenu() {
        stage = Stage.MENU
        muatPilihan()
        val root = baseLayout()
        root.gravity = Gravity.CENTER_HORIZONTAL
        val scroll = ScrollView(this)
        val body = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
        }

        body.addView(ImageView(this).apply {
            setImageResource(R.mipmap.ic_launcher)
            layoutParams = LinearLayout.LayoutParams(dp(56), dp(56))
        })
        body.addView(spacer(8))
        body.addView(mkText("Masuk menu berhasil", 24f, 0xFF8CE99A.toInt(), bold = true))
        body.addView(spacer(4))
        body.addView(mkText(
            "Menu penuh dan start game menyusul di milestone berikutnya.",
            11f, 0xFFB5B5B5.toInt()
        ))
        body.addView(spacer(10))

        statusText = TextView(this).apply {
            textSize = 11f
            setTextColor(0xFFE0E0E0.toInt())
            gravity = Gravity.START
            layoutParams = LinearLayout.LayoutParams(dp(640), LinearLayout.LayoutParams.WRAP_CONTENT)
        }
        body.addView(statusText)
        body.addView(spacer(12))

        // ---- Kompiler aset ----
        body.addView(mkText("Kompiler aset", 15f, 0xFFFFFFFF.toInt(), bold = true))
        body.addView(mkText(
            "Pilih folder asal (isi data modpack) dan folder output, lalu tekan compile.",
            11f, 0xFFB5B5B5.toInt()
        ))
        body.addView(spacer(8))

        body.addView(folderRow("Asal  :", REQ_PICK_SRC))
        body.addView(spacer(4))
        body.addView(folderRow("Output:", REQ_PICK_DST))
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
            text = "Siap."
            layoutParams = LinearLayout.LayoutParams(dp(640), LinearLayout.LayoutParams.WRAP_CONTENT)
        }
        body.addView(compileStatus)
        body.addView(spacer(10))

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
        body.addView(buttons)

        scroll.addView(body)
        root.addView(scroll)
        setContentView(root)
        refreshStatus()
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
        val tersimpan = if (reqCode == REQ_PICK_SRC) srcPath else dstPath
        pathView.text = if (tersimpan.isEmpty()) "(belum dipilih)" else tersimpan
        if (reqCode == REQ_PICK_SRC) srcLabel = pathView else dstLabel = pathView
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
                if (dstPath.isEmpty()) {
                    dstPath = File(sarustDir(), "data/sarust").absolutePath
                    dstLabel.text = dstPath
                }
                simpanPilihan()
            }
            REQ_PICK_DST -> {
                dstPath = path
                dstLabel.text = path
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
        prefs().edit().putString("src", srcPath).putString("dst", dstPath).apply()
    }

    private fun muatPilihan() {
        srcPath = prefs().getString("src", "") ?: ""
        dstPath = prefs().getString("dst", "") ?: ""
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
        if (dstPath.isEmpty()) {
            compileStatus.text = "Folder output belum dipilih."
            return
        }
        compiling = true
        compileBtn.isEnabled = false
        compileBar.progress = 0
        compileBar.isIndeterminate = true
        compileStatus.text = "Menyiapkan…"
        handler.post(pollCompile)
        Thread {
            val rc = try {
                System.loadLibrary("sarust")
                nativeBuild(srcPath, dstPath)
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
     * Buat struktur folder tujuan sesuai spesifikasi:
     * /storage/emulated/0/sarust/{data, logs, plugins} — kosong tidak apa-apa.
     */
    private fun ensureFolders(): Boolean {
        if (!hasFilePermission()) return false
        return try {
            val base = sarustDir()
            val dirs = listOf(File(base, "data"), File(base, "logs"), File(base, "plugins"))
            dirs.forEach { it.mkdirs() }
            dirs.all { it.isDirectory }
        } catch (e: Exception) {
            false
        }
    }

    private fun folderStatus(): String {
        val base = sarustDir()
        val data = File(base, "data").isDirectory
        val logs = File(base, "logs").isDirectory
        val plugins = File(base, "plugins").isDirectory
        return if (data && logs && plugins) {
            "Folder siap: ${base.absolutePath}\n - data/   - logs/   - plugins/"
        } else {
            "Folder belum lengkap (butuh izin akses file)"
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
        if (!hasFilePermission()) {
            return "Data modpack: tidak bisa diperiksa (izin belum diberikan)"
        }
        val dataDir = File(sarustDir(), "data")
        if (!dataDir.isDirectory) {
            return "Data modpack: folder ${dataDir.absolutePath} belum ada."
        }
        val hasil = dataDir.walkTopDown()
            .maxDepth(2)
            .filter { it.isFile && it.name.equals("sarust.obb", ignoreCase = true) }
            .toList()
        if (hasil.isEmpty()) {
            return "Data modpack: belum ada sarust.obb — jalankan kompiler di bawah."
        }
        return hasil.joinToString("\n", prefix = "Data modpack ditemukan:\n") {
            " - ${it.parentFile?.name}/${it.name} (${it.length() / (1024 * 1024)} MB)"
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

    /** Siapkan folder log crash native + panic hook (sekali panggil). */
    private external fun nativeInit(logDir: String)

    /** Jalankan kompiler aset: 0 = berhasil, 1 = gagal, 2 = sibuk, 3 = argumen salah. */
    private external fun nativeBuild(src: String, dst: String): Int

    /** Progres terkini: "done|total|fase|pesan". */
    private external fun nativeBuildProgress(): String

    /** Ringkasan hasil build terakhir. */
    private external fun nativeBuildSummary(): String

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
