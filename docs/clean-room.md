# Proses clean-room sarust

Dokumen ini **wajib dibaca setiap kontributor**. Aturannya keras dan tidak
dinegosiasikan — tujuannya melindungi proyek dan semua kontributor dari klaim
hak cipta.

## Aturan

1. **Dilarang** men-decompile, membongkar, atau menerjemahkan binary pihak
   ketiga (binary game asli, library native-nya, mod `.so` native) untuk
   dijadikan dasar kode sarust.
2. **Dilarang** menyalin atau mengadaptasi kode dari proyek reverse
   engineering mana pun. Kode sarust hanya boleh lahir dari:
   - dokumentasi format publik (mis. wiki komunitas modding), dan
   - observasi perilaku game sebagai **kotak hitam**.
3. Hasil observasi perilaku ditulis sebagai **angka dan spesifikasi**
   (kecepatan karakter, durasi transisi layar, tinggi lompat, dst.) di
   [`behavior-notes.md`](behavior-notes.md), lalu diimplementasikan sendiri
   dari angka-angka itu. Catatan ini adalah bukti proses clean-room.
4. **Tidak ada aset pihak ketiga** di repo, rilis, atau artifact CI.
   `.gitignore` sengaja memblokir ekstensi aset (`*.dff`, `*.txd`, `*.img`,
   `*.ifp`, `*.col`, `*.obb`, dst.) sebagai pagar tambahan.
5. Mod `.so` yang meng-hook offset binary game asli tidak kompatibel dan
   tidak boleh di-decompile untuk ditulis ulang. Fungsinya
   diimplementasikan ulang dari nol sebagai plugin sarust, berdasarkan
   kebutuhan yang terlihat saat bermain.
6. Materi publik (README, poster, rilis) memakai nama **sarust** dan wajib
   memuat disclaimer: proyek penggemar tidak resmi, tidak berafiliasi dengan
   pemilik game, membutuhkan salinan game yang sah.

## Alur kerja menambah perilaku game

1. Amati perilaku di game acuan sebagai kotak hitam (rekam layar, stopwatch).
2. Catat hasilnya di `docs/behavior-notes.md`: perilaku, angka, tanggal,
   metode pengukuran.
3. Implementasikan di engine berdasarkan catatan itu saja.
4. Saat review, tunjukkan catatan tersebut — itu bukti kode bersih.

## Pelanggaran

Kontribusi yang terindikasi melanggar aturan di atas akan **ditolak** (dan
dihapus dari riwayat bila perlu) tanpa negosiasi. Jika ragu apakah sebuah
sumber boleh dipakai, tanyakan lebih dulu — jangan menebak.
