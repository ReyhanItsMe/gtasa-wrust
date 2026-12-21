# Penandatanganan APK sarust

Status: aktif sejak M0 (dibuat 2026-12-21). Dokumen ini menjelaskan apa yang
disimpan di mana, cara membuat ulang, dan cara merotasi kunci.

## Mengapa perlu tanda tangan?

Android hanya mengizinkan **update di atas APK yang sudah terinstal** bila
kedua APK punya tanda tangan yang sama. Tanpa kunci tetap, setiap build baru
dianggap aplikasi berbeda: harus uninstall dulu (data aplikasi hilang). Dengan
kunci ini, APK release dari CI bisa dipasang langsung sebagai update.

## Apa yang dibuat

| Item | Nilai |
| --- | --- |
| Berkas | `sarust-release.jks` (PKCS12) |
| Algoritma | RSA 2048, SHA256withRSA |
| Validitas | 10.000 hari (sampai 2054) |
| Alias | `sarust` |
| DName | `CN=sarust, OU=Development, O=Prixma Studio, L=Bandung, ST=West Java, C=ID` |
| Password | `storepass.txt` (dipakai untuk store **dan** key) |

## Di mana disimpan

1. **Lokal (backup utama):** `/home/user/secrets/` —
   `sarust-release.jks`, `storepass.txt`, `keystore-info.txt` (berisi
   fingerprint). Semua mode 600.
2. **GitHub Actions Secrets** (repo → Settings → Secrets and variables →
   Actions), empat buah:

   | Secret | Isi |
   | --- | --- |
   | `SARUST_KEYSTORE_B64` | isi keystore, base64 (`base64 -w0 sarust-release.jks`) |
   | `SARUST_KEYSTORE_PASSWORD` | password store |
   | `SARUST_KEY_ALIAS` | `sarust` |
   | `SARUST_KEY_PASSWORD` | password key (sama dengan store) |

**JANGAN PERNAH** menaruh `.jks`/password di repo, commit, issue, atau CI log.
`.gitignore` sudah memblokir `*.jks` dan `*.keystore` sebagai pagar tambahan.

## Cara kerja di CI

1. Job Android membaca empat secret itu sebagai environment variable.
2. `android/app/build.gradle` mendeteksi `SARUST_KEYSTORE_B64`, mendekripsinya
   ke berkas sementara, lalu memakainya sebagai `signingConfigs.release`.
3. `gradle :app:assembleRelease` menghasilkan APK release bertanda tangan,
   diunggah sebagai artifact **`sarust-release-apk`**.
4. `VERSION_CODE` diisi `github.run_number` otomatis, sehingga build mana pun
   bisa dipasang sebagai update (versi selalu naik).

Tanpa secret (mis. fork PR), build release fallback ke tanda tangan debug —
artefak tetap ada, tapi tidak untuk distribusi.

## Cara pakai (update dari HP)

```bash
# Pertama kali (atau pindah dari APK debug): hapus instalasi lama dulu
adb uninstall id.sarust.app
# Pasang release
adb install sarust-release-apk/app-release.apk

# Update berikutnya — langsung timpa, data aman
adb install -r app-release.apk
```

## Membuat keystore sendiri (manual, di PC sendiri)

```bash
keytool -genkeypair -v \
  -keystore sarust-release.jks -alias sarust \
  -keyalg RSA -keysize 2048 -sigalg SHA256withRSA \
  -validity 10000 -storetype PKCS12 \
  -dname "CN=sarust, OU=Development, O=Prixma Studio, C=ID"
```

Lalu isi keempat secret di GitHub (Settings → Secrets and variables →
Actions → New repository secret), dengan `SARUST_KEYSTORE_B64` =
`base64 -w0 sarust-release.jks` (tanpa baris baru).

## Merotasi kunci

1. Buat keystore baru (perintah di atas).
2. Update keempat secret dengan nilai baru.
3. Build berikutnya otomatis memakai kunci baru. CATATAN: HP yang sudah
   memakai APK bertanda tangan lama harus **uninstall + install** sekali
   (signature berbeda = bukan update).
4. Simpan fingerprint baru di `keystore-info.txt`.

## Peringatan penting

- **Keystore hilang = kunci update hilang selamanya.** Pengguna harus
  uninstall APK lama (data aplikasi hilang) untuk memasang build baru.
  Salin `sarust-release.jks` + `storepass.txt` ke backup offline
  (password manager / drive terenkripsi) SEKARANG, jangan menunda.
- Password jangan dikirim lewat chat/dokumen publik; simpan di password
  manager.
- Fingerprint kunci saat ini tercatat di `/home/user/secrets/keystore-info.txt`
  — cocokkan bila ragu keaslian APK.
