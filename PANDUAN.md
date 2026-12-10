# Lentera 0.11 — presentasi ibadah ringan

Aplikasi presentasi ibadah berbasis Rust dan Slint untuk lirik, ayat, dan proyektor, untuk Windows dan macOS. Sasaran pengembangannya komputer dengan RAM 2–4 GB; ini sasaran, bukan hasil uji pada semua komputer lama.

## Memasang dan memperbarui

1. Unduh **LenteraApp-win-Setup.exe** dari halaman rilis GitHub, lalu jalankan. Tidak perlu hak admin. Karena aplikasi belum bertanda tangan digital, Windows mungkin menampilkan "Windows protected your PC": pilih **More info → Run anyway**.
2. Buka Lentera dari shortcut **Lentera** di Desktop atau Start Menu.
3. Saat dibuka dan tersambung ke internet, Lentera memeriksa versi baru dan mengunduhnya di latar belakang. Bila sudah siap, muncul tombol **Perbarui ke …** di kanan bawah.
   - Biarkan saja: pembaruan dipasang otomatis saat Lentera ditutup.
   - Atau klik tombolnya, lalu pilih **Yes**: Lentera ditutup, diperbarui, dan dibuka kembali. Proyektor ikut tertutup sebentar, jadi lakukan di luar ibadah.
4. Untuk menghapus: Settings → Apps → **Lentera** → Uninstall. Data di `%LOCALAPPDATA%\Lentera` tidak ikut terhapus.

Pengguna 0.1.1 sampai 0.11.0 menerima 0.11.1 lewat pembaruan otomatis di atas. Pengguna 0.1.0 (ZIP lama) cukup memasang installer sekali. Bila memperbarui dari 0.6.0 atau sebelumnya, Lentera meminta masuk dengan email saat pertama kali dibuka (lihat **Akun dan sinkron**), jadi perbarui di luar ibadah. Setelah 0.5.0 atau yang lebih baru membuka sebuah profil, profil itu tidak bisa dibuka lagi oleh 0.4.0 atau sebelumnya. Pengguna 0.2.1 atau sebelumnya: saat versi baru pertama kali dibuka, pustaka lama dipindahkan otomatis ke **Profil utama** (lihat **Data dan cadangan**).

Versi macOS belum punya installer; bangun dari kode sumber (lihat **Untuk pengembang**).

## Mengenal layar

- **Bilah atas:**
  - Tombol profil (lingkaran berhuruf awal dan nama profil yang sedang dibuka), kotak cari (Ctrl+K), tombol proyektor, menu **Impor**, dan tombol **ⓘ** (Tentang Lentera).
  - Tombol proyektor bertuliskan **Buka proyektor** saat proyektor tertutup, dan berwarna hijau dengan tulisan **Proyektor menyala** dan nama monitornya saat terbuka.
  - Panahnya membuka menu proyektor: monitor proyektor, latar umum, dan **Buka / Tutup proyektor**.
- **Kiri:**
  - **Susunan ibadah** di atas, dengan nama susunan yang sedang dipakai (lihat **Susunan tersimpan**), lalu tab **Pustaka** dan **Alkitab**. Di Pustaka, filter **Semua / Lagu / Ayat** menyaring materi. Tab Alkitab dijelaskan di bagian **Alkitab**.
  - Di susunan, materi yang sedang tayang bertanda **Tayang** dengan nomor slidenya, dan materi sebelumnya bertanda centang.
  - Di pustaka, materi yang sudah ada di susunan bertanda **Di susunan**.
- **Tengah:** semua slide materi terpilih. Slide berbingkai kuning sedang dipratinjau, slide berbingkai merah sedang tayang. Di atas judul ada label **Lirik** atau **Ayat**, jumlah slide, dan tombol latar materi itu (lihat **Latar**). Saat tab **Alkitab** dibuka, kolom tengah menampilkan Alkitab (lihat **Alkitab**).
- **Kanan:**
  - **Layar jemaat** (yang sedang dilihat jemaat) dengan judul, jenis, dan latar materi yang tayang.
  - Lalu **Sebelumnya / Berikutnya**, pratinjau kecil, dan **Tayangkan**. Di bawahnya ada **Gelapkan**, **Layar penuh**, dan **Latar umum**.
- **Bilah bawah:** pesan status, tombol cepat, dan tombol pembaruan bila ada.

Di jendela yang lebih sempit dari 1200 px, misalnya laptop 1024×640, susunan ibadah pindah ke tab **Susunan** di samping Pustaka dan Alkitab, dan latar umum hanya ada di menu proyektor.

## Mulai memakai

1. Tekan **Baru** di Pustaka (atau Ctrl+N). Bila filter **Ayat** aktif, materi baru berjenis ayat; selain itu lirik lagu. Editor langsung terbuka.
2. Tulis judul / referensi dan isi teks. **Satu baris kosong memisahkan slide**; hasilnya langsung terlihat di kolom **Hasil slide**. Perubahan tersimpan otomatis sekitar 1,5 detik setelah berhenti mengetik (Ctrl+S untuk menyimpan segera). Tekan **Kembali ke slide** setelah selesai. Untuk mengubah materi yang ada, pilih materinya lalu **Edit lirik** atau **Edit ayat**.
3. Tekan **+ Susunan** di samping materi di Pustaka (muncul saat baris disorot atau dipilih), atau **Tambah ke susunan** di editor. Materi yang sama dapat ditambahkan beberapa kali. Sorot atau pilih baris di susunan untuk memunculkan tombol naik, turun, dan lepas.
4. Klik slide di tengah untuk pratinjau, lalu tekan **Tayangkan** atau **F5**. Klik dua kali slide, materi pustaka, atau baris susunan untuk langsung menayangkan. Tombol **1–9** langsung menayangkan slide bernomor itu. Pratinjau dan layar tayang terpisah, jadi persiapan tidak langsung mengubah layar jemaat.
5. Gunakan **Berikutnya / Sebelumnya** atau PageDown / PageUp. Setelah slide terakhir, Lentera berpindah ke materi berikutnya dalam susunan, melewati materi kosong.

Editor terbuka di kolom tengah. Kolom kanan tetap menampilkan layar jemaat dan tombol tayang, jadi lirik bisa dibetulkan saat ibadah berjalan, dan **Berikutnya** / PageDown tetap bisa dipakai. Teks yang diubah baru terlihat di layar jemaat setelah slide itu ditayangkan lagi atau tayangan pindah slide. Di atas editor ada tanda **Tersimpan**, atau **Menyimpan…** selama perubahan belum tersimpan, dan tombol **Hapus**.

Dengan satu monitor, jendela proyektor terbuka sebagai jendela biasa. Dengan dua monitor, sambungkan proyektor **sebelum membuka aplikasi**, aktifkan mode **Extend / Perluas** di Windows, lalu pilih monitor proyektor di menu proyektor (panah di tombol proyektor); jendela proyektor terbuka layar penuh di monitor itu. Konfigurasi dua monitor perlu diuji pada perangkat ibadah yang sebenarnya sebelum digunakan.

## Susunan tersimpan

Selain **Susunan utama**, setiap profil bisa menyimpan susunan ibadah lain, misalnya satu untuk ibadah Minggu dan satu untuk Natal, lalu berganti di antaranya tanpa menyusun ulang.

- Nama susunan yang sedang dipakai tampil di atas daftar susunan dengan tanda ▾. Klik untuk membuka menu susunan. Di jendela sempit, nama ini ada di tab **Susunan**.
- Menu berisi Susunan utama, lalu susunan tersimpan mulai dari yang terakhir dipakai, masing-masing dengan jumlah materinya. Klik salah satu untuk memakainya.
- **Susunan baru** membuat susunan kosong. **Duplikat susunan ini** menyalin isi susunan yang sedang dipakai. Keduanya meminta nama, lalu langsung memakai susunan baru itu.
- **Ganti nama** dan **Hapus susunan ini** hanya ada untuk susunan tersimpan; Susunan utama tidak bisa diganti nama atau dihapus. Menghapus susunan tidak menghapus materinya dari pustaka, dan Lentera kembali memakai Susunan utama.
- Nama paling banyak 40 karakter dan tidak boleh sama dengan susunan lain, termasuk "Susunan utama"; huruf besar dan kecil dianggap sama. Satu profil bisa menyimpan sampai 100 susunan, masing-masing sampai 1.000 materi.
- **+ Susunan**, **Tambah ke susunan**, **Ke susunan**, tanda **Di susunan**, dan perpindahan ke materi berikutnya setelah slide terakhir memakai susunan yang sedang dipakai. Berganti susunan tidak mengubah layar jemaat.
- Menghapus materi dari pustaka melepasnya dari semua susunan.
- Susunan yang sedang dipakai dipilih di masing-masing komputer. Dengan akun, susunan tersimpan ikut disinkron (lihat **Akun dan sinkron**).
- Bila profil yang sama dibuka lagi oleh Lentera 0.8 atau sebelumnya, versi itu hanya melihat Susunan utama. Susunan tersimpan tetap ada untuk versi baru.

## Tombol cepat

| Tombol | Fungsi |
|---|---|
| F5 / Ctrl+Enter | Tayangkan slide yang dipratinjau |
| F6 | Gelapkan / pulihkan layar tanpa menghilangkan posisi |
| F11 / klik ganda jendela proyektor | Beralih layar penuh |
| PageDown / PageUp | Slide berikutnya / sebelumnya |
| Panah kanan / kiri, Spasi | Navigasi saat tidak mengetik |
| Esc | Keluar layar penuh; tekan lagi untuk menyembunyikan proyektor. Di kotak teks, Esc hanya keluar dari kotak itu |
| Ctrl+K | Pindah ke kotak cari |
| 1–9 | Tayangkan slide bernomor itu dari materi terpilih, saat tidak mengetik |
| Ctrl+S | Simpan sekarang |
| Ctrl+N | Materi baru sesuai filter |
| Enter di kotak referensi Alkitab | Tayangkan ayat yang diketik |
| Enter di kotak cari berisi referensi | Buka referensi itu di Alkitab |

## Latar

Slide, pratinjau, layar tayang, dan proyektor memakai **latar umum**, kecuali materi yang diberi gambar atau video latar sendiri.

**Latar umum** ada di bawah kolom kanan dan di menu proyektor: tiga warna, satu gambar, atau satu video. Di jendela sempit, latar umum hanya ada di menu proyektor.

- Klik kotak **Gambar** untuk membuka galeri latar, lalu tekan **Tambah gambar atau video** (di macOS: **Tambah gambar**). Pilih satu atau beberapa gambar JPG, JPEG, JFIF, atau PNG, atau video MP4, M4V, MOV, WMV, MPG, atau AVI (Ctrl+klik atau Shift+klik di pemilih berkas). Bila EasyWorship terpasang, pemilih berkas terbuka di folder gambar EasyWorship, atau di folder videonya bila tidak ada folder gambar.
- Klik gambar di galeri untuk memakainya sebagai latar umum. Bila hanya satu gambar ditambahkan, gambar itu langsung dipakai. Klik salah satu warna untuk kembali ke latar warna; gambarnya tetap ada di galeri.
- Galeri dengan 8 latar atau lebih punya kotak cari di atasnya: ketik sebagian nama latar untuk mempersempit daftar.
- Semua latar EasyWorship bisa dipindahkan sekaligus lewat **Impor → Latar dari EasyWorship** (lihat **Impor lirik dan ayat**).

**Latar per materi:** sebuah lagu atau ayat bisa memakai gambar atau videonya sendiri.

- Pilih materinya, lalu klik tombol latar di samping keterangan di atas judul. Tombol itu bertuliskan **Latar umum**, atau **Latar: nama gambar** bila materi sudah punya latar sendiri. Galeri **Latar materi** terbuka untuk materi itu saja.
- Klik gambar atau video untuk memakainya di materi itu. **Pakai latar umum** mengembalikan materi ke latar umum. Latar yang ditambahkan dari galeri ini masuk ke galeri yang sama dengan latar umum.
- Ayat dari tab Alkitab yang belum ada di pustaka disimpan dulu ke pustaka, seperti saat diedit.
- Slide di tengah, pratinjau, dan hasil editor memakai latar materi yang dipilih. **Layar jemaat** di kolom kanan dan proyektor memakai latar materi yang sedang tayang, jadi latarnya ikut berganti saat tayangan pindah ke materi berikutnya dalam susunan.
- Mengganti latar umum tidak mengubah materi yang punya gambar sendiri.

Untuk semua gambar latar:

- Di atas gambar, teks selalu putih dengan garis tepi gelap, dan gambarnya sedikit digelapkan supaya teks tetap terbaca. Pilih gambar yang tidak terlalu ramai di bagian tengah.
- Gambar mengisi seluruh layar. Bila bentuknya tidak sama dengan layar, bagian yang tidak muat dipotong rata tengah; untuk proyektor biasa, gambar 16:9 (misalnya 1920×1080) paling pas.
- Lentera menyimpan salinan gambar di folder profil (`backgrounds`), diperkecil seperlunya untuk layar 1920×1080. Gambar yang lebih kecil tidak diperbesar dan bisa terlihat kurang tajam di proyektor. Berkas asli tidak diubah.
- Tombol tempat sampah di gambar menghapusnya dari profil setelah konfirmasi. Berkas aslinya di komputer tidak ikut terhapus. Materi yang memakai gambar itu kembali ke latar umum, dan bila gambar itu latar umum, latar umum kembali ke warna. Dengan akun, gambar itu juga terhapus dari profil di komputer lain.

**Video latar** (Windows):

- Video diputar berulang tanpa suara, hanya di proyektor. Teks tampil di atasnya seperti di atas gambar.
- Saat slide berganti, video terus berjalan selama latarnya sama. Video berhenti saat proyektor ditutup atau digelapkan, lalu mulai lagi dari awal.
- **Layar jemaat** di kolom kanan ikut bergerak, tetapi dengan lebih sedikit frame supaya ringan. Slide, pratinjau, dan galeri memakai gambar diam dari detik pertama video; galeri memberi tanda **Video**.
- Pakai video 1080p (1920×1080). Video yang lebih besar, misalnya 4K, tetap diperkecil ke 1920×1080 saat diputar, tetapi butuh jauh lebih banyak memori dan CPU. Video MP4 dengan codec H.264 paling aman; codec lain harus didukung Windows di komputer itu.
- Video MPG dan AVI dari EasyWorship lama bisa dipakai bila Windows bisa membukanya. Windows menolak MPG tanpa suara yang lebih kecil dari 3 MB; Lentera menyimpan video seperti itu dengan tambahan *padding* MPEG sampai 3 MB supaya bisa diputar, tanpa mengubah gambarnya atau berkas aslinya. Video yang tetap tidak bisa dibuka, misalnya AVI berkodek Indeo lama, ditolak dengan pesan saat ditambahkan; ubah ke MP4 dulu. Video lama ini biasanya kecil (misalnya 320×240), jadi terlihat buram di proyektor.
- Paling besar 500 MB per video. Video disalin apa adanya ke folder profil, tanpa diperkecil, jadi galeri dengan banyak video memakan ruang disk.
- Bila video tidak bisa diputar, misalnya rusak atau codecnya tidak dikenal, Lentera memberi pesan dan proyektor memakai gambar diamnya.
- Uji video di komputer dan proyektor gereja sebelum ibadah. Dengan video, Lentera memakai sekitar 200 MiB RAM.
- macOS belum bisa memutar video. Video yang sudah ada di profil tampil sebagai gambar diamnya. Video dari akun tidak punya gambar diam di macOS: ubinnya bertanda **Tidak bisa dibuka**, layar memakai latar umum atau warna, dan pilihan latarnya tidak diubah.

Setiap profil punya galeri sendiri. Dengan akun, galeri ikut disinkron ke komputer lain (lihat **Latar di akun**).

## Alkitab

Lentera tidak membawa teks Alkitab. Impor sekali terjemahan yang Anda berhak pakai; setelah itu ayat cukup ditayangkan dengan mengetik referensinya.

**Mengimpor terjemahan.** Buka tab **Alkitab** di kolom kiri lalu tekan **Impor Alkitab** di tengah atau **Impor terjemahan** di kiri, atau pilih menu **Impor → Alkitab lengkap**. Pilih berkas OpenSong XML, Zefania XML, TSV UTF-8, atau Alkitab EasyWorship `.ewb` (formatnya di bawah). Lentera menyebut jumlah kitab dan ayat yang terbaca. Periksa **Singkatan** (ditulis di judul ayat, misalnya TB; paling panjang 12 karakter dan belum dipakai terjemahan lain) dan **Nama terjemahan**, lalu tekan **Simpan**. Terjemahan berikutnya diimpor lewat **Impor terjemahan** di bawah tab Alkitab, yang juga menyebut berapa terjemahan terpasang.

**Menayangkan ayat.**

1. Klik tab **Alkitab**. Kolom tengah menampilkan Alkitab, dan kotak referensi di atasnya langsung siap diketik. Pilih terjemahan di kolom kiri bila ada lebih dari satu. Selama kotak referensi kosong, di bawahnya tampil daftar kitab terjemahan itu.
2. Ketik referensi, misalnya `Yoh 3:16-18`, atau klik kitabnya di daftar kitab lalu lanjutkan dengan pasal dan ayatnya (lihat **Daftar kitab** di bawah). Di bawah kotak tampil judul referensi, terjemahan, jumlah ayat dan slide, dan apakah ayat itu belum ada di pustaka, sudah ada di pustaka, atau sudah ada di susunan. Slide-nya tampil di **Hasil slide** untuk dipratinjau.
3. Tekan **Enter** untuk menayangkan slide pertama, lalu lanjutkan dengan **Berikutnya** seperti materi lain. Di **Hasil slide**, klik slide untuk pratinjau atau klik dua kali untuk langsung tayang.
4. Di kiri **Hasil slide** tampil seluruh ayat dalam pasal itu. Klik ayat untuk memilihnya, **Shift+klik** ayat lain untuk memilih rentang, atau klik dua kali untuk langsung menayangkan. Ayat yang dipilih tersorot dan referensinya ditulis di kotak. Tombol **Pasal** di atas daftar membuka ayat 1 pasal sebelumnya atau berikutnya.

Referensi juga bisa diketik di kotak cari bilah atas (**Ctrl+K**). Tekan **Enter**, atau klik **Buka …** di atas daftar pustaka, untuk membukanya di Alkitab.

**Daftar kitab.** Selama kotak referensi kosong, kolom tengah menampilkan kitab yang ada di terjemahan terpilih, dipisah **Perjanjian Lama** dan **Perjanjian Baru**. Klik kitab untuk membuka pasal 1-nya. Kotak referensi terisi singkatan kitab itu, misalnya `Yoh`, dengan kursor di ujungnya, jadi pasal dan ayat tinggal diketik (misalnya `3:16`), atau ayatnya diklik di daftar. Tombol **×** di kotak referensi mengosongkan kotak, dan daftar kitab tampil lagi.

**Terakhir dibuka** di kolom kiri berisi sampai 8 referensi yang terakhir ditayangkan atau ditambahkan ke susunan. Klik untuk membukanya lagi. Daftar ini sama untuk semua profil di komputer ini.

Memilih materi dari susunan atau pustaka mengembalikan kolom tengah ke slide materi itu. Klik tab **Alkitab** lagi untuk kembali ke ayat terakhir.

| Ketik | Hasil |
|---|---|
| `Yoh 3:16` atau `Yoh 3.16` | Satu ayat |
| `Yoh 3:16-18` | Rentang ayat |
| `Yoh 3:16-4:2` | Rentang yang melewati pasal |
| `Rm 8:28, 31-39` | Beberapa bagian dalam satu pasal |
| `Yoh 3:16; 4:1` | Bagian dari beberapa pasal |
| `Mzm 23` / `Mzm 1-2` | Satu pasal / beberapa pasal penuh |
| `Yud 3` | Ayat 3, untuk kitab yang hanya satu pasal |
| `Yoh` | Pasal 1 tampil di daftar; ketik atau klik ayatnya |

Nama kitab boleh ditulis lengkap (`Yohanes`), dengan singkatan TB (`Kej`, `Mzm`, `1Kor`, `Why`), dengan angka Romawi (`II Kor`), dalam bahasa Inggris (`John`, `Ps`), atau dengan awal nama yang jelas (`Fil`). Huruf besar/kecil tidak berpengaruh. Bila awal nama bisa berarti beberapa kitab (misalnya `Ye`), Lentera menyebut pilihannya. Rentang yang melewati ayat terakhir dipendekkan (`Yoh 3:16-99` menjadi `Yoh 3:16-36`). Sekali tampil paling banyak 300 ayat.

**Slide ayat.** **Otomatis** membagi 1–3 ayat per slide menurut panjangnya, dengan nomor ayat kecil di depan setiap ayat. **1 ayat/slide** memberi tepat satu ayat per slide. Pasal baru selalu dimulai di slide baru. Baris dipotong supaya teks sebesar mungkin di layar 16:9.

**Referensi di proyektor.** Di bawah ayat yang tayang, proyektor dan **Layar jemaat** menulis referensi ayat di slide itu, misalnya "Yohanes 3:16 (TB)". Referensi diambil dari judul materi Ayat, jadi hanya muncul bila judulnya berupa referensi seperti "Yohanes 3:16-18 (TB)" atau "Yoh 3:16". Ganti judul materi bila referensi tidak perlu tampil.

**Menyimpan ke susunan.** Ayat yang dilihat atau ditayangkan dari tab Alkitab tidak masuk pustaka. Tekan **Ke susunan** untuk menyimpannya ke pustaka profil sebagai materi Ayat, misalnya "Yohanes 3:16-18 (TB)", sekaligus menambahkannya ke susunan ibadah. **Edit ayat** juga menyimpannya ke pustaka dulu; setelah itu teksnya bisa diubah seperti materi lain. Ayat yang sama tidak disimpan dua kali.

**Menghapus terjemahan.** Ikon tempat sampah di samping pilihan terjemahan menghapus terjemahan itu dari komputer setelah konfirmasi. Materi ayat yang sudah disimpan di pustaka tidak ikut terhapus.

**Format berkas Alkitab:**

- **OpenSong XML** (`<bible>` / `<b n="…">` / `<c n="…">` / `<v n="…">`): kitab dikenali dari namanya, dalam bahasa Indonesia atau Inggris. Bila namanya tidak dikenal tetapi berkas berisi tepat 66 kitab, urutannya yang dipakai.
- **Zefania XML** (`XMLBIBLE` / `BIBLEBOOK bnumber` / `CHAPTER` / `VERS`): kitab dikenali dari nomornya. Nama dan singkatan diambil dari bagian `INFORMATION` bila ada. Catatan kaki dan rujukan silang dibuang.
- **TSV UTF-8**, satu ayat per baris: `kitab[TAB]pasal[TAB]ayat[TAB]teks`, dengan kitab berupa nomor 1–66 atau nama / singkatan; atau `referensi[TAB]teks`, dengan referensi satu ayat seperti `Yoh 3:16`. Baris judul kolom di awal, baris kosong, dan baris yang diawali `#` dilewati.
- **EasyWorship `.ewb`**, dari EasyWorship 2009 sampai 8. Berkasnya ada di `C:\ProgramData\Softouch\EasyWorship.v8\Plugins\Bibles` (EasyWorship 8; `EasyWorship.v7` untuk versi 7, `EasyWorship` untuk 2009). Folder `ProgramData` tersembunyi, jadi Lentera membuka pemilih berkas langsung di sana bila ada. Nama dan singkatan terjemahan diambil dari berkas EasyWorship 6–8; untuk 2009 isi sendiri. Berkas hanya dibaca, tidak diubah.

Ayat gabungan seperti `5-6` didukung. Kitab di luar 66 kitab (misalnya Deuterokanonika), nomor ayat ganda, dan ayat kosong dilewati, dan jumlahnya disebutkan sebelum menyimpan. Bila ada baris TSV yang salah, Lentera menyebut nomor barisnya dan tidak menyimpan apa pun. Batas ukuran berkas 32 MB.

## Impor lirik dan ayat

Gunakan menu **Impor** di bilah atas. Untuk satu terjemahan Alkitab lengkap, pakai **Impor → Alkitab lengkap** (lihat **Alkitab**); impor di bawah ini menambahkan materi ke pustaka profil.

**Lirik lagu (.txt):** berkas UTF-8; nama berkas menjadi judul. Pisahkan bagian lirik dengan baris kosong. Tersedia `contoh-lirik.txt`.

**Lagu dari EasyWorship:** mengimpor semua lagu EasyWorship 2009, 6, 7, atau 8 sekaligus, langsung dari databasenya.

1. Pilih **Impor → Lagu dari EasyWorship**. Pemilih berkas terbuka di folder database EasyWorship di komputer ini bila ada:
   - EasyWorship 6–8: `C:\Users\Public\Documents\Softouch\EasyWorship\Default\v6.1\Databases\Data\Songs.db` (`SongWords.db` harus ada di folder yang sama).
   - EasyWorship 2009: `C:\Users\Public\Documents\Softouch\EasyWorship\Default\Databases\Data\Songs.DB` (bersama `Songs.MB`).

   Untuk mengimpor dari komputer lain, salin seluruh folder `Data` itu (misalnya ke flashdisk), lalu pilih `Songs.db` di salinannya.
2. Lentera menyebut berapa lagu yang ditemukan, berapa yang baru, berapa yang sudah ada, dan berapa yang judulnya diberi nomor. Tekan **Yes** untuk mengimpor.

Lagu yang judul dan liriknya sudah ada di pustaka profil dilewati; tanda baca, spasi, huruf besar/kecil, dan nomor seperti "(2)" di belakang judul tidak dihitung. Impor yang sama boleh diulang tanpa membuat lagu ganda. Lagu dengan judul yang sudah dipakai tetapi liriknya berbeda diberi nomor: "Kasih (2)", "Kasih (3)". Bila punya beberapa versi EasyWorship, impor dari versi terbaru dulu supaya versi lirik lama yang mendapat nomor.

Pembagian slide dari EasyWorship dipertahankan. Label bagian seperti "Verse 1", "Chorus", "Reff", dan "End" dibuang; baris lirik lain tetap ikut. Lagu tanpa lirik dilewati. Huruf tebal, warna, dan pengaturan tampilan EasyWorship tidak ikut. Berkas EasyWorship hanya dibaca dan tidak pernah diubah; EasyWorship boleh tetap terbuka.

**Latar dari EasyWorship:** memindahkan gambar dan video latar EasyWorship ke galeri latar profil sekaligus, dan memberi lagu latarnya sendiri seperti di EasyWorship. Impor lagunya dulu (**Lagu dari EasyWorship**), supaya latar per lagu bisa dipasang.

1. Pilih **Impor → Latar dari EasyWorship**, lalu pilih folder EasyWorship, misalnya `C:\Users\Public\Documents\Softouch\EasyWorship`, atau salinan folder `Data`-nya di flashdisk atau SSD. Database di folder itu dan subfoldernya dibaca semua:
   - EasyWorship 2009: galeri latar (`BackGrounds.DB`) dan latar sendiri lagu (`Songs.DB`).
   - EasyWorship 6–8: pustaka gambar dan video (`Media.db`), gambar dan video tema lagu dan ayat, serta latar sendiri lagu (`PresentationLayouts.db` bersama `Songs.db` dan `SongWords.db`).
2. Lentera menyebut berapa gambar dan video yang akan ditambahkan dan ukurannya, berapa lagu yang diberi latar, dan berkas mana yang tidak ketemu, dengan folder asalnya.
3. Tekan **Ya** (**Yes**) untuk mengimpor. Bila ada berkas yang tidak ketemu, **Tidak** (**No**) membuka pemilih folder untuk mencarinya di folder lain, misalnya salinan folder latar di flashdisk; ringkasannya lalu dihitung ulang. Folder pencarian boleh ditambah beberapa kali. **Batal** (**Cancel**) tidak mengubah apa pun.
4. Kemajuan tampil di bilah status. Menyalin banyak video bisa butuh beberapa menit. Setelah selesai, Lentera menunjukkan hasilnya dan menawarkan menyimpan laporan lengkap sebagai berkas teks: lagu yang diberi latar, berkas yang tidak ketemu, dan berkas yang tidak bisa dipakai.

Yang perlu diketahui:

- EasyWorship mencatat letak lengkap setiap berkas, misalnya `D:\Background EW\Salib.wmv`. Bila berkas sudah tidak ada di sana, misalnya karena dulu di flashdisk atau databasenya disalin dari komputer lain, berkas dicari menurut namanya di folder yang dipilih dan folder pencarian. Huruf besar/kecil dan spasi ganda tidak dibedakan, dan nama panjang yang terpotong saat disalin tetap dikenali.
- Gambar EasyWorship 2009 yang aslinya tidak ketemu diambil dari salinannya di database. Untuk video, database hanya menyimpan gambar diam, jadi video yang tidak ketemu dilewati dan disebut di laporan.
- Lagu dicocokkan dengan pustaka menurut judul dan lirik, seperti impor lagu. Bila liriknya berbeda tetapi judulnya hanya dipakai satu lagu di pustaka, lagu itu tetap diberi latar. Lagu yang sudah punya latar sendiri di Lentera tidak diubah.
- Gambar slide presentasi (PowerPoint yang diimpor ke EasyWorship), audio, serta latar warna dan gradien tidak ikut. Video yang lebih besar dari 500 MB, gambar yang lebih besar dari 40 MB, dan format yang belum didukung (misalnya MKV) dilewati dengan alasannya. Di macOS video dilewati.
- Impor boleh diulang, misalnya setelah folder latar yang hilang ditemukan. Gambar dan video yang sudah ada di galeri tidak disalin dua kali.
- Semua latar masuk galeri profil yang sedang dibuka dan memakan ruang disk seukuran videonya. Dengan akun, latar baru ikut diunggah sedikit demi sedikit (ruang akun 10 GB).
- Berkas dan database EasyWorship hanya dibaca dan tidak pernah diubah.

**Ayat Alkitab (.tsv):** satu ayat per baris, dengan format `referensi[TAB]teks`. `[TAB]` berarti karakter tab, bukan tulisan literal. Tersedia `contoh-ayat.tsv`. Jika perlu baris baru di dalam satu ayat, tulis `\n` pada kolom teks. Baris yang diawali `#` diabaikan. Duplikat referensi + isi dilewati. Seluruh berkas diperiksa sebelum data ditambahkan. Batas ukuran impor adalah 32 MB.

Pustaka menampilkan semua materi, urut menurut waktu ditambahkan. Ketik judul, referensi, atau kata di kolom pencarian untuk mempersempit hasil. Aplikasi ini tidak menyertakan teks Alkitab atau database lagu berlisensi. Gunakan materi yang Anda berhak gunakan.

## Profil

Setiap profil punya pustaka lirik, ayat, dan susunan ibadahnya sendiri, misalnya satu profil untuk ibadah umum dan satu untuk komisi pemuda. Tekan tombol profil di kiri atas untuk membuka layar **Pilih profil**:

- Klik kartu profil untuk membukanya. Kartu berbingkai kuning adalah profil yang sedang dibuka. Tekan **Esc** atau **×** untuk kembali tanpa berganti.
- **Profil baru** membuat profil dengan pustaka kosong lalu langsung membukanya. Latar umum disalin dari profil yang sedang dibuka.
- Ikon pensil mengganti nama profil. Nama wajib diisi, paling panjang 40 karakter, dan tidak boleh sama dengan profil lain.
- Ikon tempat sampah menghapus profil lain (bukan yang sedang dibuka). Folder profil dipindahkan ke `profiles-deleted` di folder data, jadi masih bisa dipulihkan: tutup Lentera lalu pindahkan foldernya kembali ke `profiles`.

Lentera membuka profil yang terakhir dipakai. Bila ada lebih dari satu profil, layar **Pilih profil** muncul saat aplikasi dibuka. Pilihan monitor proyektor mengikuti komputer, jadi tidak berubah saat berganti profil. Bila ada slide yang sedang tayang, Lentera meminta konfirmasi dulu karena berganti profil menghentikan tayangan.

Nama profil yang sedang dibuka juga tampil di judul jendela. Pada jendela yang lebih sempit dari 1200 px, tombol profil hanya menampilkan lingkarannya.

## Akun dan sinkron

Dengan akun Lentera, profil yang sama bisa dipakai di beberapa komputer, misalnya laptop di rumah dan komputer gereja. Yang disinkron: lirik, ayat, susunan ibadah (Susunan utama dan susunan tersimpan), nama profil, latar umum, latar per materi, serta gambar dan video di galeri latar. Pilihan monitor, susunan yang sedang dipakai, dan Alkitab yang diimpor tetap milik masing-masing komputer. Bila dua komputer mengubah susunan tersimpan yang sama sebelum sinkron, yang terakhir diubah yang dipakai. Bila server Lentera belum diperbarui untuk susunan tersimpan, Lentera memberi tahu dan mengirim susunan tersimpan setelah server siap; materi dan Susunan utama tetap tersinkron.

Masuk pertama kali di setiap komputer butuh internet dan akses ke email. Salinan materi, susunan ibadah, dan nama profil disimpan di server Lentera.

### Masuk

Saat Lentera pertama kali dibuka di sebuah komputer, termasuk setelah pembaruan, jendela **Masuk ke Lentera** muncul sebelum layar operator:

1. Ketik email, lalu tekan **Kirim kode masuk**. Tidak ada kata sandi. Email yang belum terdaftar langsung mendapat akun baru.
2. Ketik kode 6 digit dari email, lalu tekan **Masuk**.
   - Kode berlaku 10 menit.
   - **Kirim ulang** bisa ditekan setelah hitungan mundurnya habis.
   - **Ganti email** kembali ke langkah pertama.

Setelah masuk sekali, Lentera tidak meminta masuk lagi di komputer itu dan tetap bisa dipakai tanpa internet. Perubahan disimpan di komputer dan dikirim saat online lagi.

Profil yang sudah ada di komputer ditambahkan ke akun. Di komputer yang belum punya data, Lentera mengunduh profil akun dulu. Bila dua komputer punya profil dengan nama sama, profil kedua diberi akhiran " (2)".

Bila server tidak terjangkau saat harus masuk dan komputer ini sudah berisi profil, tombol **Buka tanpa masuk untuk sementara** membuka data di komputer ini. Masuk nanti lewat tombol akun.

### Tombol akun

Tombol akun ada di bilah atas, di kiri tombol proyektor. Tombol ini menunjukkan keadaan sinkron:

- **Tersinkron:** profil di komputer ini sama dengan di akun. Sinkron berjalan otomatis setiap 30 detik saat online, setelah berganti profil, dan setelah mengganti nama atau menghapus profil.
- **Offline:** server tidak terjangkau. Lentera tetap bisa dipakai seperti biasa.
- **Menunggu:** server sedang sibuk, dan sinkron dicoba lagi sebentar lagi.
- **Masuk lagi:** sesi akun berakhir, misalnya karena keluar dari komputer lain. Data di komputer ini tetap bisa dipakai. Masuk lagi harus dengan email yang sama.
- **Belum masuk:** Lentera dibuka tanpa masuk.
- **Perlu perhatian** atau **Sinkron gagal:** klik tombolnya untuk membaca keterangannya.

Klik tombol akun untuk melihat email yang masuk, keterangan sinkron, dan **Sinkron sekarang**. Tombol yang sama juga berisi **Masuk** atau **Masuk lagi** bila perlu, dan **Keluar dari akun**.

**Keluar dari akun** menutup Lentera. Data profil tetap di komputer ini, dan Lentera meminta masuk saat dibuka lagi.

### Latar di akun

Gambar dan video yang ditambahkan ke galeri latar ikut tersimpan di akun, lalu diunduh otomatis ke komputer lain yang memakai profil yang sama.

- **Mengunggah dan mengunduh** berjalan sedikit demi sedikit di belakang layar, setelah sinkron dan setelah latar ditambahkan. Kemajuannya tampil di menu akun, misalnya "Mengunduh latar Natal: 12 MB dari 48 MB".
- **Selama video diputar di proyektor**, pemindahan berhenti sementara supaya video tidak tersendat, lalu lanjut setelah video selesai.
- **Latar yang belum selesai diunduh** tampil di galeri sebagai ubin **Mengunduh…**. Materi dan latar umum yang memakainya tetap memilih latar itu; sementara itu, layar memakai latar umum atau warna. Selama latar materi yang sedang tayang belum selesai diunduh, video latar umum tampil sebagai gambar diamnya supaya unduhan itu tidak menunggu. Ini juga berlaku saat offline, dan selama komputer lain belum selesai mengunggah latar itu. Unduhan yang terputus dilanjutkan, tidak diulang dari awal.
- **Video dari akun** datang tanpa gambar diamnya, karena setiap komputer membuatnya sendiri dari videonya. Lentera membuatnya di belakang layar setelah video selesai diunduh; sampai selesai, ubinnya bertanda **Menyiapkan…**. Latar yang memakai video itu tetap terpilih, dan videonya sudah bisa diputar di proyektor. Selama video diputar di proyektor, gambar diam video lain menunggu.
- **Video yang tidak bisa dibuka di komputer ini**, misalnya karena codecnya tidak ada, tetap terpilih di profil supaya komputer lain tetap memakainya. Ubinnya bertanda **Tidak bisa dibuka**. Lentera menyebut alasannya saat video itu dipilih atau ubinnya diklik lagi, dan saat materi yang memakainya dipilih atau ditayangkan. Di komputer ini layar memakai latar umum atau warna. Setelah codecnya dipasang, tutup lalu buka lagi Lentera supaya video itu dicoba lagi.
- **Latar yang dihapus** di satu komputer ikut terhapus di komputer lain.
- **Nama sama, gambar berbeda:** bila dua komputer menambahkan latar berbeda dengan nama yang sama sebelum sinkron, latar yang datang belakangan diberi nama lain, misalnya "Natal (2).jpg". Materi dan latar umum ikut nama barunya. Gambar yang sama persis menjadi satu latar.
- **Ruang akun:** setiap akun punya ruang 10 GB untuk latar. Bila penuh, latar baru tetap bisa dipakai di komputer ini, tetapi tidak diunggah sampai ada latar yang dihapus. Gambar yang sama di beberapa profil hanya dihitung sekali.
- Profil yang hanya bisa dilihat akun ini tidak mengunggah latar.
- Video besar butuh waktu. Video 500 MB dengan internet 10 Mbps butuh sekitar 7 menit untuk diunggah. Tambahkan video jauh sebelum ibadah, lalu pastikan sudah sampai di komputer gereja.
- Bila server Lentera belum diperbarui untuk latar, latar tetap milik masing-masing komputer. Setelah server diperbarui, latar yang sudah ada di setiap komputer digabung dan ikut terkirim.

### Menghapus profil

Profil yang dihapus lewat **Pilih profil** tidak diunduh lagi ke komputer ini. Bila Anda pemilik profil itu, profil juga dihapus dari akun dan dari komputer lain.

Bila profil dihapus dari komputer lain, komputer ini tetap menyimpan isinya tetapi tidak menyinkronkannya lagi. Tombol akun menunjukkan **Perlu perhatian** sampai profil itu dihapus juga di sini.

### Jam komputer

Perubahan terbaru ditentukan dari jam komputer yang mengubahnya. Bila jam komputer berbeda lebih dari 5 menit dari jam server, Lentera memperingatkannya di menu akun. Perbaiki tanggal dan jam Windows supaya perubahan baru tidak kalah oleh perubahan lama.

## Data dan cadangan

Folder data ada di `%LOCALAPPDATA%\Lentera` (macOS: `~/Library/Application Support/Lentera`). Data disimpan per profil di `profiles\<id profil>\library.db`, sebuah basis data SQLite, termasuk susunan ibadah, pilihan monitor, dan latar. Gambar dan video latar profil ada di `profiles\<id profil>\backgrounds`, unduhan latar dari akun yang belum selesai di `backgrounds\.unduh`, gambar diam video di `posters`, dan gambar kecil galeri di `thumbs`. Bila hilang, keduanya dibuat ulang (gambar diam video hanya di Windows). Saat Lentera 0.5.0 atau yang lebih baru pertama kali membuka profil dari versi 0.4.0 atau sebelumnya, `library.db` diperbarui otomatis untuk latar per materi; setelah itu profil tidak bisa dibuka lagi oleh versi lama. Profil yang dihapus dipindahkan ke `profiles-deleted\<id profil>`.

Terjemahan Alkitab yang diimpor disimpan di `alkitab.db` di folder data, satu untuk semua profil di komputer ini, dan tidak ikut terhapus bersama profil. Berkas ini tidak punya cadangan `.bak`; simpan berkas aslinya supaya bisa diimpor ulang.

Saat Lentera 0.3.0 atau yang lebih baru pertama kali dibuka, isi `library.json` dari Lentera 0.2.1 atau sebelumnya dipindahkan otomatis ke Profil utama. `library.json` tidak diubah dan tidak dibaca lagi, sehingga tetap ada sebagai cadangan. Bila `library.json` rusak, Lentera berhenti dengan pesan dan tidak membuat profil.

Setiap penyimpanan berlangsung dalam satu transaksi, jadi listrik padam saat menyimpan tidak meninggalkan data setengah tersimpan. `library.db.bak` berisi data profil saat Lentera terakhir dibuka; untuk memulihkannya, tutup Lentera lalu ganti `library.db` dengan salinan `library.db.bak`. Cadangan ini bukan riwayat lengkap; salin folder data secara berkala, terutama sebelum impor besar. Aplikasi tidak mengganti data rusak dengan pustaka kosong. Hanya satu proses dapat membuka folder data yang sama.

Untuk menyimpan di lokasi lain, jalankan `lentera.exe --data-dir "D:\Data Ibadah"`. Setelah pembaruan lewat tombol **Perbarui**, Lentera dibuka kembali dengan folder data yang sama. Tutup aplikasi sebelum menyalin atau memulihkan cadangan. Layar tayang menyimpan salinan slide sehingga mengedit materi tidak langsung mengubah slide yang sedang ditampilkan.

## Ruang lingkup versi ini

- Lirik, ayat teks, tab Alkitab dengan referensi dan terjemahan yang diimpor, pencarian, editor, susunan ibadah dengan susunan tersimpan, pratinjau, keluaran terpisah, layar penuh, blackout, dan latar berupa warna, gambar, atau video (video hanya di Windows), untuk semua materi atau per materi.
- Akun dengan masuk lewat kode email, dan sinkron profil antarkomputer lewat server Lentera.
- Windows 10/11 **64-bit** dengan installer dan pembaruan otomatis. macOS dari kode sumber. Antarmuka ditujukan untuk layar minimal sekitar 1024×640.
- Impor lagu, latar gambar dan video (termasuk latar per lagu dan latar tema), dan Alkitab EasyWorship 2009–8. Jadwal, presentasi, audio, dan tampilan teks tema EasyWorship belum ikut.
- Belum mencakup video sebagai materi tayang (dengan suara), PowerPoint, NDI, streaming, atau pencarian kata di seluruh Alkitab.
- Belum ada sertifikat penandatanganan aplikasi. Jangan gunakan untuk layanan langsung sebelum latihan dan pengujian di komputer / proyektor tujuan.

## Untuk pengembang

Logika data, susunan ibadah, impor, dan penyimpanan ada di `crates/lentera-core` beserta pengujiannya. Penyimpanan SQLite per profil dan pemindahan `library.json` ada di `src/store.rs`; skemanya diberi versi lewat `PRAGMA user_version`. Alkitab ada di `src/bible/`: daftar 66 kitab, pembaca referensi, impor OpenSong / Zefania / TSV, pembagian slide ayat, dan `alkitab.db`. Impor EasyWorship ada di `src/easyworship/`: lagu SQLite + RTF (6–8), tabel Paradox (2009) termasuk blob gambar di berkas `.MB`, latar galeri, media, tema, dan per lagu (`backgrounds.rs`), dan Alkitab `.ewb`; semuanya hanya membaca. Aplikasi ada di `crates/lentera-app`: logika di `src/main.rs`, tata letak dan tema di `ui/app.slint`, pembaruan otomatis (Velopack) di `src/update.rs`, pemutar video latar (Media Foundation) di `src/video.rs`, dan impor latar EasyWorship di `src/latar_easyworship.rs`. Tampilan digambar dengan renderer software Slint, tanpa browser tertanam atau server lokal. Tampilan Win32 lama ada di `crates/lentera-win32` dan tidak dirilis lagi. Rilis Windows dibuat oleh workflow `.github/workflows/rilis.yml` saat tag versi di-push. CI (`inti.yml`) berjalan untuk setiap PR dan push ke `main`; build ujinya memakai profil `ci` (release tanpa LTO) dan cache Rust yang diisi dari `main`. Rilis selalu dibangun bersih dengan profil `release`. Server login dan sinkron (Go + PostgreSQL) ada di `server/` dan sudah di-deploy dengan berkas di `server/deploy/`. Protokolnya ada di `docs/SINKRON.md`, logika sinkron di `crates/lentera-core/src/sync/` (galeri latar di `gallery.rs`, unggah dan unduh berkas latar di `transfer.rs`), dan layar masuk serta tombol akun di `crates/lentera-app/src/akun.rs`. Alamat server diambil saat build dari variabel `LENTERA_SERVER`. Bila kosong, layar masuk tidak aktif; workflow rilis berhenti bila variabel repositorinya kosong. Untuk uji, jalankan `lentera.exe --server http://127.0.0.1:8310`.

Di Windows, pasang Rust stable dengan target `x86_64-pc-windows-msvc` serta Microsoft C++ Build Tools / Windows SDK. Di macOS, pasang Rust stable dan Xcode Command Line Tools. Dari folder proyek:

```powershell
cargo test --locked
cargo build -p lentera-app --release --locked
```

Konfigurasi `.cargo/config.toml` menautkan C runtime Windows secara statis. Jalankan perintah dari folder proyek agar Cargo membaca konfigurasi tersebut. Hasil build ada di `target/release/lentera.exe` (macOS: `target/release/lentera`).

Uji alur otomatis menggunakan direktori data percobaan terpisah:

```powershell
.\target\release\lentera.exe --data-dir ".\test-data" --ui-smoke-test
```

Hasilnya ditulis ke `test-data/ui-smoke-result.json`; proses menutup diri setelah pengujian. Untuk ikut menyimpan tangkapan layar PNG ke folder data, build dengan fitur `snapshot`:

```powershell
cargo run -p lentera-app --release --features snapshot -- --data-dir ".\test-data" --ui-smoke-test
```

Argumen `--update-source <folder atau URL>` mengganti sumber pembaruan, untuk menguji paket buatan lokal.

Logo ada di `crates/lentera-app/assets/icon/`: `lentera.svg` untuk ukuran 40 px ke atas dan di dalam aplikasi, `lentera-kecil.svg` (garis lebih tebal) untuk 16–32 px. Setelah mengubah salah satunya, buat ulang `lentera.ico` dengan `python scripts/buat_ikon.py` (butuh Pillow dan Chrome atau Edge) lalu commit hasilnya. `build.rs` menanam ikon itu dan info versi ke `lentera.exe` tanpa `rc.exe`; workflow rilis memakainya juga untuk `Setup.exe`.

Kode sumber memakai lisensi MIT. Tampilan memakai Slint dengan lisensi Slint Royalty-free 2.0, yang mewajibkan atribusi di layar **Tentang**; jangan menghapus widget `AboutSlint` di `ui/app.slint`. Teks contoh adalah placeholder, bukan kumpulan lagu atau Alkitab berlisensi.
