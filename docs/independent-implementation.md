# Proses implementasi independen sarust

Ini adalah **implementasi independen** yang menggunakan dokumentasi publik dan observasi
kotak hitam sebagai sumber spesifikasi. Ini **bukan proses "clean-room" formal** — satu orang
tidak memenuhi syarat clean-room. Jangan mengklaim proyek ini sebagai "clean-room".
Proses yang berlaku: perilaku game diamati sebagai kotak hitam, dicatat sebagai spesifikasi,
lalu diimplementasikan sendiri.

Sumber spesifikasi yang sah:

1. Observasi kotak hitam terhadap salinan game milik pengguna (dijalankan di perangkat
   pengguna, disusun dengan konfigurasi yang diketahui). Probe diagnostik yang menghasilkan
   ringkasan atau angka boleh digunakan untuk memahami format dan batas perilaku. Penemuan
   ditempatkan di kolom observasi terpisah di
   [`behavior-notes.md`](behavior-notes.md) dan diproses sebagai spesifikasi,
   bukan ditransfer langsung ke implementasi. Catatan ini adalah bukti proses implementasi
   independen.
2. Perilaku yang sudah dicatat harus tetap berada di jalur yang sama dengan versi
   seluler 3.0.0.
3. Dokumentasi format publik (misalnya halaman wiki format dan dokumentasi komunitas)
   boleh dijadikan sumber fakta format. **Kode hasil dekompilasi atau proyek reverse
   engineering tidak boleh disalin ataupun diterjemahkan — termasuk melalui asisten AI.**
   Kalau ragu apakah sebuah sumber berasal dari dekompilasi, jangan gunakan; cari fakta yang
   sama dari sumber dokumentasi publik atau buktikan sendiri dari data.

Praktik pengembangan:

1. Nama dan merek tidak muncul di kode maupun dokumen publik. Gunakan istilah "game acuan",
   "game asli", atau "permainan yang didukung" di dokumentasi internal.
2. Jangan menambahkan aset pihak ketiga ke dalam repo atau artefak rilis.
3. Pengembang harus meninjau `behavior-notes.md` sebelum mengubah parser atau perilaku.
4. Format yang dipelajari dari data atau observasi dicatat di `docs/format-notes/` dengan
   bukti observasi dan status kepercayaan.
