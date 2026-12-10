# Pengujian Lentera

Semua pengujian dilakukan di satu komputer pengembangan Windows x64, kecuali hasil macOS dari GitHub Actions. Bagian awal mencatat versi 0.1.0 (16 November 2026); bagian berikutnya urut per perubahan. Hasil ini tidak mewakili semua komputer lama.

## Verifikasi kode

- `cargo test --locked`: 7 pengujian lulus.
- `cargo clippy --all-targets --locked -- -D warnings`: tanpa peringatan.
- Build release berhasil, ukuran executable 368.128 byte.
- Dependensi executable hanya DLL sistem Windows; C runtime ditautkan statis.

Pengujian model memeriksa pemisahan slide dan Unicode, impor yang gagal tanpa perubahan parsial, duplikat ayat, referensi susunan setelah penghapusan, pencarian, penulisan / pembacaan data dan cadangan, serta penolakan data rusak / versi tidak didukung.

## Uji alur aplikasi

Sembilan pemeriksaan otomatis dijalankan pada dua dataset, semuanya lulus:

1. Menayangkan slide pertama.
2. Memindahkan ke slide berikutnya.
3. Memindahkan ke materi berikutnya dalam susunan.
4. Kembali ke materi sebelumnya.
5. Mengaktifkan blackout.
6. Beralih ke layar penuh.
7. Kembali ke mode jendela.
8. Mencari berdasarkan isi teks.
9. Mengedit judul Unicode dan memverifikasi hasil penyimpanan.

Windows melaporkan dua monitor saat pengujian. Keberhasilan pemeriksaan jendela otomatis belum membuktikan bahwa semua konfigurasi proyektor bekerja dengan benar.

## Pemakaian memori awal

Proses disampel setiap sekitar 100 ms sepanjang pengujian singkat sekitar 3,6 detik. Angka berikut adalah nilai puncak yang teramati selama sampling, bukan pengukuran jangka panjang.

| Dataset | Working set | Private memory |
|---|---:|---:|
| Dua materi contoh | 12,78 MiB | 2,03 MiB |
| Dua materi + 31.000 ayat sintetis | 27,00 MiB | 26,77 MiB |

Dataset besar memakai teks sintetis, bukan terjemahan Alkitab berlisensi.

## Yang masih perlu diuji

- Pemeriksaan visual manual menyeluruh.
- Komputer sasaran dengan RAM 2–4 GB dan perangkat keras lama.
- Pemakaian ibadah dalam durasi panjang.
- Resolusi, skala tampilan, dan proyektor tujuan.

Untuk mengulang uji alur setelah build, gunakan folder data percobaan baru yang terpisah:

```powershell
.\target\release\lentera.exe --data-dir ".\test-data" --ui-smoke-test
```

Hasil ditulis ke `test-data/ui-smoke-result.json`. Jangan gunakan folder data ibadah nyata untuk pengujian ini.

## Pemecahan core + app — 17 November 2026

Kode dipecah menjadi `crates/lentera-core` dan `crates/lentera-win32`. Diuji di komputer pengembangan yang sama (Windows 11, Rust 1.100.0):

- `cargo test --locked`: 16 pengujian lulus (7 lama + 9 baru untuk navigasi susunan, slide, editor, impor berkas, folder data per OS, dan kunci folder data).
- `cargo clippy --all-targets --locked -- -D warnings` dan `cargo fmt --all --check`: bersih.
- `cargo clippy -p lentera-core --target aarch64-apple-darwin`: bersih. Ini hanya memastikan inti dapat dikompilasi untuk macOS; tes di Mac dijalankan lewat GitHub Actions.
- Executable 369.152 byte (sebelumnya 368.128).
- Uji alur UI: 9 dari 9 pemeriksaan lulus.
- Kunci folder data: saat aplikasi berjalan, proses lain tidak bisa mengunci `library.lock`; setelah aplikasi ditutup, kunci lepas.
- Peak working set pada data contoh, diukur dengan skrip yang sama untuk kedua versi: 0.1.0 = 14,76 MiB, hasil pemecahan = 14,79 MiB. Angka ini memakai metode berbeda dari tabel di atas, jadi bandingkan hanya satu sama lain.

## Installer dan pembaruan otomatis 0.1.1 — 17 November 2026

Diuji di komputer pengembangan yang sama dengan paket buatan lokal (`vpk` 1.2.161, crate `velopack` 1.2.161). Sumber pembaruan diarahkan ke folder lokal lewat `--update-source`; jalur GitHub Releases baru teruji setelah rilis pertama diterbitkan.

- `cargo test --locked` 16 lulus; clippy bersih; uji alur UI 9 dari 9 lulus; peak working set 13,19 MiB.
- Executable 2.236.416 byte. Installer `LenteraApp-win-Setup.exe` sekitar 10,7 MB; paket pembaruan penuh 3,2 MB; paket delta untuk perubahan kecil 4 KB.
- **Pasang** (`Setup.exe --silent`): terpasang di `%LOCALAPPDATA%\LenteraApp`, shortcut Desktop dan Start Menu dibuat, entri uninstall "Lentera" ada.
- **Pembaruan saat ditutup** (0.1.1 → 0.1.2): versi baru terunduh di latar belakang, tombol **Perbarui ke 0.1.2** dan pesan status muncul. Setelah jendela ditutup, 0.1.2 terpasang tanpa membuka ulang Lentera.
- **Pembaruan lewat tombol** (0.1.3 → 0.1.4): dialog konfirmasi menunggu (dibiarkan 20 detik, tidak ada yang terpasang). **No**: tidak ada perubahan, tombol tetap ada. **Yes**: Lentera ditutup, diperbarui, dan dibuka kembali dengan `--data-dir` yang sama.
- Versi terbaru tidak menampilkan tombol pembaruan.
- **Uninstall** (`Update.exe uninstall`): folder program, shortcut, dan entri uninstall terhapus. Folder data uji dan `%LOCALAPPDATA%\Lentera` tetap utuh (hash sama dengan cadangan sebelum uji).

Catatan: `Setup.exe` dari Velopack 1.2.161 crash bila diberi argumen tambahan setelah `--`. Lentera tidak memakai fitur itu. Versi portable dan pembaruan dari GitHub Releases belum diuji di sini.

## Tampilan baru Slint (`lentera-app`) — 17 November 2026

Belum dirilis. Diuji di komputer pengembangan yang sama (Windows 11, dua monitor, Slint 1.19.0, renderer software).

- `cargo clippy -p lentera-app --all-targets --locked -- -D warnings` (dengan dan tanpa fitur `snapshot`) dan `cargo fmt --all --check`: bersih.
- Uji alur UI: 11 dari 11 pemeriksaan lulus, yaitu 9 pemeriksaan yang sama dengan versi Win32 ditambah pembagian slide di editor dan kembali dari editor. Lulus juga pada data dengan 31.000 ayat sintetis.
- Tangkapan layar jendela operator (mode tayang dan edit) serta jendela proyektor diperiksa mata dan sesuai rancangan.
- Executable rilis 11.051.008 byte (Win32: 2.234.880 byte).
- Peak working set, diukur dengan skrip yang sama untuk kedua tampilan:

| Data | Slint (`lentera-app`) | Win32 (`lentera.exe`) |
|---|---:|---:|
| Contoh, dibuka tanpa tindakan | 34,1 MiB (private 8,5) | 15,1 MiB (private 2,2) |
| Contoh, uji alur | 34,4 MiB (private 16,7) | 15,3 MiB (private 2,3) |
| Contoh + 31.000 ayat sintetis, uji alur | 42,1 MiB (private 25,9) | 29,1 MiB (private 16,7) |

- macOS: `cargo check --target aarch64-apple-darwin` tidak bisa dijalankan dari Windows karena crate `ring` (dipakai Velopack untuk HTTPS) perlu compiler C untuk macOS. Build, clippy, dan uji alur macOS dijalankan di GitHub Actions (job **Aplikasi Slint** di `inti.yml`).

Belum diuji: pemakaian keyboard dan mouse secara manual, macOS di Mac sungguhan, proyektor sungguhan, skala tampilan selain 100%, dan pembaruan otomatis lewat installer untuk aplikasi ini.

## Rilis 0.2.0 dan pembaruan dari 0.1.1 — 17 November 2026

Sejak 0.2.0, `lentera.exe` yang dirilis adalah aplikasi Slint (`crates/lentera-app`). Tampilan Win32 kini bernama `lentera-win32.exe` dan tidak dirilis. Diuji di komputer pengembangan yang sama.

- `cargo test --locked` 16 lulus; `cargo clippy --all-targets` (juga dengan fitur `snapshot`) dan `cargo fmt --all --check` bersih.
- Uji alur UI: Slint 11 dari 11, Win32 (`lentera-win32.exe`) 9 dari 9.
- Layar **Tentang** dengan widget `AboutSlint` tampil (tangkapan layar diperiksa mata). Manifest Windows (DPI per monitor, dialog bergaya modern) tertanam di `lentera.exe`.
- Executable rilis 11.117.056 byte.
- THIRD-PARTY-NOTICES disusun ulang dari crate yang benar-benar dibangun (`cargo tree`): 294 crate, semuanya dengan teks lisensi. Crate Slint dicantumkan dengan lisensi Royalty-free 2.0.
- CI commit `52b2b46` (run 44107733899): build, clippy, dan uji alur UI aplikasi Slint lulus di Windows dan **macOS** (runner `macos-latest`). Sejak itu uji alur macOS menjadi wajib di CI. Tangkapan layar macOS belum diperiksa.
- Commit `ddcd2ec` lulus uji alur macOS pada run push (44112713498) tetapi gagal pada run pull request (44113014516), dengan kode yang sama. Pemeriksaan yang terlihat di log lulus; dugaan penyebabnya pemeriksaan layar penuh / jendela yang dilakukan 0,45 detik setelah perpindahan, sedangkan macOS memakai animasi. Kedua pemeriksaan itu kini menunggu hingga sekitar 5 detik sampai keadaan jendela berubah, dan laporan uji mencantumkan daftar `failed`. Di Windows uji alur lulus tiga kali berturut-turut setelah perubahan ini.

**Pembaruan.** Diuji dengan paket uji terpisah (`--packId LenteraAppUji`, tanpa shortcut) dalam bentuk ZIP portable, supaya Lentera yang terpasang di komputer ini tidak tersentuh. Versi 0.1.1 memakai salinan `lentera.exe` 0.1.1 yang terpasang; 0.2.0–0.2.2 memakai build rilis aplikasi Slint. `vpk` dan crate `velopack` 1.2.161; sumber pembaruan lewat `--update-source`.

- **0.1.1 (Win32) → 0.2.0 (Slint), saat ditutup:** 0.1.1 mengunduh 0.2.0 di latar belakang. Setelah jendela ditutup, 0.2.0 terpasang tanpa membuka ulang. `library.json` byte-identik sebelum dan sesudah. Aplikasi hasil pembaruan lulus uji alur 11 dari 11 dengan versi 0.2.0.
- **0.2.0 → 0.2.1, saat ditutup:** status "Lentera 0.2.1 sudah diunduh …" dan tombol **Perbarui ke 0.2.1** muncul (dibaca lewat UI Automation). Paket delta 2 KB. Setelah ditutup, 0.2.1 terpasang; data tetap byte-identik.
- **0.2.1 → 0.2.2, lewat tombol:** dialog "Perbarui Lentera" muncul dan menunggu (dibiarkan 3 detik, tidak ada yang terpasang). **Yes**: Lentera ditutup, diperbarui ke 0.2.2, lalu dibuka kembali dengan `--data-dir` dan `--update-source` yang sama. Dialog dicari dengan Win32 FindWindow karena UI Automation tidak melihatnya.
- Ukuran paket uji: 0.2.0 penuh 8,1 MB, delta 0.1.1 → 0.2.0 5,1 MB, ZIP portable 8,1 MB, `Setup.exe` 15,6 MB.

Belum diuji: `Setup.exe` 0.2.0 (hanya versi portable), pembaruan dari GitHub Releases, SmartScreen, Mac sungguhan, proyektor sungguhan, dan pemakaian keyboard / mouse secara manual.

## Rilis 0.2.1: logo dan ikon aplikasi — 18 November 2026

Diuji di komputer pengembangan yang sama (Windows 11, dua monitor, skala 100%).

- `cargo test --locked` 16 lulus; `cargo clippy -p lentera-app --all-targets` (juga dengan fitur `snapshot`) dan `cargo fmt --all --check` bersih. CI commit `7eac602` lulus di Windows dan macOS (run 44327335824 dan 44327581408).
- `lentera.ico` berisi 16, 20, 24, 32, 40, 48, 64 (bitmap) dan 256 px (PNG). Ukuran 16–32 px digambar dari `lentera-kecil.svg`.
- `lentera.exe`: ikon terbaca pada 16, 32, dan 256 px lewat `PrivateExtractIcons`; info versi FileDescription/ProductName "Lentera", FileVersion/ProductVersion 0.2.1.
- Jendela operator yang berjalan memakai ikon 16×16 untuk title bar dan 32×32 untuk taskbar (dibaca dengan `WM_GETICON`). Uji alur UI lulus; tangkapan layar menunjukkan logo di bilah atas dan layar **Tentang**.
- `vpk pack` 1.2.161 dengan `--icon` (paket uji `LenteraAppUji`, tidak dipasang): `Setup.exe`, `Update.exe`, dan peluncur `Lentera.exe` di paket memakai ikon Lentera; peluncur juga membawa info versi 0.2.1.
- Shortcut Desktop dan Start Menu yang dibuat installer menunjuk ke `LenteraApp\current\lentera.exe`, jadi ikonnya ikut berganti setelah pembaruan terpasang (bisa tertunda oleh cache ikon Windows).

Belum diuji: pembaruan 0.2.0 → 0.2.1 dari GitHub Releases, tampilan ikon pada skala tampilan selain 100%, dan Settings → Apps.

## Penyimpanan SQLite per profil — 19 November 2026

Belum dirilis. Diuji di komputer pengembangan yang sama (Windows 11, dua monitor), build rilis tanpa fitur `snapshot`.

- `cargo test -p lentera-core --locked`: 22 lulus, termasuk 6 tes baru untuk penyimpanan: profil pertama berisi materi contoh; `library.json` dipindahkan tanpa diubah dan tidak dipindahkan dua kali; `library.json` rusak tidak membuat profil; hanya materi yang berubah yang ditulis, materi terhapus menjadi tanda hapus, id lokal tidak dipakai ulang, dan cadangan berisi keadaan saat dibuka; profil yang pembuatannya terputus diabaikan dan profil dari versi lebih baru menolak dibuka; pustaka tidak valid tidak disimpan. `cargo clippy --workspace --all-targets` (juga `lentera-app` dengan `snapshot`) dan `cargo fmt --all --check` bersih.
- Uji alur UI di folder kosong: `lentera` 11/11, `lentera-win32` 9/9. Satu profil terbentuk dengan materi contoh.
- Pemindahan `library.json` 5,1 MB (2 materi contoh + 31.000 ayat sintetis): uji alur `lentera` 11/11 dan `lentera-win32` 9/9. Isi basis data dibandingkan dengan JSON: 31.002 materi sama persis (kecuali materi 1 yang memang diubah uji alur), susunan, latar, dan monitor sama, setiap materi punya UUID v7 unik, dan `library.json` tidak berubah. `library.db` 5,8 MB; `library.db.bak` terbentuk saat dibuka ulang.
- Salinan `library.json` asli pengguna (3 materi) dibuka biasa lalu ditutup: ketiga materi, susunan, latar, dan monitor pindah sama persis; salinan JSON byte-identik. Folder data asli tidak dipakai.
- Ukuran `lentera.exe`: 12.350.976 byte (0.2.1: 11.176.448 byte, +1,1 MB untuk SQLite). `lentera-win32.exe`: 3.408.896 byte.
- Puncak working set selama uji alur (diambil tiap 30 ms; kasar):

| Data | Versi ini | 0.2.1 terpasang |
|---|---:|---:|
| Folder kosong | 36,8 MiB | 43,6 MiB |
| 31.000 ayat, saat pemindahan | 45,4 MiB | 52,9 MiB (JSON) |
| 31.000 ayat, dibuka ulang dari SQLite | 47,1 MiB | — |
| Win32, folder kosong / 31.000 ayat | 16,3 / 30,2 MiB | — |

  0.2.1 dijalankan dari folder instalasinya, jadi angkanya tidak sepenuhnya setara. Kesimpulannya hanya: tidak terlihat kenaikan RAM.

Belum diuji: macOS (menunggu CI), pembaruan dari 0.2.1 terpasang ke versi ini dengan data asli, folder data di flashdisk atau folder jaringan, dan listrik padam saat menyimpan (hanya dijamin oleh transaksi SQLite, tidak disimulasikan).

## Pilih profil — 19 November 2026

Belum dirilis. Diuji di komputer pengembangan yang sama (Windows 11, dua monitor).

- `cargo test --workspace --locked`: 26 lulus di `lentera-core`, termasuk 4 tes baru: profil baru kosong dan menyalin latar serta monitor; aturan nama (wajib diisi, paling panjang 40 karakter, unik tanpa membedakan huruf besar/kecil, spasi dirapikan, id berisi path ditolak); `Store::open` membuka profil yang terakhir dibuka; hapus profil memindahkan folder ke `profiles-deleted` dan profil terakhir tidak bisa dihapus. `cargo clippy` untuk `lentera-core`, `lentera-win32`, `lentera-app`, dan `lentera-app` dengan `snapshot` (`-D warnings`) serta `cargo fmt --all --check` bersih.
- Uji alur UI `lentera` (build rilis dengan `snapshot`) di folder kosong: 17/17, termasuk 6 pemeriksaan baru: daftar profil, membuat profil "  Komisi Pemuda ✓ " (nama dirapikan, pustaka kosong, tayangan berhenti, monitor tetap), dua kartu profil, ganti nama Profil utama menjadi "Ibadah Umum", berganti kembali ke profil itu (materi hasil uji edit masih ada), dan menghapus profil Komisi Pemuda. `lentera-win32`: lulus.
- Tangkapan layar diperiksa: layar **Pilih profil**, dan bilah atas pada 1024×640. Pada lebar itu tombol profil hanya menampilkan lingkaran dan tombol **Tutup proyektor** serta **Impor** tidak terpotong.
- Dibuka manual dengan dua profil (folder profil yang dihapus uji alur dipindahkan kembali dari `profiles-deleted` ke `profiles`): layar **Pilih profil** langsung muncul, profil terakhir dibuka (Ibadah Umum) bertanda "Sedang dibuka", dan judul jendela "Lentera 0.2.1 · Ibadah Umum". Profil yang dipulihkan tampil lagi.

Belum diuji: dialog konfirmasi (ganti profil saat tayang, hapus profil) yang dilewati uji alur, navigasi layar profil dengan keyboard saja dan pembaca layar, macOS (menunggu CI), serta data asli pengguna dengan beberapa profil.

## Server login dan sinkron — 19 November 2026

Belum dipakai aplikasi dan belum di-deploy. Diuji di komputer pengembangan (Windows 11) dengan Go 1.26.5 dan PostgreSQL 18.4 lokal (cluster sementara di port 54331, bukan layanan PostgreSQL yang terpasang).

- `go vet ./...` dan `gofmt -l` bersih. `go test -count=1 ./...` dengan `TEST_DATABASE_URL`: 21 tes lulus.
  - Login: kode dikirim sekali dalam 60 detik, kode salah mengurangi sisa percobaan, 5 kali salah membuang kode, kode hanya bisa dipakai sekali, sesi kedaluwarsa ditolak, sesi lama diperpanjang saat dipakai, akun nonaktif tidak bisa masuk, email gagal tidak menahan percobaan berikutnya.
  - Profil: dibuat dengan id dari aplikasi, ganti nama yang lebih lama kalah, id milik akun lain ditolak, aturan nama, daftar per akun.
  - Sinkron: dua perangkat saling menerima materi, susunan, dan latar; tanda hapus tanpa judul dan isi; perubahan terbaru menang dan perangkat yang kalah menerima versi pemenang; kiriman sendiri tidak dikirim balik; waktu lebih dari 10 menit di depan jam server diganti; susunan yang menyebut materi tak dikenal ditolak tanpa mengubah apa pun; halaman per jumlah dan ukuran; 8 perangkat bersamaan × 25 kiriman menghasilkan 200 revisi unik; peran `viewer` / `editor` / `owner`, profil terhapus (410), cursor di depan server (409), dan kiriman tidak valid ditolak utuh.
  - HTTP: alur lengkap dari kode email sampai logout lewat endpoint `/v1`, JSON rusak (400), permintaan terlalu besar (413), dan batas laju (429).
- Program `lentera-server.exe` (12,5 MB, `CGO_ENABLED=0`) dijalankan manual: `migrate up` / `status`, lalu `serve`. Lewat `curl`: health, minta kode (kode muncul di log), verifikasi, buat profil, sinkron satu materi, daftar profil dengan revisi 1, dan `401` tanpa token. Token tidak tercatat di log.

Belum diuji: `go test -race` (butuh cgo; berjalan di CI Linux), pengiriman email lewat Resend, server di belakang Caddy, beban dengan 31.000 ayat lewat HTTP, dan aplikasi Lentera sebagai klien.

## Alkitab — 21 November 2026

Belum dirilis. Diuji di komputer pengembangan yang sama (Windows 11, dua monitor), hanya dengan teks buatan. Tidak ada terjemahan Alkitab asli yang dipakai.

- `cargo test --workspace --locked`: 50 lulus di `lentera-core`, termasuk 24 tes baru:
  - Kitab: tabel 66 kitab lengkap dengan nama dan singkatan unik; nama Indonesia, Inggris, singkatan TB, dan angka Romawi; awal nama harus menunjuk satu kitab (`Fil` → Filipi, `Ye` menyebut tiga pilihan).
  - Referensi: satu ayat, rentang, lintas pasal, koma, titik koma, satu dan beberapa pasal, kitab satu pasal (`Yud 3`), nama kitab saja, referensi yang masih diketik (`Yoh 3:`), pesan galat, label yang rapi, dan rentang yang dipendekkan sampai ayat terakhir.
  - Impor: OpenSong menurut nama kitab dengan ayat gabungan `5-6` dan kitab di luar 66 dilewati; OpenSong dengan 66 nama tak dikenal memakai urutan; Zefania dengan nomor kitab, bagian `INFORMATION`, dan catatan kaki dibuang; TSV dua bentuk dengan BOM dan baris judul; galat yang menyebut nomor baris.
  - `alkitab.db`: tambah, singkatan ganda ditolak, buka ulang, lookup rentang / daftar / ayat gabungan, galat (kitab tidak ada, pasal dan ayat di luar jangkauan), hapus terjemahan beserta ayatnya, dan skema yang lebih baru ditolak.
  - Slide: nomor ayat kecil, 1–3 ayat per slide dengan slide baru di pasal baru, ayat panjang mendapat slide sendiri, dan pemotongan baris tidak menghilangkan kata.
  - Materi sementara tampil seperti materi biasa tetapi tidak tersimpan di pustaka, dan id-nya tidak dipakai ulang.
- `cargo clippy` untuk `lentera-core`, `lentera-win32`, `lentera-app`, dan `lentera-app` dengan `snapshot` (`-D warnings`) serta `cargo fmt --all --check` bersih.
- Uji alur UI `lentera`: 24/24 di build debug dengan `snapshot` dan di build rilis, termasuk 7 pemeriksaan baru: tab Alkitab kosong; membaca berkas TSV buatan (36 ayat, singkatan usulan "AU"); menyimpannya sebagai "UJI"; `yoh 3:16-18` menampilkan slide dan daftar 36 ayat; Shift+klik ayat 20 menjadi `Yoh 3:16-20` dengan 5 ayat tersorot; menayangkannya tanpa masuk pustaka; **+ Susunan** menyimpan "Yohanes 3:16-20 (UJI)" ke pustaka dan susunan, dan layar tayang pindah ke materi yang tersimpan. `lentera-win32`: lulus.
- Program rilis 12,8 MB (12.792.832 byte). `THIRD-PARTY-NOTICES.txt` tidak berubah karena `roxmltree` sudah dipakai Slint.
- Kecepatan, build rilis, dengan teks sintetis 33.575 ayat dalam 66 kitab:

  | Langkah | Waktu |
  |---|---:|
  | Membaca OpenSong XML 3,9 MB / Zefania XML 4,4 MB | 24 / 26 ms |
  | Menyimpan satu terjemahan ke `alkitab.db` | 42 ms |
  | 100 kali lookup referensi | 22 ms |
  | Satu lookup 300 ayat | 0,27 ms |
  | Menghapus terjemahan (termasuk `VACUUM`) | 82 ms |

  `alkitab.db` berisi dua terjemahan sintetis berukuran 9,0 MB.
- Tangkapan layar diperiksa: tab Alkitab kosong, form impor, tab dengan `Yoh 3:16-18` dan daftar ayat, serta slide proyektor dengan nomor ayat kecil. Pada 1024×640 daftar ayat sempit tetapi masih terbaca.

Belum diuji: berkas Alkitab asli (OpenSong dan Zefania dari sumber lain bisa berbeda strukturnya), dialog pilih berkas dan konfirmasi hapus terjemahan yang dilewati uji alur, proyektor 4:3, daftar ayat dengan keyboard saja dan pembaca layar, pemakaian RAM dengan Alkitab lengkap, dan macOS (menunggu CI).

## Rilis 0.3.0 — 21 November 2026

Berisi penyimpanan SQLite per profil, layar Pilih profil, dan tab Alkitab dari bagian-bagian di atas. Diuji di komputer pengembangan yang sama (Windows 11).

- Versi workspace 0.3.0 (`Cargo.lock`: 3 crate Lentera) dan `app.manifest` 0.3.0.0.
- `cargo test --workspace --locked`: 50 lulus. `cargo clippy` untuk `lentera-core`, `lentera-win32`, dan `lentera-app` (`-D warnings`) serta `cargo fmt --all --check` bersih. `THIRD-PARTY-NOTICES.txt` disusun ulang: 300 crate, tidak berubah.
- Build rilis `lentera.exe`: 12.792.832 byte (0.2.1: 11.176.448 byte). FileVersion / ProductVersion 0.3.0, FileDescription "Lentera".
- Uji alur UI build rilis di folder kosong: 24/24, versi 0.3.0. `lentera-win32`: 9/9.
- **Pemindahan data asli.** Salinan `library.json` dari Lentera 0.2.1 yang terpasang di komputer ini (4 materi, 1 baris susunan) dibuka dengan `--data-dir` pada folder salinan:
  - Judul jendela "Lentera 0.3.0 · Profil utama", lalu ditutup normal (kode keluar 0).
  - `profiles/<id>/library.db` dibuat. Keempat materi sama persis (id, jenis, judul, isi), begitu juga susunan, latar, dan pilihan monitor. UUID unik, `PRAGMA integrity_check` = ok, `user_version` 1.
  - `library.json` tidak berubah (hash sama).
  - Dibuka kedua kali: profil yang sama terbuka, `library.db.bak` dibuat, tidak ada profil ganda.

Belum diuji: pembaruan otomatis 0.2.1 → 0.3.0 lewat GitHub Releases di instalasi asli (baru bisa setelah rilis diterbitkan), macOS (menunggu CI), dan tab Alkitab dengan berkas terjemahan asli.

## Impor EasyWorship — 22 November 2026

Belum dirilis. Diuji di komputer pengembangan yang sama (Windows 11, dua monitor) dengan salinan data EasyWorship milik pengembang: EasyWorship 2009 dan 7 dari ekspor di SSD eksternal, serta EasyWorship 8 yang terpasang di komputer ini. Data asli hanya dibaca dari salinan; teks lagu dan Alkitabnya tidak masuk repositori.

- `cargo test -p lentera-core --locked`: 66 lulus, termasuk 16 tes baru:
  - RTF EasyWorship 6–8: slide dipisah penanda `\sdslidemarker`, label bagian tersembunyi dibuang tetapi baris lirik tersembunyi tetap ikut, `\uN` termasuk pasangan surrogate, dan karakter Windows-1252. Label dikenali ("End", "Verse2", "end 1"), bukan baris lirik ("Chorus 2x", "Endless").
  - Lagu EasyWorship 6–8 (SQLite buatan, di folder bernama `ew7 #1`): dibaca lewat `Songs.db`, `SongWords.db`, atau foldernya, tanpa membuat berkas jurnal; pesan yang jelas bila `SongWords.db` tidak ada.
  - Lagu EasyWorship 2009: tabel Paradox buatan dengan memo di dalam baris dan di berkas `.MB`.
  - Alkitab `.ewb` 6–8 (letak ayat dalam satuan UTF-16, termasuk emoji; ayat rusak dan kitab di luar 66 dilewati) dan 2009 (biner + zlib, ayat yang berlanjut ke baris berikutnya).
  - Berkas lain ditolak dengan pesan yang jelas.
  - Rencana impor: lagu yang sudah ada dilewati (tanda baca dan huruf besar/kecil diabaikan), judul kembar diberi nomor, impor ulang tidak menambah apa pun.
- `cargo clippy` untuk `lentera-core`, `lentera-app`, dan `lentera-win32` (`-D warnings`) serta `cargo fmt --all --check` bersih. `miniz_oxide` (zlib) sudah tercantum di `THIRD-PARTY-NOTICES.txt`.
- Uji alur UI: 25/25 di build `ci` dengan `snapshot` dan di build rilis, termasuk pemeriksaan baru `songs_imported`: tiga lagu masuk lewat jalur impor yang sama, satu dilewati karena sudah ada, satu menjadi "Lagu Impor Uji (2)", tersimpan di `library.db`, dan lagu pertama terpilih. Tangkapan menu **Impor** pada jendela 1024×640: keempat baris dan petunjuknya tidak terpotong.
- Program rilis 12,9 MB (12.889.088 byte; 0.3.0: 12.792.832 byte).
- **Lagu, data asli** (build rilis):

  | Sumber | Lagu berlirik | Tanpa lirik | Waktu baca |
  |---|---:|---:|---:|
  | EasyWorship 2009 (Paradox) | 510 | 7 | 33 ms |
  | EasyWorship 7 (SQLite + RTF) | 483 | 7 | 26 ms |
  | EasyWorship 8 terpasang | 0 | 0 | <1 ms |

  - Dibandingkan dengan ekspor teks yang dibuat terpisah dari database yang sama: 464 dari 510 lagu EasyWorship 2009 dan 439 dari 483 lagu EasyWorship 7 sama isinya (tanda baca, spasi, dan huruf besar/kecil diabaikan). Semua 90 sisanya hanya berbeda karena label yang dibuang ("End", "Verse 1–3", "Bridge"); tidak ada kata lirik yang hilang atau bertambah.
  - Impor ke pustaka kosong: EasyWorship 2009 menambah 509 lagu (1 lagu muncul dua kali di database). Lalu EasyWorship 7: 91 lagu baru (35 di antaranya diberi nomor karena liriknya berbeda dari lagu 2009 berjudul sama), 392 sudah ada dan dilewati. Kedua impor diulang: 0 lagu baru.
- **Alkitab, data asli** (build rilis):

  | Berkas | Ayat | Dilewati | Waktu baca |
  |---|---:|---:|---:|
  | TB, EasyWorship 7 | 31.172 | 0 | 76 ms |
  | KJV, EasyWorship 8 | 31.102 | 0 | 72 ms |
  | KJV, EasyWorship 2009 | 31.102 | 0 | 60 ms |
  | TB, EasyWorship 2009 | 31.102 | 21 | 62 ms |

  TB (EasyWorship 7), KJV (EasyWorship 8), dan KJV (EasyWorship 2009) sama ayat per ayat dengan ekspor. Nama dan singkatan terbaca dari berkas 6–8 ("Alkitab Terjemahan Baru" / TB, "King James Version" / KJV). TB EasyWorship 2009 adalah edisi lain (tanda kutip lurus, susunan ayat berbeda); 21 nomor ayat ganda dilewati.
- Folder EasyWorship di komputer ini terdeteksi: `C:\Users\Public\Documents\Softouch\EasyWorship\Default\v6.1\Databases\Data\Songs.db` dan `C:\ProgramData\Softouch\Easyworship.v8\Plugins\Bibles`. Database EasyWorship memakai jurnal biasa (bukan WAL), jadi membaca dengan `immutable=1` mendapat semua data yang sudah disimpan EasyWorship.

- **Dialog bawaan Windows, setelah uji pertama pengguna.** Pada uji pertama Lentera macet setelah `Songs.db` dipilih. Klik dikirim sebagai pesan jendela (`PostMessage`, tanpa menggerakkan mouse) ke build uji di folder data kosong, dan gambar jendela ditangkap dengan `PrintWindow`:
  - Sebelum perbaikan: **Impor → Lagu dari EasyWorship** membuka dialog berkas dengan benar. Setelah `F:\…\ew7-databases\Songs.db` dipilih, dialog konfirmasi "Impor lagu EasyWorship" sudah dibuat tetapi tidak pernah terlihat, jendela Lentera tetap nonaktif, dan proses memakai ±80% satu inti CPU. Penyebab: setelah dialog berkas tertutup, jendela Lentera perlu digambar ulang. Selama callback klik masih berjalan, winit terus mengulang permintaan gambar ulang, jadi antrean pesan Windows tidak pernah kosong, padahal MessageBox baru tampil saat antrean kosong. Uji alur otomatis tidak menangkap ini karena tidak memakai dialog berkas.
  - Perbaikan: berkas yang dipilih diproses 50 ms setelah callback selesai (`pick_file_then`), untuk keempat impor (lirik, ayat TSV, lagu EasyWorship, Alkitab).
  - Sesudah perbaikan, lewat klik di menu: konfirmasi tampil di depan dengan jumlah yang benar (483 ditemukan, 479 baru, 4 sudah ada, 6 diberi nomor, 7 tanpa lirik). **Yes** mengimpor 479 lagu dan menampilkan "479 lagu EasyWorship diimpor.", dan CPU kembali diam. Memilih `README.md` menampilkan pesan "Impor EasyWorship gagal" di depan. **Impor → Alkitab lengkap** dengan `TB.ewb` membuka formulir (66 kitab, 31.172 ayat; TB / Alkitab Terjemahan Baru), lalu **Simpan** menulis "TB tersimpan: 31.172 ayat."
  - Diperiksa ulang: fmt, clippy (core, app, app dengan `snapshot`, win32), 66 tes core, uji alur UI 25/25.

Belum diuji: klik dengan mouse sungguhan di komputer lain, EasyWorship 6 asli, dan database EasyWorship dari gereja lain (termasuk lagu dengan format RTF lain).

## Pustaka lebih dari 500 materi — 22 November 2026

Belum dirilis. Sebelumnya daftar pustaka berhenti di 500 materi pertama (urut masuk), jadi setelah mengimpor ratusan lagu sisanya hanya bisa ditemukan lewat pencarian. Sekarang semua materi tampil.

Diukur di komputer pengembangan (Intel i5-13500, 32 GB, Windows 11) dengan build rilis (`lto`, `opt-level = "s"`), renderer software, jendela operator 1360×840 pada skala 100%, dan folder `--data-dir` sementara. Data: 600, 2.000, dan 5.000 lagu sintetis, rata-rata 695 huruf dan 9 slide per lagu (sekitar dua kali rata-rata lagu EasyWorship asli yang diperiksa: 355 huruf, 8,6 slide). Mode ukur sementara (tidak ikut di-commit) memanggil `refresh_library`, lalu menggambar seluruh jendela operator dengan `Window::take_snapshot`. Ini batas atas satu frame karena tanpa partial rendering. Pengukuran meliputi mengetik "kasih setia" huruf demi huruf lalu menghapusnya, mengetik "zzzz", dan menggulir daftar sampai bawah dengan roda mouse (2.600 px per langkah). Memori dibaca dengan `GetProcessMemoryInfo`. Setiap angka adalah median dari 5 kali buka.

`refresh_library` untuk daftar penuh (kotak cari kosong):

| Lagu | Batas 500 (lama) | Tanpa batas, sebelum perbaikan | Tanpa batas (sekarang) |
|---:|---:|---:|---:|
| 600 | 1,64 ms (500 baris) | 1,89 ms | 0,58 ms |
| 2.000 | 1,55 ms (500 baris) | 5,98 ms | 1,78 ms |
| 5.000 | 1,62 ms (500 baris) | 14,97 ms | 4,34 ms |

Tanpa batas (sekarang):

| Lagu | Mengetik: `refresh_library` terlama | Mengetik: refresh + gambar jendela, median / terlama | Gulir sampai bawah: langkah, gambar median / terlama | Peak working set (batas 500 → sekarang) |
|---:|---:|---:|---:|---:|
| 2 (contoh) | 0,04 ms | 10,6 / 11,6 ms | — | 36,4 → 36,5 MiB |
| 600 | 0,85 ms | 12,0 / 13,1 ms | 13, 11,1 / 13,8 ms | 38,3 → 38,4 MiB |
| 2.000 | 2,79 ms | 13,6 / 14,7 ms | 41, 11,0 / 12,2 ms | 41,3 → 42,0 MiB |
| 5.000 | 6,68 ms | 16,7 / 18,7 ms | 101, 10,9 / 12,3 ms | 43,9 → 45,6 MiB |

Membuka profil (membaca `library.db`) 9 / 14 / 22 ms untuk 600 / 2.000 / 5.000 lagu. Pembukaan pertama, yang juga memindahkan `library.json`, 10 / 20 / 36 ms.

Temuan:

- **Daftar Slint tervirtualisasi, juga dengan renderer software.** `for` yang langsung berada di dalam `ListView` dikompilasi Slint 1.19 sebagai repeater ListView (`update_visible_instances` di `i-slint-core`, tidak bergantung pada renderer), jadi hanya baris yang terlihat yang dibuat. Hasil ukur cocok: menggambar jendela tetap ±11 ms untuk 2 maupun 5.000 baris, juga saat digulir sampai baris ke-5.000, dan working set hanya naik 0,6 MiB selama mengetik dan menggulir 5.000 baris.
- **Biaya terbesar ada di pembuatan baris, bukan di pencarian.** Pencarian dengan kotak kosong hanya 0,03 ms untuk 5.000 lagu. Keterangan "Lirik · 9 slide" dulu dihitung dengan memotong seluruh isi setiap lagu menjadi slide. Sekarang `Item::slide_count` menghitungnya per byte tanpa menyalin teks (2,9 ms untuk 5.000 lagu), sehingga daftar penuh turun dari 15,0 ke 4,3 ms.
- Huruf pertama yang diketik paling berat karena hampir semua lagu cocok: `refresh_library` 6,1 ms untuk 5.000 lagu. Teks yang tidak cocok sama sekali ("zzzz") 3,6 ms; ini biaya mengubah seluruh isi pustaka ke huruf kecil.
- Memori bertambah 1,8 MiB untuk 5.000 lagu dibanding batas 500. Sebagian besar kenaikan dibanding pustaka contoh adalah isi pustaka itu sendiri.

Keputusan: batas 500 dihapus. Urutan tetap urutan masuk. Jumlah di atas daftar memakai titik ribuan ("5.000 materi", "12 dari 600").

Verifikasi:

- `cargo test -p lentera-core --locked`: 52 lulus, termasuk 2 tes baru. Tes pertama memastikan semua 1.201 materi tampil urut dan lagu ke-1.100 bisa dicari. Tes kedua memastikan `slide_count` sama dengan `slides().len()` untuk `\r\n`, `\r`, spasi Unicode, dan huruf non-ASCII.
- `cargo fmt --all --check` dan `cargo clippy` untuk `lentera-core`, `lentera-app` (dengan dan tanpa `snapshot`), dan `lentera-win32` (`--all-targets -D warnings`) bersih.
- Build rilis `lentera.exe` 12.792.832 byte (sama dengan 0.3.0). Uji alur UI di folder kosong: 24/24. `lentera-win32`: 9/9. Daftar Win32 lama juga kini menampilkan semua hasil; tampilan ini tidak dirilis.

Belum diuji: PC sasaran RAM 2–4 GB. Bila CPU-nya 4–6× lebih lambat per inti, satu ketikan di 5.000 lagu diperkirakan sekitar 25–40 ms ditambah waktu menggambar, dan di 600 lagu di bawah 5 ms; angka ini perkiraan, belum diukur. Juga belum diuji: macOS dan pustaka hasil impor EasyWorship asli.

## Rilis 0.4.0 — 22 November 2026

Berisi impor EasyWorship, perbaikan macet setelah dialog pilih berkas, dan pustaka tanpa batas 500 dari bagian-bagian di atas. Diuji di komputer pengembangan yang sama (Windows 11, dua monitor).

- Versi workspace 0.4.0 (`Cargo.lock`: 3 crate Lentera) dan `app.manifest` 0.4.0.0.
- `cargo test -p lentera-core --locked`: 68 lulus (66 dari impor EasyWorship dan 2 dari pustaka). `cargo fmt --all --check` dan `cargo clippy` untuk `lentera-core`, `lentera-app` (dengan dan tanpa `snapshot`), dan `lentera-win32` (`--all-targets -D warnings`) bersih. `THIRD-PARTY-NOTICES.txt` disusun ulang: 300 crate, tidak berubah.
- Build rilis `lentera.exe`: 12.891.136 byte (0.3.0: 12.792.832 byte). FileVersion / ProductVersion 0.4.0, FileDescription "Lentera".
- Uji alur UI build rilis di folder kosong: 25/25, versi 0.4.0. `lentera-win32` (profil `ci`): 9/9.
- **Lagu EasyWorship asli ke pustaka penuh.** Build rilis dengan folder data kosong; klik dikirim lewat `PostMessage`. **Impor → Lagu dari EasyWorship** dengan `Songs.DB` EasyWorship 2009 dari SSD, lalu `Songs.db` EasyWorship 7:
  - Konfirmasi pertama: 510 ditemukan, 509 baru, 1 sudah ada, 7 tanpa lirik. Kedua: 483 ditemukan, 91 baru, 392 sudah ada, 35 diberi nomor, 7 tanpa lirik. Sama dengan uji impor sebelumnya.
  - Pustaka menampilkan "602 materi" (600 lagu impor dan 2 contoh). Daftar digulir dengan roda mouse sampai bawah; materi terakhir, "Yesus pegang erat tanganku" (urutan ke-602, sama dengan `library.db`), tampil. Di 0.3.0 materi setelah urutan ke-500 tidak muncul di daftar.
  - Jendela tetap responsif. `library.db`: 602 materi, `PRAGMA integrity_check` = ok. Working set 70 MiB (puncak 84 MiB) setelah dua dialog berkas Windows, kedua impor, dan menggulir. Dialog berkas memuat komponen shell Windows, jadi angka ini tidak sebanding dengan pengukuran pustaka di atas.

Belum diuji: pembaruan otomatis 0.3.0 → 0.4.0 lewat GitHub Releases di instalasi asli (baru bisa setelah rilis diterbitkan), macOS (menunggu CI), dan PC sasaran dengan RAM 2–4 GB.

## Latar gambar — 22 November 2026

Belum dirilis. Satu gambar dipakai sebagai latar semua slide, dipilih dari galeri per profil. Latar per lagu atau ayat belum ada. Diuji di komputer pengembangan yang sama (Windows 11, dua monitor; monitor kedua tegak 1080×1920).

Cara kerja:

- Gambar disalin ke `profiles\<id profil>\backgrounds\<nama>.jpg` (JPEG kualitas 88), dengan thumbnail 192×108 di `backgrounds\thumbs`. Database profil hanya menyimpan nama berkas (`meta.background_image`); nama yang menunjuk ke luar folder latar diabaikan saat dibaca.
- Gambar diperkecil secukupnya untuk menutupi 1920×1080 dan tidak pernah diperbesar; sisi terpanjang paling besar 3840. Orientasi EXIF diterapkan, dan bagian transparan PNG diratakan di atas hitam. Berkas sumber paling besar 40 MB, dan memori dekode dibatasi 320 MB.
- Gambar yang isinya sama persis hanya disimpan sekali. Nama yang sudah dipakai diberi nomor "(2)", dan ekstensi gambar di akhir nama dibuang ("x.jpg.jpeg" menjadi "x.jpg").
- Gambar ditambahkan di thread terpisah. Selama itu status menampilkan "Menambahkan gambar latar… n dari N".
- Teks di atas gambar putih dengan garis tepi hitam 72% setebal 7% ukuran huruf (`stroke-style: outside`). Gambarnya digelapkan 35%.
- Crate `image` 0.25 (fitur `jpeg` dan `png`) sudah ikut di aplikasi lewat Slint. `Cargo.lock` tidak bertambah crate, dan `THIRD-PARTY-NOTICES.txt` yang disusun ulang tetap 300 crate, tanpa perubahan.

Verifikasi:

- `cargo test -p lentera-core --locked`: 78 lulus, termasuk 10 tes baru. Tes baru mencakup: foto besar diperkecil, gambar kecil atau tegak tidak diperbesar, PNG transparan, gambar ganda dan nama bentrok, pembersihan nama, penolakan nama di luar folder, pesan galat untuk berkas rusak dan format lain, thumbnail yang hilang dibuat ulang, salin dan hapus, serta penyimpanan nama latar di database profil.
- `cargo fmt --all --check` dan `cargo clippy` untuk `lentera-core`, `lentera-app` (dengan dan tanpa `snapshot`), dan `lentera-win32` (`--all-targets -D warnings`) bersih.
- Build rilis `lentera.exe`: 13.290.496 byte (0.4.0: 12.891.136 byte).
- Uji alur UI build rilis di folder kosong: 29/29. Empat pemeriksaan baru membuat PNG 1600×900, menambahkannya, memastikan galeri menampilkannya, lalu menghapusnya. Tangkapan galeri, slide, dan proyektor diperiksa. `lentera-win32` (profil `ci`): 9/9.
- **Gambar asli.** 24 berkas JPG, JPEG, dan JFIF dari folder ekspor, 3 KB sampai 5,5 MB, 318×159 sampai 8250×4641, termasuk gambar tegak. `background::add` dijalankan per berkas di build rilis, lewat program ukur sementara yang tidak di-commit:
  - Semua berhasil. Waktu tambah median 48 ms, terlama 201 ms (6000×3376, 5,5 MB).
  - Membuka salinan tersimpan (`load`) butuh 6–14 ms.
  - Salinan gambar yang tidak perlu diperkecil bisa sedikit lebih besar dari aslinya karena disimpan ulang dengan kualitas 88, misalnya 1600×900: 385 KB menjadi 441 KB.
- **Aplikasi.** Build `ci`, lalu build rilis, dengan folder data kosong; klik dikirim lewat `PostMessage`.
  - Galeri kosong → **Tambah gambar** → empat gambar dipilih sekaligus, termasuk `.jfif` dan gambar 3 KB. Hasilnya "4 gambar latar ditambahkan." dan empat thumbnail.
  - Setelah gambar diklik, slide, pratinjau, layar tayang, proyektor, dan kotak **Gambar** di **Latar layar** memakai gambar itu, dan status menampilkan "Latar: …". Di monitor tegak, proyektor memotong gambar 16:9 rata tengah.
  - Pada gambar yang hampir putih dan pada gambar ramai yang penuh tulisan, teks putih bergaris tepi tetap terbaca.
  - Hapus: **No** membiarkan gambar. **Yes** menghapus salinan dan thumbnail, sedangkan berkas aslinya tetap ada; status "Latar … dihapus.".
- **Memori.** Build rilis, jendela 1360×840, proyektor terbuka dan sedang tayang, 3 kali buka:
  - Dengan latar warna, working set 35,7 MiB (private 16,7 MiB). Dengan gambar 1920×1080 terpilih, 42,1 MiB (private 22,9 MiB). Selisih 6,4 MiB itu sesuai dengan satu gambar RGB 1920×1080 (5,9 MiB).
  - Menambah foto 6000×3376 lewat dialog berkas sempat mencapai puncak 139,6 MiB, lalu turun ke 81,6 MiB. Angka puncak ini termasuk komponen dialog berkas Windows dan dekode sementara foto (sekitar 58 MiB untuk pikselnya).

Belum diuji:

- PC sasaran dengan RAM 2–4 GB. Dekode foto besar butuh memori sementara sebesar ukuran pikselnya.
- Kecerahan dan keterbacaan di proyektor sebenarnya.
- macOS.
- PNG asli (baru PNG buatan tes) dan JPEG CMYK.

## Latar per materi — 22 November 2026

Belum dirilis. Setiap materi pustaka bisa memakai gambar latar sendiri. Materi tanpa gambar sendiri memakai latar umum (warna atau gambar, seperti di bagian "Latar gambar" di atas). Diuji di komputer pengembangan yang sama.

Cara kerja:

- `Item.background` berisi nama gambar di folder `backgrounds` profil, atau `None` untuk latar umum. Nilainya disimpan di kolom baru `items.background`, dan mengubahnya juga memperbarui `updated_at` materi. Nama yang menunjuk ke luar folder latar diabaikan saat dibaca.
- Skema profil naik ke versi 2. Profil versi 1 (Lentera 0.3.0–0.4.0) diperbarui saat dibuka dengan `ALTER TABLE items ADD COLUMN background TEXT` dalam satu transaksi, sebelum pustaka dibaca. Cadangan `library.db.bak` dibuat sesudahnya, jadi juga berskema 2. Lentera 0.4.0 menolak profil versi 2 dengan pesan "dibuat oleh Lentera versi yang lebih baru"; penolakan versi yang lebih baru sudah diuji di tes unit.
- Aplikasi menghitung dua latar terpisah:
  - latar materi terpilih, untuk slide di tengah, pratinjau, dan hasil editor;
  - latar materi yang tayang, untuk layar Tayang dan proyektor.
- Materi sementara (ayat Alkitab yang belum di pustaka) selalu memakai latar umum. Tombol latar menyimpannya ke pustaka dulu, seperti **Edit materi**.
- Hanya gambar yang sedang dipakai (latar umum, materi terpilih, materi tayang) yang disimpan di memori, jadi paling banyak tiga gambar. Gambar materi yang hilang atau rusak dilepas dari materi itu, dengan pesan.
- Menghapus gambar dari galeri melepasnya dari semua materi dan dari latar umum. Dialog konfirmasi menyebut keduanya dan jumlah materinya.
- Tombol latar berupa chip kecil di samping keterangan di atas judul: "Latar umum" atau "Latar: nama". Di lebar minimum 1024 px teksnya dipendekkan, sedangkan **Edit materi** kini tidak pernah dipotong.

Verifikasi:

- `cargo test -p lentera-core --locked`: 80 tes lulus, termasuk 2 tes baru:
  - latar per materi di `Library`: pasang, lepas, hitung pemakai, materi sementara, dan `library.json` lama;
  - simpan dan baca latar materi, nama di luar folder, serta pembaruan profil skema 1 ke 2 dengan isi tetap.
- `cargo fmt --all --check` dan `cargo clippy` untuk `lentera-core`, `lentera-app` (dengan dan tanpa `snapshot`), dan `lentera-win32` (`--all-targets -D warnings`) bersih.
- Build rilis `lentera.exe`: 13.324.288 byte (0.4.0: 12.891.136 byte; dengan latar umum saja: 13.290.496 byte).
- Uji alur UI build rilis di folder kosong: 31/31. Dua pemeriksaan baru, dan pemeriksaan hapus diperluas:
  - materi terpilih diberi gambar sendiri saat latar umum berupa warna;
  - materi itu ditayangkan, lalu dikembalikan ke latar umum;
  - menghapus gambar yang menjadi latar umum sekaligus latar materi melepas keduanya dan mengosongkan memori gambar.
- `lentera-win32` (profil `ci`): 9/9.
- **Aplikasi** (build `ci`, jendela 1360×840, folder data kosong, 2 gambar asli; klik lewat `PostMessage`):
  - Chip "Latar umum" membuka galeri **Latar materi** untuk lagu contoh. Setelah gambar diklik, slide dan pratinjau memakai gambar itu, layar Tayang yang kosong tetap memakai latar umum, status "Latar materi ini: …", dan tombol **Pakai latar umum** muncul.
  - Lagu ditayangkan, lalu ayat dipilih dan latar umum diganti gambar lain. Ayat memakai latar umum yang baru, sedangkan lagu yang tayang tetap memakai gambarnya sendiri di layar Tayang dan proyektor.
  - Setelah **Berikutnya** dua kali, tayangan pindah ke ayat dan latarnya ikut menjadi latar umum.
  - Setelah aplikasi dibuka ulang, lagu tetap "Latar: …".
  - Gambar yang menjadi latar umum dan latar lagu dihapus. Dialog menyebut keduanya; lagu kembali ke latar umum, latar umum kembali ke warna, dan berkasnya hilang dari folder.
  - Temuan saat uji, sudah diperbaiki:
    - chip awalnya melebar memenuhi baris;
    - keterangan galeri latar umum tiga baris dan mendorong gambar ke bawah, kini dua baris;
    - di 1024 px **Edit materi** terpotong.

Belum diuji:

- Memori saat latar umum, materi terpilih, dan materi tayang memakai tiga gambar berbeda. Perkiraannya sekitar 6 MiB per gambar; belum diukur.
- Membuka profil berskema 2 dengan Lentera 0.4.0 (kemudian diuji di bagian "Rilis 0.5.0").
- PC dengan RAM 2–4 GB, proyektor sebenarnya, dan macOS.

## Rilis 0.5.0 — 22 November 2026

Berisi latar umum berupa gambar dan latar per materi dari dua bagian di atas. Diuji di komputer pengembangan yang sama.

- Versi workspace 0.5.0 (`Cargo.lock`: 3 crate Lentera) dan `app.manifest` 0.5.0.0.
- `cargo test -p lentera-core --locked`: 80 lulus. `cargo fmt --all --check` dan `cargo clippy` untuk `lentera-core`, `lentera-app` (dengan dan tanpa `snapshot`), dan `lentera-win32` (`--all-targets -D warnings`) bersih. `THIRD-PARTY-NOTICES.txt` disusun ulang: 300 crate, tidak berubah.
- Build rilis `lentera.exe`: 13.324.288 byte (0.4.0: 12.891.136 byte). FileVersion / ProductVersion 0.5.0, FileDescription "Lentera".
- Uji alur UI build rilis di folder kosong: 31/31, versi 0.5.0. `lentera-win32` (profil `ci`): 9/9.
- **Profil 0.4.0 dibuka 0.5.0.** Salinan `lentera.exe` 0.4.0 dari instalasi (instalasinya tidak diubah) membuat profil di folder data uji lewat uji alurnya: 5 materi dan susunan 3 materi, skema 1. Build rilis 0.5.0 lalu membuka folder itu:
  - Profil terbuka dengan semua materi dan susunan ibadah, dan chip menunjukkan "Latar umum".
  - `library.db` dan `library.db.bak` sama-sama skema 2 dengan kolom `background`. Kelima materi tetap ada, dan `PRAGMA integrity_check` = ok.
  - Pembaruan ini diulang dari profil 0.4.0 baru dua kali lagi, masing-masing ditutup dengan cara berbeda, dan hasilnya sama.
  - Salinan 0.4.0 yang membuka profil hasil pembaruan menampilkan "Lentera tidak bisa dibuka … dibuat oleh Lentera versi yang lebih baru. Perbarui Lentera." Profilnya tidak berubah.
- **Menutup jendela.** 0.4.0 dan 0.5.0 ditutup lewat `SC_CLOSE` (seperti tombol X) dan `WM_CLOSE`, juga saat jendela diperkecil, setelah terbuka 70 detik, dan setelah pembaruan profil. Prosesnya keluar dalam 0,3 detik.
  - Satu kali, pada percobaan pertama, proses 0.5.0 tidak keluar setelah jendelanya hilang dan harus dihentikan paksa. Selama itu kunci folder data tetap dipegang.
  - Pesan tutup percobaan itu dikirim dari skrip yang berbeda. Kejadiannya tidak terulang dalam 12 percobaan berikutnya, termasuk urutan yang sama, jadi penyebabnya belum diketahui. Kode untuk menutup tidak berubah sejak 0.4.0.

Belum diuji:

- Pembaruan otomatis 0.4.0 → 0.5.0 lewat GitHub Releases di instalasi asli. Ini baru bisa diuji setelah rilis diterbitkan.
- macOS (menunggu CI).
- PC sasaran dengan RAM 2–4 GB.

## Desain baru layar operator — 23 November 2026

Bagian pertama dari desain baru (`design.figcraft`): bilah atas, kolom kiri, tengah, kolom kanan, dan bilah bawah layar operator. Editor dan pencarian Alkitab belum berubah. Diuji di komputer pengembangan yang sama, dengan dua monitor.

- `cargo test -p lentera-core --locked`: 80 lulus. `cargo fmt --all --check` dan `cargo clippy` untuk `lentera-core`, `lentera-app` (dengan dan tanpa `snapshot`), dan `lentera-win32` (`--all-targets -D warnings`) bersih. Tidak ada dependensi baru.
- Build rilis `lentera.exe`: 13.589.504 byte (0.5.0: 13.324.288 byte).
- Uji alur UI build rilis di folder kosong: 31/31. `lentera-win32` (profil `ci`): 9/9.
- Tangkapan layar build rilis dengan profil hasil uji alur, dibandingkan dengan desain:
  - **1440×900 dan 1360×840:**
    - bilah atas dengan kotak cari di tengah dan tombol proyektor ("Buka proyektor · Monitor 2", lalu hijau "Proyektor menyala");
    - progres susunan: materi sebelumnya bercentang, materi yang tayang bertanda **Tayang** dengan "Ayat · slide 1 dari 2";
    - tab Pustaka / Alkitab bersegmen dengan jumlah materi, dan tanda **Di susunan** / **+ Susunan** di pustaka;
    - label **Lirik** / **Ayat**, "materi ke-2 di susunan", dan **Edit lirik** / **Edit ayat**;
    - kolom kanan dengan Layar jemaat di atas, keterangan "Lirik · latar Biru malam", pratinjau kecil dengan "Sudah tayang." / "Belum terlihat jemaat…", dan Latar umum di bawah.
  - **1024×640:**
    - tab **Susunan / Pustaka / Alkitab**;
    - tombol Impor hanya ikon, dan tombol proyektor tanpa nama monitor;
    - dua kolom slide, dan tanpa latar umum di kolom kanan;
    - baris susunan yang tayang memakai keterangan merah "Tayang · slide 1/3" tanpa label;
    - judul pustaka tidak lagi terpotong oleh tanda "Di susunan", yang di kolom sempit hanya berupa centang.
  - **Menu proyektor:**
    - terbuka rata kanan di bawah tombol proyektor, di kedua lebar;
    - berisi kedua monitor dengan centang di monitor terpilih, latar umum, dan **Tutup proyektor**.
- Tombol naik, turun, dan lepas di susunan kini ada di dalam area klik baris, supaya baris tetap tersorot saat kursor pindah ke tombol.
  - Ini berdasarkan kode Slint 1.19: `TouchArea` induk tetap tersorot selama kursor ada di dalamnya, dan klik di tombol ditangani tombol itu.
  - Belum dicoba dengan mouse asli.
- **Tombol cepat**, dikirim sebagai pesan papan ketik ke jendela uji:
  - **2** langsung menayangkan slide 2.
  - Di kotak cari, **2** masuk ke kotak cari.
  - **Esc** di kotak cari hanya keluar dari kotak itu: proyektor tetap layar penuh, lalu **3** menayangkan slide 3.
  - Esc berikutnya keluar dari layar penuh.
  - Ctrl+K belum diuji, karena tombol pengubah tidak bisa dikirim lewat cara ini.
- Jendela ditutup lewat `SC_CLOSE` dan prosesnya keluar dalam 0,3 detik.

Belum diuji:

- Ctrl+K dengan papan ketik asli.
- Tombol naik, turun, dan lepas di susunan dengan mouse asli: sorotan tetap ada di atas tombol, dan kliknya tidak ikut memilih baris.
- Layar sentuh: tombol naik, turun, dan lepas di jendela sempit hanya muncul saat baris disorot.
- macOS (menunggu CI).

## Desain baru: editor di kolom tengah — 23 November 2026

Bagian kedua dari desain baru. Editor pindah ke kolom tengah, dan kolom kanan tetap menampilkan layar jemaat dan kontrol tayang saat mengedit. Diuji di komputer pengembangan yang sama, dengan dua monitor.

- `cargo test -p lentera-core --locked`: 80 lulus. `cargo fmt --all --check` dan `cargo clippy` untuk `lentera-core`, `lentera-app` (dengan dan tanpa `snapshot`), dan `lentera-win32` (`--all-targets -D warnings`) bersih.
- Build rilis `lentera.exe`: 13.577.216 byte.
- Uji alur UI build rilis di folder kosong: 31/31. `lentera-win32` (profil `ci`): 9/9.
- Tangkapan layar build rilis dengan profil hasil uji alur, dibandingkan dengan desain:
  - **1440×900**, lagu 3 slide yang sedang tayang:
    - bilah atas tetap sama (tombol proyektor hijau);
    - di atas editor ada **Kembali ke slide**, "Edit materi pustaka", **Tersimpan** bercentang hijau, dan **Hapus**;
    - formulir Judul, Jenis (**Lirik lagu** amber), dan Isi;
    - **Hasil slide** satu kolom bernomor, lalu **Tambah ke susunan**;
    - kolom kanan tetap menampilkan layar jemaat dan kontrol tayang.
  - **1024×640**, ayat 4 slide:
    - Jenis **Ayat Alkitab** biru;
    - tiga slide terlihat utuh, dengan keterangan "Gulir untuk 1 slide lagi".
  - **Tayang dari editor:** klik **Tayangkan** lalu PageDown saat editor terbuka. Layar jemaat pindah ke "Slide 2 dari 4", editor tetap terbuka, dan isinya tidak berubah.
- **Kejadian belum terjelaskan:**
  - Satu kali, setelah urutan uji di atas, ayat itu ikut masuk susunan ibadah ("… ditambahkan ke susunan ibadah"). Itu hanya terjadi lewat tombol **+ Susunan** atau **Tambah ke susunan**, dan tidak satu pun klik uji mengenai tombol itu.
  - Urutan yang sama diulang dua kali, sekali dari data uji baru, dan susunan tidak berubah.
  - Dugaan: gerakan mouse asli masuk di antara pesan klik uji, karena winit memakai posisi kursor terakhir untuk klik. Ini belum dipastikan.
- Jendela ditutup lewat `SC_CLOSE` dan prosesnya keluar dalam 0,3 detik.

Belum diuji:

- Mengetik di editor dengan papan ketik asli, termasuk tanda **Menyimpan…** yang berganti menjadi **Tersimpan** sekitar 1,5 detik kemudian.
- macOS (menunggu CI).

## Desain baru: Alkitab di kolom tengah — 23 November 2026

Bagian ketiga dari desain baru. Tab **Alkitab** membuka Alkitab di kolom tengah, kolom kiri berisi **Terakhir dibuka**, dan referensi bisa diketik di kotak cari. Diuji di komputer pengembangan yang sama, dengan dua monitor.

- `cargo test -p lentera-core --locked`: 81 lulus. Tes baru memeriksa **Terakhir dibuka**: referensi terbaru di atas, tanpa duplikat, dan paling banyak 8.
- `cargo fmt --all --check` dan `cargo clippy` untuk `lentera-core`, `lentera-app` (dengan dan tanpa `snapshot`), dan `lentera-win32` (`--all-targets -D warnings`) bersih. Tidak ada dependensi baru.
- Build rilis `lentera.exe`: 13.858.816 byte.
- Uji alur UI build rilis di folder kosong: 34/34. `lentera-win32` (profil `ci`): 9/9. Tiga pemeriksaan baru di uji alur:
  - tab Alkitab memindahkan kolom tengah ke Alkitab;
  - `yoh 3:16-18` di kotak cari memunculkan **Buka Yohanes 3:16-18**, lalu Enter membukanya di Alkitab dengan kotak cari kosong lagi;
  - ayat yang ditayangkan masuk **Terakhir dibuka**.
- Tangkapan layar build rilis dengan terjemahan uji kecil (36 ayat):
  - **1440×900:**
    - tab Alkitab: kotak referensi langsung siap diketik, "Belum ada ayat dipilih", dan bilah bawah "Terjemahan Uji siap · 36 ayat";
    - klik **Terakhir dibuka**: judul besar, keterangan "Terjemahan Uji · 5 ayat · 4 slide · ada di susunan", daftar pasal digulir ke ayat 16, dan **Hasil slide** di kanan;
    - klik ayat mengubah pilihan tanpa daftar melompat, dengan keterangan "belum di pustaka";
    - mengetik referensi menggulir daftar ke ayat yang diketik. Enter menayangkan dan menaruh referensi itu di atas **Terakhir dibuka**;
    - **Ke susunan** mengubah keterangan menjadi "ada di susunan";
    - **1 ayat/slide**: 5 slide, dengan catatan "Setiap ayat jadi satu slide.";
    - referensi yang tidak dikenal ("3:16-20x"): pesan merah di bawah kotak, dan hasil terakhir tetap tampil;
    - memilih materi susunan mengembalikan kolom tengah ke slide. Tab Alkitab lagi kembali ke ayat terakhir dan posisi gulirnya.
  - **1024×640:**
    - **Otomatis / 1 ayat/slide** pindah ke atas Hasil slide, dan tombolnya menjadi **Susunan**;
    - setelah ukuran jendela berubah, daftar ayat digulir ulang ke ayat terpilih;
    - `yoh 3.16` di kotak cari pindah ke tab Pustaka dengan baris **Buka Yohanes 3:16**, tanpa pesan "Tidak ada yang cocok".
- **Terjemahan lengkap:** KJV (domain publik, 31.102 ayat) diimpor dari `.ewb` ke folder data uji terpisah.
  - Alkitab kosong menampilkan **Impor Alkitab** di tengah. Formulir impor di kiri, dengan "Lengkapi impor di kolom kiri" di tengah.
  - `mzm 119.160` membuka Mazmur 119 (176 ayat) dan langsung menggulir ke ayat 160. Tombol **Pasal 118** dan **Pasal 120** tampil.
  - **Pasal 120** membuka Mazmur 120:1 di atas daftar.
  - Enter pada Mazmur 119:1 menayangkannya, dan **Terakhir dibuka** berisi "Mazmur 119:1 · 1 ayat".
- Log galat aplikasi uji kosong di semua sesi di atas, tanpa peringatan binding loop Slint.
- Diperbaiki setelah tangkapan layar:
  - label **Pratinjau** menutupi teks di kartu Hasil slide yang sempit;
  - hasil hilang sementara saat referensi yang sedang diketik belum dikenal;
  - pesan "Tidak ada yang cocok" tampil di bawah petunjuk referensi;
  - posisi gulir daftar ayat setelah ukuran jendela berubah.
- Folder data uji, salinan KJV, dan tangkapan layar dihapus setelah dipakai.

Belum diuji:

- Mengetik `:` dan Ctrl+K dengan papan ketik asli. Alat uji tidak bisa mengirim Shift, jadi referensi diuji dengan titik (`3.16`).
- Kelancaran gulir pasal panjang dengan roda mouse asli.
- Layar sentuh.
- macOS (menunggu CI).

## Desain baru: referensi ayat di layar proyektor — 23 November 2026

Bagian keempat dari desain baru. Di bawah ayat yang tayang, proyektor dan **Layar jemaat** menulis referensi ayat di slide itu, misalnya "Yohanes 3:16 (TB)". Teks ayat memakai Semibold. Lirik di desain rata tengah, sama seperti sebelumnya, jadi tidak berubah. Diuji di komputer pengembangan yang sama, dengan dua monitor; monitor kedua tegak (1080×1920).

- `cargo test -p lentera-core --locked`: 84 lulus. Tiga tes baru:
  - referensi per slide, termasuk rentang yang melewati pasal, pasal utuh, ayat gabungan, dan singkatan kitab di judul;
  - judul tanpa nomor ayat kecil (ayat TSV), judul yang bukan referensi, dan angka kecil di tengah baris;
  - `Library::slide` membawa jenis materi dan referensinya.
- `cargo fmt --all --check` dan `cargo clippy` untuk `lentera-core`, `lentera-app` (dengan dan tanpa `snapshot`), dan `lentera-win32` (`--all-targets -D warnings`) bersih. Tidak ada dependensi baru.
- Build rilis `lentera.exe`: 13.875.200 byte.
- Uji alur UI build rilis di folder kosong: 35/35. Pemeriksaan baru `projector_caption`: setelah "Yoh 3:16-20" ditayangkan, slide di proyektor bertanda ayat dan referensinya diawali "Yohanes 3:16" dan diakhiri "(UJI)". `lentera-win32` (profil `ci`): 9/9.
- Tangkapan layar build rilis dengan KJV (domain publik) di folder data uji terpisah:
  - **Monitor tegak, layar penuh:** "Yohanes 3:16 (KJV)" di bawah ayat. Ukuran referensi dihitung dari bidang 16:9 yang muat di layar, supaya tidak lebih besar dari ayatnya. Ini diperbaiki setelah tangkapan layar pertama.
  - **Proyektor berjendela 960×540, latar Biru malam:** slide 2 dari "Yohanes 3:16-18" bertuliskan "Yohanes 3:17 (KJV)" dengan warna biru muda, ayat dan referensi bersama-sama di tengah.
  - **Latar Terang:** referensi abu-abu gelap, terbaca.
  - **Gambar latar** (gradasi terang buatan untuk uji): referensi putih bergaris tepi gelap seperti teks ayat.
  - **Slide lirik:** tetap tebal, rata tengah, tanpa referensi.
  - **Layar jemaat** di kolom kanan menampilkan referensi yang sama, dalam ukuran kecil.
- Log galat aplikasi uji kosong. Folder data uji, salinan KJV, gambar uji, dan tangkapan layar dihapus setelah dipakai.

Belum diuji:

- Proyektor 16:9 yang sebenarnya dari jarak duduk jemaat (ukuran referensi 4% tinggi layar).
- Terjemahan Indonesia (TB) dan rentang yang melewati pasal di aplikasi; keduanya baru diuji lewat tes core.
- macOS (menunggu CI).

## Rilis 0.6.0 — 23 November 2026

Berisi desain baru dari empat bagian di atas: layar operator, editor di kolom tengah, Alkitab di kolom tengah, dan referensi ayat di layar proyektor. Diuji di komputer pengembangan yang sama.

- Versi workspace 0.6.0 (`Cargo.lock`: 3 crate Lentera) dan `app.manifest` 0.6.0.0.
- `cargo test -p lentera-core --locked`: 84 lulus. `cargo fmt --all --check` dan `cargo clippy` untuk `lentera-core`, `lentera-app` (dengan dan tanpa `snapshot`), dan `lentera-win32` (`--all-targets -D warnings`) bersih. `THIRD-PARTY-NOTICES.txt` disusun ulang: 300 crate, tidak berubah.
- Build rilis `lentera.exe`: 13.875.200 byte (0.5.0: 13.324.288 byte). FileVersion / ProductVersion 0.6.0, FileDescription "Lentera".
- Uji alur UI build rilis di folder kosong: 35/35, versi 0.6.0. `lentera-win32` (profil `ci`): 9/9, versi 0.6.0.
- **Format data.** Kode penyimpanan profil tidak berubah sejak v0.5.0. `alkitab.db` tidak mendapat tabel atau kolom baru; **Terakhir dibuka** hanya menambah baris `history` di tabel `meta`.
- **Data 0.4.0 dibuka 0.6.0.** Salinan `lentera.exe` 0.4.0 dari instalasi (instalasinya tidak diubah) membuat folder data uji lewat uji alurnya (25/25): satu profil skema 1 dengan 5 materi dan susunan 3 materi, dan `alkitab.db` berisi 36 ayat uji. Build rilis 0.6.0 lalu membuka folder itu:
  - Profil terbuka dengan kelima materi dan susunan ibadah.
  - Materi ayat lama "Yohanes 3:16-20 (UJI)" yang dibuat 0.4.0 ditayangkan, dan proyektor menulis "Yohanes 3:16-17 (UJI)" di bawah slide pertama.
  - Tab Alkitab memakai terjemahan dari 0.4.0. `yoh 3.17` lalu Enter menayangkan ayat itu, dan **Terakhir dibuka** berisi "Yohanes 3:17 · 1 ayat".
  - Jendela ditutup lewat `SC_CLOSE` saat proyektor menyala, dan prosesnya keluar.
  - Sesudahnya `library.db` berskema 2 dengan 5 materi dan 3 baris susunan, dan `alkitab.db` punya kunci `meta` `translation` dan `history`. `PRAGMA integrity_check` keduanya ok.
- Log galat aplikasi uji kosong. Folder data uji, salinan 0.4.0, dan tangkapan layar dihapus setelah dipakai.

Belum diuji:

- Membuka data 0.6.0 dengan 0.5.0. Rilis 0.5.0 masih draf, jadi belum ada build 0.5.0 di komputer ini. Dari kode, tidak ada perubahan format.
- Pembaruan otomatis 0.5.0 → 0.6.0 lewat GitHub Releases di instalasi asli. Ini baru bisa diuji setelah kedua rilis diterbitkan.
- Mengetik dengan papan ketik asli (`:` dan Ctrl+K), gulir dengan roda mouse, dan proyektor 16:9 yang sebenarnya.
- macOS (menunggu CI) dan PC sasaran dengan RAM 2–4 GB.

## Login dan sinkron di aplikasi — 24 November 2026

Aplikasi Slint kini bisa memakai server di `server/`. Build rilis belum mengaktifkannya karena server belum di-deploy.

Diuji di komputer pengembangan yang sama dengan:

- server lokal (`lentera-server.exe` dari `server/`) dan PostgreSQL 18 di cluster sementara port 54331;
- dua folder data uji terpisah, A dan B, yang masuk ke akun uji yang sama.

### Tes otomatis

- `cargo test -p lentera-core --locked`: 96 lulus. Dua belas tes baru menguji sinkron dengan server tiruan:
  - profil lokal terkirim dan diunduh perangkat lain;
  - materi, tanda hapus, dan susunan berpindah antarperangkat;
  - perubahan terbaru menang;
  - susunan diterapkan setelah halaman terakhir;
  - suntingan saat permintaan berjalan tetap disimpan dan dikirim berikutnya;
  - profil yang sudah sama hanya butuh daftar profil;
  - offline dan sesi berakhir menghentikan putaran;
  - server yang dipulihkan dari cadangan menerima semuanya lagi;
  - profil yang dihapus dihapus di server dan tidak diunduh lagi;
  - ganti nama berpindah, dan nama yang bentrok diberi nomor;
  - profil yang dihapus pemiliknya atau milik akun lain dibiarkan dan terus dilaporkan;
  - `akun.json` disimpan, dibaca, dan dihapus.
- Uji integrasi dengan server sungguhan (`tests/server.rs`, fitur `http`, `LENTERA_TEST_SERVER` / `LENTERA_TEST_TOKEN`): 2/2. Yang diuji:
  - dua perangkat berbagi profil lewat server;
  - kode salah dan token rusak mendapat pesan yang jelas.
- `cargo fmt --all --check` bersih. `cargo clippy --all-targets -- -D warnings` bersih untuk:
  - `lentera-core`, dengan dan tanpa `http`;
  - `lentera-app`, dengan dan tanpa `snapshot`;
  - `lentera-win32`.
- Dependensi baru: `keyring` 3.6.3, ditambah `byteorder`, `windows-sys` 0.60.2, `windows-targets` 0.53.5, dan `windows_x86_64_msvc` 0.53.1. `THIRD-PARTY-NOTICES.txt` disusun ulang: 305 crate.
- Build rilis `lentera.exe`: 14.218.752 byte (0.6.0: 13.875.200 byte).
- Uji alur UI build rilis di folder kosong tanpa `--server`: 35/35. Tidak ada jendela masuk, dan `akun.json` tidak dibuat.

### Uji manual dengan build rilis dan `--server`

- **Masuk di folder kosong A:**
  - Email, lalu kode, dengan hitungan mundur **Kirim ulang**.
  - Akun yang belum punya profil mendapat Profil utama, yang lalu terkirim ke akun.
- **Masuk di folder kosong B:** setelah "Menyiapkan profil", B membuka profil dengan id yang sama. Tidak ada Profil utama contoh ganda.
- **Antarperangkat:**
  - Urutan susunan yang diubah di A muncul di B, dan pilihan di B tetap pada materi yang sama.
  - Warna latar dan materi baru dari B muncul di A.
- **Membuka lagi** memakai token tersimpan, tanpa jendela masuk. **Sinkron sekarang** berjalan.
- **Server tidak terjangkau** (`--server http://127.0.0.1:9`) di folder yang sudah berisi profil:
  - Jendela masuk menampilkan pesan dan **Buka tanpa masuk untuk sementara**.
  - Lentera terbuka dengan status **Belum masuk**.
  - **Masuk** dari menu akun membuka jendela masuk, dan **Batal** menutupnya.
- **Sesi berakhir** (sesi akun dihapus di database): status **Masuk lagi**. Jendela masuk sudah berisi email akun, dan masuk lagi berhasil.
- **Profil dihapus:**
  - Profil "remaja" dibuat di A dan muncul di B.
  - Profil itu dihapus di B. `akun.json` di B mencatatnya, dan server menjawab `DELETE` dengan `204`.
  - A menerima `410` dan menunjukkan **Perlu perhatian** di setiap putaran. Setelah "remaja" dihapus juga di A, statusnya kembali **Tersinkron**.
- **Keluar dari akun:**
  - Setelah konfirmasi, proses keluar. `akun.json` dan kredensialnya terhapus, dan server menjawab logout dengan `204`.
  - Saat dibuka lagi, jendela masuk muncul.

### Diperbaiki selama pengujian

- Baris menu akun tidak menerima klik karena dibuat dengan `if` di dalam `PopupWindow`. Sekarang baris itu memakai `visible`.
- Keterangan profil yang dihapus pemiliknya hanya muncul di satu putaran. Sekarang muncul di setiap putaran sampai profilnya dihapus.

Folder data uji, database PostgreSQL sementara, log server, token uji, kredensial uji, dan tangkapan layar dihapus setelah dipakai.

### Belum diuji

- Server di VPS di belakang Caddy, dan pengiriman kode lewat Resend.
- Build rilis dengan `LENTERA_SERVER` terisi, dan pembaruan dari 0.6.0 ke versi dengan login di instalasi asli.
- macOS (Keychain). CI hanya membangun dan menjalankan uji alur tanpa server.
- Dua komputer fisik yang berbeda, dan profil dengan ribuan materi lewat HTTP.
- Mengetik dengan papan ketik asli di jendela masuk. Uji ini memakai pesan keyboard tiruan.

## Perbaikan NUL dari EasyWorship dan kotak pesan tersembunyi — 24 November 2026

Dua bug ditemukan saat lagu EasyWorship pengguna dikirim ke server production. Lagu dikirim lewat build rilis dengan `--server`, ke profil "EasyWorship" berisi 569 lagu.

**1. Karakter NUL menghentikan sinkron.**

- **Gejala:** profil tertaut ke akun, tetapi tidak ada satu lagu pun yang terkirim.
  - 7 lagu EasyWorship 7 berisi `\0` di ujung baris atau slide.
  - Server menolak seluruh kiriman (`422`) dengan pesan keliru "Isi materi paling besar 1 MB".
- **Perbaikan:**
  - pembaca RTF EasyWorship membuang karakter kontrol;
  - `Library::add` dan `Library::update` memakai `clean_text`;
  - `Store` membersihkan materi lama saat profil dibuka, dengan waktu ubah diperbarui (cadangan `.db.bak` tetap berisi data asli);
  - `dirty_items` membersihkan materi sebelum dikirim;
  - server memberi pesan "karakter yang tidak sah" yang terpisah dari pesan ukuran.
- **Tes baru:**
  - `\0`, `\'00`, dan `\u0` di RTF;
  - `clean_text`, `add`, `update`, dan `clean_items`;
  - profil 0.6 berisi NUL dibersihkan saat dibuka;
  - sinkron profil berisi NUL yang belum dibuka. Server palsu di tes kini menolak NUL seperti server sungguhan.
  - Kasus NUL di judul dan isi di tes server (berjalan di CI dengan PostgreSQL).
- **Database EasyWorship asli** (salinan, hanya dibaca):
  - EW7: 483 lagu dan 7 kosong;
  - EW2009: 510 lagu dan 7 kosong;
  - 0 lagu berisi karakter kontrol;
  - jumlah lagu yang diimpor sama dengan sebelum perbaikan.

**2. Kotak konfirmasi "Keluar dari akun" tidak tampil.**

- **Gejala:** setelah **Keluar dari akun** diklik, jendela Lentera terkunci.
  - Kotak pesan `#32770` sudah dibuat tetapi `IsWindowVisible` bernilai false.
  - **Penyebab:** Windows baru menampilkan `MessageBox` saat antrean pesan kosong. Kotak itu dibuka di callback, tepat setelah menu akun (`PopupWindow`) ditutup. Selama callback berjalan, winit terus mengulang permintaan gambar ulang, jadi antrean tidak pernah kosong. Penyebab yang sama sudah dicatat di `pick_file_then`.
- **Perbaikan:** `dialog()` memakai `DialogGuard` (`crates/lentera-app/src/dialog_guard.rs`).
  - Selama kotak pesan terbuka, thread lain memunculkan kotak dialog berjudul sama yang masih tersembunyi.
  - Thread itu hanya memakai fungsi yang tidak mengirim pesan ke thread UI: `EnumThreadWindows`, `GetClassNameW`, `InternalGetWindowText`, dan `ShowWindowAsync`.
- **Uji dengan build rilis:**
  - folder uji "masuk" ke server yang tidak terjangkau (`http://127.0.0.1:9`), dengan token palsu di Credential Manager;
  - klik dikirim lewat `PostMessage`.
- **Build 0.6 lama:** kotak "Keluar dari akun" tetap tersembunyi selama 6 detik, dan jendela utama dinonaktifkan.
- **Build baru:**
  - kotak tampil berisi "Keluar dari uji@contoh.test?";
  - setelah Ya, proses keluar dalam ±1 detik;
  - `akun.json` dan kredensial uji terhapus.
- **Pengecekan lain:**
  - `cargo test --workspace`: 100 tes core lulus. Tes integrasi dengan server sungguhan (`tests/server.rs`) dilewati, karena `LENTERA_TEST_SERVER` tidak diisi;
  - clippy `-D warnings` dan `cargo fmt --check` bersih;
  - uji alur UI build rilis 35/35;
  - `go vet` bersih dan `go test ./...` lulus. Tes PostgreSQL dilewati di komputer ini.

Folder data uji, token palsu, salinan database EasyWorship, dan tangkapan layar dihapus setelah dipakai.

## Berkas deploy server — 24 November 2026

Berkas untuk menjalankan server di VPS: image Docker, compose production, `deploy.sh`, `cadangan.sh`, dan contoh situs Caddy (`server/deploy/`). Server belum di-deploy.

- **Server:**
  - `gofmt -l` dan `go vet ./...` bersih.
  - `go test -count=1 ./...` lulus. Tes yang butuh PostgreSQL dilewati di komputer ini; CI menjalankannya.
  - Dua tes baru memeriksa `lentera-server health`: alamat `0.0.0.0` / `:8310` / `[::]` diarahkan ke loopback, API sehat menghasilkan sukses, `503` dan API mati menghasilkan galat.
- **Build Linux statis** (`CGO_ENABLED=0 GOOS=linux`): 12.128.418 byte.
- **Compose:**
  - `docker compose config` dengan `.env` uji: valid, dan nilai `MAIL_FROM` yang berspasi terbaca utuh.
  - Tanpa `.env`, compose berhenti dengan pesan "isi … di .env".
  - Layanan `migrate` hanya muncul dengan profil `migrasi`.
- `sh -n` untuk `deploy.sh` dan `cadangan.sh`: sintaks valid.

Belum diuji di komputer ini, karena daemon Docker Desktop tidak berjalan:

- build image;
- menjalankan `deploy.sh`.

Keduanya dijalankan job CI baru **Image Docker dan alur deploy** di runner Linux:

- dua kali deploy;
- health dari host;
- `401` tanpa token;
- status container `healthy`;
- cadangan sebelum migrasi kedua;
- isi cadangan terbaca `pg_restore`.

Belum diuji sama sekali:

- Caddy dan HTTPS di VPS;
- email lewat Resend;
- kembali ke versi sebelumnya saat API baru tidak sehat.

## Rilis 0.7.0 — 25 November 2026

Berisi login dan sinkron, serta perbaikan NUL dari EasyWorship dan kotak pesan tersembunyi (bagian 24 November di atas). Diuji di komputer pengembangan yang sama.

- Versi workspace 0.7.0 (`Cargo.lock`: 3 crate Lentera) dan `app.manifest` 0.7.0.0.
- `cargo fmt --all --check` bersih. `cargo clippy --all-targets -- -D warnings` bersih untuk `lentera-core` (dengan dan tanpa fitur `http`), `lentera-app` (dengan dan tanpa `snapshot`), dan `lentera-win32`.
- `cargo test --locked`: 100 tes `lentera-core` lulus. Dua tes di `tests/server.rs` langsung selesai karena `LENTERA_TEST_SERVER` tidak diisi.
- `THIRD-PARTY-NOTICES.txt` disusun ulang: 305 crate, tidak berubah dari `main`. Dibanding 0.6.0 ada 5 crate baru, semuanya dari `keyring`: `keyring` 3.6.3, `byteorder` 1.5.0, `windows-sys` 0.60.2, `windows-targets` 0.53.5, dan `windows_x86_64_msvc` 0.53.1.
- Build rilis `lentera.exe` dengan `LENTERA_SERVER` berisi alamat server production: 14.223.360 byte (0.6.0: 13.875.200 byte). FileVersion / ProductVersion 0.7.0, FileDescription "Lentera".
- Uji alur UI build rilis itu di folder kosong: 35/35, versi 0.7.0. Uji alur tidak memakai server bawaan dan tidak membuat `akun.json`, jadi langkah yang sama di `rilis.yml` tidak tertahan layar masuk.
- **Data 0.6.0 dibuka 0.7.0.** Salinan `lentera.exe` 0.6.0 dari instalasi (instalasinya tidak diubah) membuat folder data uji lewat uji alurnya (35/35). Satu lirik lalu diberi karakter NUL, seperti lagu dari EasyWorship 7.
  - Dengan server bawaan, build 0.7.0 menampilkan **Masuk ke Lentera** lebih dulu. Jendela itu ditutup tanpa mengirim kode, dan Lentera keluar.
  - Dengan `--server` ke alamat lokal yang menolak koneksi, **Kirim kode masuk** menampilkan "Server Lentera tidak terjangkau" dan tombol **Buka tanpa masuk untuk sementara**. Tombol itu membuka profil "Ibadah Umum" dengan 5 materi dan susunan 3 materi, dan tombol akun menunjukkan "Belum masuk".
  - Sesudah ditutup, `library.db` tetap skema 2 dengan 5 materi dan 3 baris susunan, tanpa NUL. `library.db.bak` masih berisi NUL itu. `PRAGMA integrity_check` keduanya ok.
- **Profil 0.7.0 dibuka 0.6.0.** Profil yang sama diberi tabel `synced` (SQL yang sama dengan `sync/db.rs`) dan kunci `meta` sinkron, seperti profil yang sudah masuk akun. Salinan 0.6.0 membukanya dengan kelima materi dan susunan ibadah. Setelah ditutup, tabel `synced` (5 baris) dan kunci sinkron masih ada, dan `integrity_check` ok.
- `rilis.yml` mendapat langkah **Alamat server terisi**: rilis berhenti bila variabel repositori `LENTERA_SERVER` kosong atau bukan alamat `https`.
- Log galat aplikasi uji kosong. Folder data uji, salinan 0.6.0, dan tangkapan layar dihapus setelah dipakai.

Belum diuji:

- Masuk dengan build ini ke server production dan mengunduh profil akun di komputer kedua.
- Langkah **Alamat server terisi**, yang baru berjalan saat tag di-push.
- Pembaruan otomatis 0.6.0 → 0.7.0 lewat GitHub Releases di instalasi asli. Ini baru bisa diuji setelah rilis diterbitkan.
- macOS (menunggu CI) dan PC sasaran dengan RAM 2–4 GB.

## Latar video — 25 November 2026

Video MP4, M4V, MOV, dan WMV sebagai latar umum atau latar per materi, diputar dengan Media Foundation (`crates/lentera-app/src/video.rs`). Diuji di komputer pengembangan: Intel Core i5-13500 (20 inti logis), NVIDIA GeForce RTX 4060 Ti, RAM 32 GB, Windows 11.

- `cargo fmt --all --check` bersih. `cargo clippy --all-targets -- -D warnings` bersih untuk `lentera-core` (dengan dan tanpa `http`) dan `lentera-app`.
- `cargo test --locked`: 105 tes `lentera-core` lulus, termasuk 5 tes baru untuk video di `background.rs`: video disalin apa adanya bersama gambar diamnya; video yang sama tidak disimpan dua kali dan namanya tidak bentrok dengan gambar; format lain (AVI) dan video tanpa gambar diam ditolak tanpa meninggalkan berkas; gambar diam yang hilang dilaporkan dan bisa dibuat lagi; menyalin dan menghapus video. Tes `lentera-app` untuk ukuran frame yang diperkecil lulus.
- `clippy` inti untuk `aarch64-apple-darwin` tidak bisa dijalankan di komputer ini (`libsqlite3-sys` butuh compiler C macOS). Jalur macOS hanya dicek CI.
- `THIRD-PARTY-NOTICES.txt` disusun ulang: tetap 305 crate dan tidak berubah, karena crate `windows` 0.62.2 sudah ikut lewat dependensi lain.
- Build rilis `lentera.exe` tanpa `LENTERA_SERVER`: 14.262.784 byte (0.7.0 dengan alamat server: 14.223.360 byte).

**Video sungguhan** (`LENTERA_TEST_VIDEO=<berkas>;<berkas> cargo test -p lentera-app real_video -- --ignored --nocapture`):

- Video uji 1080p H.264, 4K H.264, 720p MOV, WMV, dan 1080p HEVC: gambar diam dan frame terbaca. Video 4K keluar sebagai 1920×1080. Build rilis membuat gambar diam dalam 200–570 ms dan memutar 1080p sekitar 29 fps.
- Berkas MP4 rusak (12 byte) ditolak dengan pesan "video tidak bisa dibuka, mungkin rusak atau formatnya belum didukung Windows". Batas 500 MB belum diuji dengan berkas sungguhan.

**Uji alur UI** dengan `LENTERA_SMOKE_VIDEO=<berkas video>` (langkah video dilewati bila kosong):

- 40/40 lulus dengan video uji 1080p, video 4K, dan video Natal 1080p asli. Tanpa video 35/35, sama seperti sebelumnya.
- Lima pemeriksaan baru: video masuk galeri dan dipakai sebagai latar umum; proyektor menerima minimal 15 frame; pindah slide tidak memulai ulang video; blackout menghentikannya; video yang sedang diputar bisa dihapus (pemutar dilepas dulu, karena Windows tidak bisa menghapus berkas yang terbuka).
- Dengan fitur `snapshot`, uji alur menyimpan `ui-smoke-video-galeri.png` dan `ui-smoke-video-proyektor.png`. Dilihat langsung: galeri menampilkan tanda **Video**, dan proyektor menampilkan video Natal bergerak dengan lirik bergaris tepi di atasnya, warna benar.
- `LENTERA_SMOKE_HOLD=<detik>` menahan uji alur selama video diputar, untuk mengukur RAM dan CPU.

**RAM dan CPU** saat video diputar, diukur tiap detik selama 14 detik dengan `LENTERA_SMOKE_HOLD=20` pada build rilis. CPU dalam persen satu inti.

| Video | Decode | CPU median / maks | Working set median | Private maks |
| --- | --- | --- | --- | --- |
| Tanpa video (uji alur biasa) | — | 5% / 17% | 37 MiB (puncak 40) | 18 MiB |
| Uji 1080p H.264 | GPU | 26% / 37% | 192 MiB | 264 MiB |
| Natal 1080p H.264 | GPU | 31% / 42% | 201 MiB | 275 MiB |
| Uji 4K H.264 | GPU | 23% / 42% | 326 MiB | 536 MiB |
| Uji 1080p H.264 | CPU | 91% / 129% | 311 MiB | 332 MiB |
| Uji 4K H.264 | CPU | 262% / 384% | 846 MiB | 831 MiB |

- Angka decode GPU sejalan dengan prototipe (`prototypes/slint-spike/HASIL.md`: 164 MiB dengan video 1080p). Tambahan sekitar 150 MiB untuk 1080p berasal dari Media Foundation, Direct3D 11, dan permukaan decoder.
- Baris CPU diukur dengan sakelar sementara yang melewati GPU; sakelar itu tidak ada di kode. Jalur ini hanya dipakai bila GPU tidak bisa decode.
- Membatasi decoder CPU menjadi 4 thread (`CODECAPI_AVDecNumWorkerThreads`) dicoba dan tidak menurunkan memori (1080p 305 MiB, 4K 841 MiB), jadi tidak dipakai.
- Karena itu panduan menyarankan video 1080p. Video 4K tetap diputar, tetapi butuh lebih banyak memori, apalagi tanpa decode GPU.

Belum diuji:

- PC sasaran yang lemah, dengan GPU terintegrasi lama dan RAM 2–4 GB.
- Proyektor sungguhan dan dua monitor dengan video.
- Pemutaran berjam-jam (kebocoran memori jangka panjang).
- macOS, yang hanya menampilkan gambar diam (menunggu CI).

## Rilis 0.8.0 — 25 November 2026

Berisi latar video (bagian di atas). Diuji di komputer pengembangan yang sama.

- Versi workspace 0.8.0 (`Cargo.lock`: 3 crate Lentera) dan `app.manifest` 0.8.0.0.
- `cargo fmt --all --check` bersih. `cargo clippy --all-targets --locked -- -D warnings` bersih untuk `lentera-core` (dengan dan tanpa `http`), `lentera-app` (dengan dan tanpa `snapshot`), dan `lentera-win32`.
- `cargo test --locked`: 105 tes `lentera-core` dan tes `lentera-app` lulus. Dua tes di `tests/server.rs` langsung selesai karena `LENTERA_TEST_SERVER` tidak diisi.
- `THIRD-PARTY-NOTICES.txt` disusun ulang: 305 crate, tidak berubah dari 0.7.0.
- Build rilis `lentera.exe` tanpa `LENTERA_SERVER`: 14.262.784 byte. FileVersion / ProductVersion 0.8.0, FileDescription "Lentera".
- Uji alur UI build rilis itu di folder kosong: 35/35 tanpa video dan 40/40 dengan video Natal 1080p, versi 0.8.0.
- Catatan rilis dari `CHANGELOG.md` terbaca dengan perintah `awk` yang sama dengan `rilis.yml` (18 baris, bagian `## 0.8.0`).
- CI PR #29 (Inti Lentera #61) lulus di Windows dan macOS.

Belum diuji:

- Profil yang memakai video dibuka lagi oleh 0.7.0. Perilakunya (video tidak tampil, materi kembali ke latar umum atau warna) dibaca dari kode 0.7.0, tidak dijalankan.
- Pembaruan otomatis 0.7.0 → 0.8.0 lewat GitHub Releases, setelah rilis diterbitkan.
- PC gereja dan proyektor sungguhan dengan video.

## Video latar MPG dan AVI — 26 November 2026

Belum dirilis. Latar video kini menerima `.mpg`, `.mpeg`, dan `.avi` selain MP4, M4V, MOV, dan WMV. Diuji di komputer pengembangan yang sama dengan video latar asli EasyWorship 2009 dari `Lentera-Export\backgrounds\originals\videos` (hanya dibaca).

- `cargo fmt --all --check` bersih. `cargo clippy --all-targets --locked -- -D warnings` bersih untuk `lentera-core` (dengan dan tanpa `http`) dan `lentera-app`. `cargo test --locked`: 105 tes `lentera-core` lulus. Tes penolakan kini memakai `.mkv` dan memeriksa bahwa `Lama.MPG` dan `b.avi` dikenali sebagai video, sedangkan nama latar `x.AVI` (huruf besar) tetap tidak sah.
- Membuka dengan Media Foundation (`LENTERA_TEST_VIDEO`, tes `real_video` yang diabaikan):

  | Format | Bisa dibuka | Ukuran frame |
  |---|---:|---|
  | MPG | 33 dari 52 | 320×240 |
  | AVI | 7 dari 8 | 384×288 – 512×336 |
  | WMV (contoh) | 1 dari 1 | 640×480 |

  Video yang gagal mendapat pesan "video tidak bisa dibuka, mungkin rusak atau formatnya belum didukung Windows" dan tidak ditambahkan.
- Uji alur UI build rilis dengan `snapshot`: 40/40 dengan `002_JumpBack.mpg`, 40/40 dengan `10.avi`. Tangkapan proyektor menampilkan video MPG bergerak dengan lirik di atasnya.

Belum diuji: CPU dan RAM untuk MPG/AVI (resolusinya jauh di bawah 1080p), dan apakah 19 MPG yang gagal bisa dibuka setelah memasang codec tambahan.

## Susunan tersimpan — 26 November 2026

Belum dirilis. Selain Susunan utama, profil bisa menyimpan susunan ibadah bernama. Susunan yang dipakai dipilih per komputer, dan susunan tersimpan ikut disinkron lewat field `services` dan migrasi server `00002_services`. Diuji di komputer pengembangan yang sama.

- `cargo fmt --all --check` bersih. `cargo clippy --all-targets --locked -- -D warnings` bersih untuk `lentera-core` (dengan dan tanpa `http`) dan `lentera-app`. `cargo test --locked -p lentera-core --features http`: 112 tes lulus. Tes baru:
  - `library.rs`: tiap susunan punya urutan sendiri; nama dirapikan, paling banyak 40 karakter, dan tidak boleh kembar tanpa membedakan huruf besar/kecil, termasuk dengan "Susunan utama"; menghapus materi melepasnya dari semua susunan; validasi menolak ID susunan ganda dan susunan aktif yang tidak ada.
  - `store.rs`: susunan tersimpan dan susunan yang dipakai tersimpan dan terbaca lagi; memilih susunan hanya mengubah waktu pakai, sedangkan mengubah isi atau nama mengubah waktu ubah; susunan yang dihapus menjadi tanda hapus; profil tanpa tabel `services` / `service_items` mendapat tabel itu tanpa menaikkan versi skema (tetap 2).
  - Sinkron dengan server palsu: susunan tersimpan pindah antarkomputer sementara susunan yang dipakai tetap per komputer; ganti nama, hapus, dan materi yang dihapus ikut; versi terbaru menang; pada unduhan berhalaman susunan diterapkan setelah halaman terakhir. Dengan server lama yang tidak mengirim `services`, materi dan Susunan utama tetap tersinkron, susunan tersimpan menunggu tanpa dikirim berulang, lalu ikut setelah server diperbarui.
- Server: `gofmt` dan `go vet` bersih; semua tes `go test ./...` lulus di klaster PostgreSQL 18 sementara di port terpisah. Tes baru: susunan tersimpan pindah seperti materi (nama dirapikan, tanda hapus, kiriman lama kalah dan mendapat versi server, waktu masa depan dikoreksi, `services` selalu daftar dan tidak pernah `null`); susunan tiba bersama halamannya; kiriman tidak sah ditolak (ID, nama kosong atau lebih dari 40 karakter, karakter kontrol, materi tak dikenal, lebih dari 1.000 materi, ID ganda, lebih dari 100 per permintaan) tanpa mengubah profil. Permintaan yang ditolak kini dibatalkan seluruhnya. Migrasi `00002_services` diuji naik, turun, lalu naik lagi.
- Uji ujung-ke-ujung `crates/lentera-core/tests/server.rs` dengan server lokal (`APP_ENV=local`) dan basis data sementara: dua perangkat berbagi materi, Susunan utama, dan susunan tersimpan lewat server sungguhan; lulus.
- Uji alur UI build rilis dengan `snapshot`: 41/41 tanpa video. Enam pemeriksaan baru: duplikat Susunan utama tanpa mengubah layar jemaat; salinannya tersimpan dan bisa diubah tanpa mengubah Susunan utama; nama kembar ditolak; susunan baru kosong; kembali ke Susunan utama; ganti nama lalu hapus. Tangkapan `ui-smoke-susunan-menu.png` dan `ui-smoke-susunan-nama.png` dilihat langsung: menu susunan di jendela sempit dan kotak nama dengan pesan nama kembar. Di jendela lebar, judul susunan tampil sebagai "Susunan utama ▾".

Belum diuji:

- Klik mouse sungguhan pada baris menu susunan. Uji alur memanggil fungsinya langsung, dan baris menu memakai `ListView` di dalam `PopupWindow`.
- Sinkron dengan server produksi, yang butuh deploy migrasi `00002_services` lebih dulu.
- macOS (menunggu CI).

## Latar di akun — 28 November 2026

Belum dirilis. Gambar dan video latar ikut disinkron. Catatan galeri dikirim lewat field `backgrounds`, latar materi dan latar umum lewat `background` / `background_image`, dan berkasnya lewat `/v1/blobs` serta `/v1/profiles/{id}/backgrounds/{sha256}` (migrasi server `00003_backgrounds`). Diuji di komputer pengembangan yang sama.

- `cargo fmt --all --check` bersih. `cargo clippy --all-targets --locked -- -D warnings` bersih untuk `lentera-core` (dengan dan tanpa `http`), `lentera-app` (dengan dan tanpa `snapshot`), dan `lentera-win32`.
- `cargo test --locked -p lentera-core --all-features --lib`: 123 tes lulus. Sebelas tes baru di `src/sync/tests/backgrounds.rs` memakai server palsu yang menyimpan potongan unggahan:
  - latar materi, latar umum, gambar, dan video tiga potongan pindah dari A ke B;
  - latar yang dihapus hilang di komputer lain;
  - berkas yang diganti terkirim, dan versi lamanya diganti;
  - nama sama dengan isi berbeda mendapat "Natal (2).jpg", termasuk dengan ukuran sama, dan latar umum di B ikut nama baru;
  - berkas sama yang ditambahkan di dua komputer menjadi satu latar dan tidak diunggah dua kali;
  - nama yang baru dipakai komputer lain (`409 background_name_taken`) diberi nomor;
  - berkas yang hilang di server (`422 blob_missing`) diunggah lagi sebelum catatannya;
  - latar yang dipilih saat server belum menyimpan latar ikut terkirim setelah server diperbarui;
  - berkas lokal dengan nama unduhan yang tertunda tidak tertimpa;
  - video dengan nama dan ukuran sama dibandingkan setelah dihitung;
  - unggahan dan unduhan yang terputus berlanjut dari potongan berikutnya, tanpa berkas sementara yang tertinggal.
- Server: `gofmt` dan `go vet` bersih; `go test ./...` lulus di klaster PostgreSQL 18 sementara, termasuk paket baru `internal/storage`. Tes baru:
  - unggahan per potongan, melanjutkan, dan membuka berkas;
  - pemeriksaan isi (awal JPEG atau video, SHA-256 di potongan terakhir);
  - kuota akun dan ruang disk minimum;
  - pembersihan berkas yang tidak dipakai;
  - galeri butuh berkasnya dan pindah antarperangkat;
  - aturan nama sama;
  - semantik `Ref` (field tidak ada, `null`, nama) untuk materi dan latar umum;
  - penolakan kiriman tidak sah;
  - unduhan lewat HTTP dengan `Range`;
  - pengaturan `STORAGE_DIR`, `BACKGROUND_QUOTA_GB`, dan `STORAGE_MIN_FREE_GB`.

  Migrasi `00003_backgrounds` diuji naik, turun, lalu naik lagi di basis data kosong.
- Uji ujung-ke-ujung `crates/lentera-core/tests/server.rs` dengan server lokal (`APP_ENV=local`, `STORAGE_DIR` sementara) dan basis data sementara: 3/3 dengan `--test-threads=1`. Tes baru `backgrounds_travel_through_the_server` mengirim JPEG dan MP4 sekitar 9 MB (tiga potongan) dari A ke B lewat server sungguhan, lalu menghapus latar di B dan memeriksa A. Tanpa `--test-threads=1`, uji bisa gagal karena semua uji memakai akun yang sama dan masing-masing menghapus profilnya di akhir.
- Uji alur UI build debug: 41/41 tanpa server, setelah pemeriksaan folder latar dipindah dari thread tampilan ke thread pemindahan.

Belum diuji:

- Aplikasi dengan server sungguhan dan dua folder data, lewat layar masuk: ubin **Mengunduh…**, kemajuan di menu akun, dan jeda pemindahan selama video diputar di proyektor.
- Server produksi: deploy migrasi `00003_backgrounds`, volume `lentera_latar-data`, dan situs Caddy baru.
- Video 500 MB lewat internet lambat, dan pemakaian CPU saat SHA-256 video besar dihitung di PC lemah.
- macOS (menunggu CI).

## Rilis 0.9.0 — 28 November 2026

Berisi susunan tersimpan, video latar MPG/AVI, dan latar di akun (tiga bagian di atas). Diuji di komputer pengembangan yang sama, setelah `main` (`2d5c445`, PR #34) digabung ke branch rilis.

- Versi workspace 0.9.0 (`Cargo.lock`: 3 crate Lentera) dan `app.manifest` 0.9.0.0.
- `cargo fmt --all --check` bersih. `cargo clippy --all-targets --locked -- -D warnings` bersih untuk `lentera-core` (dengan dan tanpa `http`), `lentera-app` (dengan dan tanpa `snapshot`), dan `lentera-win32`.
- `cargo test --locked`: 123 tes `lentera-core` dan tes `lentera-app` lulus. Tiga tes di `tests/server.rs` langsung selesai karena `LENTERA_TEST_SERVER` tidak diisi; dengan server lokal ketiganya lulus (bagian **Latar di akun**).
- `THIRD-PARTY-NOTICES.txt` disusun ulang: 305 crate, tidak berubah dari 0.8.0. `sha2` kini dipakai langsung oleh `lentera-core`, tetapi sudah ada di build sebelumnya.
- Build rilis `lentera.exe` tanpa `LENTERA_SERVER`: 14.587.392 byte (0.8.0: 14.262.784). FileVersion / ProductVersion 0.9.0, FileDescription "Lentera".
- Uji alur UI build rilis itu di folder kosong: 41/41 tanpa video dan 46/46 dengan video latar MP4, versi 0.9.0.
- Catatan rilis dari `CHANGELOG.md` terbaca dengan perintah `awk` yang sama dengan `rilis.yml` (24 baris, bagian `## 0.9.0`).
- CI commit `13d06a3` (PR #31) lulus: Inti dan Aplikasi Slint di Windows dan macOS, Aplikasi Win32, Server (Go + PostgreSQL), serta Image Docker dan alur deploy. CI Inti dan Server untuk `main` `2d5c445` (PR #34, latar di akun) juga lulus.
- Server produksi diperbarui dari `13d06a3` ke `cda7a69` (`main` setelah PR #33) pada 28 November 2026 pukul 22.48 WIB dengan `deploy.sh`:
  - basis data dicadangkan lebih dulu, termasuk salinan terenkripsi ke Google Drive;
  - migrasi `00003_backgrounds` naik dalam 48 ms;
  - volume `lentera_latar-data` dibuat dan dipasang di `/data`, milik user nonroot; sistem berkas container lainnya tetap hanya-baca;
  - API baru sehat.

  Lewat HTTPS, `/v1/health` menjawab `200` dengan `{"database":"ok","status":"ok"}`. `POST /v1/blobs` dan unduhan latar tanpa token dijawab `401`. Situs Caddy diganti dengan `@bukan_latar` dari `server/deploy/lentera.caddy`: lolos `caddy validate`, lalu `systemctl reload caddy`. Bahwa unduhan latar tidak dikompresi belum diperiksa dari luar, karena jawaban tanpa token terlalu kecil untuk dikompresi.

Belum diuji:

- Sinkron susunan tersimpan dan latar dari aplikasi ke server produksi, dan antara dua komputer sungguhan.
- Aplikasi dengan server lewat layar masuk: ubin **Mengunduh…**, kemajuan di menu akun, dan jeda pemindahan selama video tayang.
- Klik mouse sungguhan pada baris menu susunan.
- Pembaruan otomatis 0.8.0 → 0.9.0 lewat GitHub Releases, setelah rilis diterbitkan.
- PC gereja dan proyektor sungguhan.

## Latar dari EasyWorship — 29 November 2026

Belum dirilis. Diuji di komputer pengembangan yang sama (Windows 11, dua monitor) dengan salinan data EasyWorship milik pengembang di SSD eksternal (`F:\Lentera-Export`: database EasyWorship 2009 dan 7, serta salinan gambar dan video yang diekspor terpisah). Salinan itu hanya dibaca. Profil uji dibuat di folder sementara lalu dihapus; profil Lentera sungguhan tidak disentuh.

- `cargo fmt --all --check` bersih. `cargo clippy --all-targets --locked -- -D warnings` bersih untuk `lentera-core` (dengan dan tanpa `http`), `lentera-app` (dengan dan tanpa `snapshot`), dan `lentera-win32`.
- `cargo test --locked`: 127 tes `lentera-core` lulus (4 baru). Tes buatan:
  - blob Paradox di berkas `.MB`;
  - galeri dan latar per lagu EasyWorship 2009, dengan gambar di database dan video yang dicari menurut nama;
  - pustaka media, tema, dan tata letak lagu EasyWorship 7 (SQLite), tanpa gambar slide presentasi;
  - pencarian nama berkas: huruf besar/kecil, spasi ganda, nama panjang yang terpotong, pilihan menurut ukuran, video lebih dari 500 MB, dan gambar yang dicatat EasyWorship sebagai video.
- Uji alur UI build `ci` di folder kosong: 41/41.
- Uji data asli (`real_easyworship_background_import` di `crates/lentera-app/src/latar_easyworship.rs`, `--ignored`). Alurnya sama dengan menu, tanpa dialog. Folder yang dipilih adalah `F:\Lentera-Export`:
  - Lagu diimpor dulu dari kedua database: 509 lagu EasyWorship 2009, lalu 91 lagu EasyWorship 7.
  - 5 database ditemukan dan dibaca dalam 77 ms (dari cache disk).
  - Rencana: 83 gambar dan 122 video, sekitar 2,7 GB, dengan 27 gambar diambil dari salinannya di database EasyWorship 2009. 51 lagu akan diberi latar; 84 lagu tetap memakai latar umum; 27 latar warna, gradien, atau tekstur tidak dibawa.
  - Tidak ketemu: 70 berkas, terbanyak dari `D:\Background EW\CAMPUR` (31 berkas, 64 lagu), `E:\bacground easy worship\video back ground` (3 berkas, 9 lagu), dan `D:\Background EW\Salib` (3 berkas, 6 lagu). Drive asal itu tidak ada di salinan.
  - Tidak bisa dipakai: 7 berkas (3 video lebih dari 500 MB, 2 MKV, 2 tanpa ekstensi yang dikenal).
  - Penyalinan ke profil uji selesai dalam 101 detik: 172 latar baru, 13 berkas sama persis dengan latar lain (tidak disalin dua kali), dan 20 video MPG/AVI gagal karena tidak bisa dibuka Windows. Angka ini sesuai uji MPG/AVI 0.9.0, ketika 40 dari 60 video bisa dipakai.
  - 47 lagu diberi latar. Empat lagu lain memakai video yang gagal tadi.
  - Jumlah berkas di folder `backgrounds` sama dengan jumlah latar baru.
  - Impor diulang: 47 lagu dipertahankan, dan semua gambar serta video yang dicoba lagi dikenali sebagai sudah ada.
  - Laporan teks berisi database, folder pencarian, daftar lagu dan latarnya, berkas yang gagal, yang tidak ketemu (dengan jumlah lagu), dan yang tidak bisa dipakai beserta alasannya.
- Dari rancangan: 177 dari 182 "gambar tema" EasyWorship 7 ternyata gambar slide dari 10 presentasi khotbah yang diimpor (`presentation_type` 10). Gambar slide itu tidak dibawa. Latar tema sungguhan sebagian besar video, dan video itu ikut.

Belum diuji:

- Alur lewat menu dengan klik sungguhan: pemilih folder, ringkasan Ya / Tidak / Batal, folder pencarian tambahan, kemajuan di bilah status, laporan, dan kotak cari galeri. Izin kontrol layar untuk uji ini tidak diberikan.
- Folder EasyWorship yang terpasang (bukan salinan), termasuk folder `Resources` EasyWorship 6–8.
- Unggah 2,7 GB latar ke akun dan unduhan di komputer lain.
- macOS.

## Rilis 0.10.0 — 29 November 2026

Berisi impor latar EasyWorship dan kotak cari di galeri latar (bagian di atas). Diuji di komputer pengembangan yang sama, di branch rilis yang dibuat dari `main` `605ac6f` (PR #35).

- Versi workspace 0.10.0 (`Cargo.lock`: 3 crate Lentera) dan `app.manifest` 0.10.0.0.
- `cargo fmt --all --check` bersih. `cargo clippy --all-targets --locked -- -D warnings` bersih untuk `lentera-core` (dengan dan tanpa `http`), `lentera-app` (dengan dan tanpa `snapshot`), dan `lentera-win32`.
- `cargo test --locked`: 127 tes `lentera-core` dan tes `lentera-app` lulus. Tiga tes di `tests/server.rs` langsung selesai karena `LENTERA_TEST_SERVER` tidak diisi.
- `THIRD-PARTY-NOTICES.txt` disusun ulang: 305 crate, tidak berubah dari 0.9.0.
- Build rilis `lentera.exe` tanpa `LENTERA_SERVER`: 14.753.792 byte (0.9.0: 14.587.392). FileVersion / ProductVersion 0.10.0, FileDescription "Lentera".
- Uji alur UI build rilis itu di folder kosong: 41/41, versi 0.10.0.
- Catatan rilis dari `CHANGELOG.md` terbaca dengan perintah `awk` yang sama dengan `rilis.yml` (16 baris, bagian `## 0.10.0`).
- CI `main` `605ac6f` (PR #35) lulus: Inti dan Aplikasi Slint di Windows dan macOS, serta Aplikasi Win32.
- Server, sinkron, dan format profil tidak berubah sejak `cda7a69`, yang sudah berjalan di server produksi. Server tidak perlu diperbarui untuk rilis ini.

Belum diuji:

- Pembaruan otomatis 0.9.0 → 0.10.0 lewat GitHub Releases, setelah rilis diterbitkan.
- Hal yang belum diuji di bagian **Latar dari EasyWorship**: klik menu sungguhan, folder EasyWorship terpasang, unggah latar hasil impor ke akun, dan macOS.
- PC gereja dan proyektor sungguhan.

## Video MPG kecil tanpa suara — 30 November 2026

Belum dirilis. Dari laporan impor latar pengguna di 0.10.0: 20 video gagal dengan pesan "video tidak bisa dibuka". Diselidiki dan diuji di komputer pengembangan yang sama (Windows 11) dengan salinan data EasyWorship di `F:\Lentera-Export`, yang hanya dibaca. Profil uji dibuat di folder sementara.

- Penyebab: Media Foundation sudah gagal di `MFCreateSourceReaderFromURL` dengan `0xC00D36E5` (`MF_E_INVALID_POSITION`), sebelum tahap decoder. Ke-19 MPG yang gagal adalah MPEG-1 (18 berukuran 320×240, 1 berukuran 640×480); ffprobe membaca semuanya tanpa galat.
- Aturannya diuji pada seluruh 52 MPG unik di salinan itu, tanpa pengecualian:
  - tanpa suara dan di bawah 3 MiB (3.145.728 byte): 19 gagal;
  - tanpa suara dan 3 MiB atau lebih: 9 bisa dibuka;
  - dengan suara: 24 bisa dibuka.
- Pembuktian dengan `002_JumpBack.mpg`, yang tadinya bisa dibuka:
  - dipotong menjadi 3.000.000 byte, berkas itu gagal; dipotong tepat 3 MiB, berkas itu bisa dibuka lagi;
  - remux ffmpeg (`-c copy`) dan mengubah flag system header tidak berpengaruh.
- Video ke-20, `47.avi`, memakai kodek Indeo 5 (`IV50`). Windows tidak punya decodernya (`0xC00D5212`), jadi video ini tetap ditolak.
- Perbaikan: `background::padded_mpeg` menambahkan paket padding MPEG (`00 00 01 BE`) sebelum kode akhir sampai berkas tepat 3 MiB. `add_background_file` memakainya hanya bila gambar diam video gagal dibuat. Salinan berpadding ditulis ke folder sementara, dibuka, lalu disimpan sebagai latar dengan nama aslinya.
- `cargo fmt --all --check` bersih. `cargo clippy --all-targets --locked -- -D warnings` bersih untuk `lentera-core` (dengan dan tanpa `http`), `lentera-app` (dengan dan tanpa `snapshot`), dan `lentera-win32`.
- `cargo test --locked`: 129 tes `lentera-core` lulus, termasuk 2 tes baru:
  - ukuran akhir tepat 3 MiB, dengan dan tanpa kode akhir, termasuk sisa ruang yang hampir pas satu paket penuh;
  - video yang sudah cukup besar, bukan MPEG program stream, dan berkas MP4/AVI tidak diubah.
- Uji data asli (`real_easyworship_background_import`, folder `F:\Lentera-Export`):
  - 191 latar baru (0.10.0: 172), 13 sama persis, dan hanya 1 gagal (`47.avi`);
  - 51 lagu diberi latar (0.10.0: 47); tidak ada lagi lagu yang latarnya gagal;
  - 19 MPG tersimpan tepat 3.145.728 byte;
  - impor diulang: 51 lagu dipertahankan, dan 88 berkas yang dicoba lagi dikenali sebagai sudah ada.
- Dua MPG tersimpan diputar 22 detik (`LENTERA_TEST_VIDEO_SECONDS=22`), lebih dari dua kali panjangnya:
  - `003_JumpBack.mpg` (9,2 detik): 547 frame, sekitar 25 fps sesuai videonya;
  - `easterflower.mpg` (10 detik): 657 frame, sekitar 30 fps.

  Pemutaran ulang berjalan tanpa galat.
- Uji alur UI build `ci` di folder kosong: 41/41 tanpa video. Dengan `LENTERA_SMOKE_VIDEO` berisi `001_JumpBack.mpg` asli, salah satu yang dulu ditolak, hasilnya 46/46: video ditambahkan beserta gambar diamnya dan berputar di proyektor.

Belum diuji:

- Impor ulang lewat menu di profil sungguhan, dan unggahan MPG berpadding ke akun.
- MPEG-2 kecil tanpa suara. Tidak ada contohnya di data EasyWorship, tetapi paket padding yang sama sah untuk MPEG-2.

## Rilis 0.10.1 — 30 November 2026

Berisi perbaikan video MPG kecil tanpa suara (bagian di atas). Diuji di komputer pengembangan yang sama, di branch rilis yang dibuat dari `main` `5b5f227` (PR #37).

- Versi workspace 0.10.1 (`Cargo.lock`: 3 crate Lentera) dan `app.manifest` 0.10.1.0.
- `cargo fmt --all --check` bersih. `cargo clippy --all-targets --locked -- -D warnings` bersih untuk `lentera-core` (dengan dan tanpa `http`), `lentera-app` (dengan dan tanpa `snapshot`), dan `lentera-win32`.
- `cargo test --locked`: 129 tes `lentera-core` dan tes `lentera-app` lulus. Tiga tes di `tests/server.rs` langsung selesai karena `LENTERA_TEST_SERVER` tidak diisi.
- `THIRD-PARTY-NOTICES.txt` disusun ulang: 305 crate, tidak berubah dari 0.10.0.
- Build rilis `lentera.exe` tanpa `LENTERA_SERVER`: 14.757.376 byte (0.10.0: 14.753.792). FileVersion / ProductVersion 0.10.1, FileDescription "Lentera".
- Uji alur UI build rilis itu di folder kosong, versi 0.10.1:
  - 41/41 tanpa video;
  - 46/46 dengan `001_JumpBack.mpg` asli, salah satu MPG yang ditolak 0.10.0.
- Catatan rilis dari `CHANGELOG.md` terbaca dengan perintah `awk` yang sama dengan `rilis.yml` (9 baris, bagian `## 0.10.1`).
- CI `main` `5b5f227` (PR #37) lulus: Inti dan Aplikasi Slint di Windows dan macOS, serta Aplikasi Win32.
- Sejak `v0.10.0` hanya `background.rs`, `main.rs`, `video.rs`, dan dokumen yang berubah. Server, sinkron, dan format profil tidak berubah, jadi server tidak perlu diperbarui.

Belum diuji:

- Pembaruan otomatis 0.10.0 → 0.10.1 lewat GitHub Releases, setelah rilis diterbitkan.
- Impor ulang latar EasyWorship lewat menu di profil sungguhan, lalu unggahan MPG berpadding ke akun dan pemutarannya di komputer lain.
- PC gereja dan proyektor sungguhan.

## Daftar kitab di tab Alkitab — 7 Desember 2026

Belum dirilis. Dari laporan pengguna 0.10.0: setelah Alkitab TB diimpor, tab **Alkitab** hanya menulis "Belum ada ayat dipilih", sehingga impor tampak gagal. Selama kotak referensi kosong, kolom tengah kini menampilkan daftar kitab terjemahan terpilih. Diuji di komputer pengembangan yang sama (Windows 11, dua monitor, skala tampilan 100%) dengan build profil `ci` di folder data sementara.

- `cargo fmt --all --check` bersih. `cargo clippy --all-targets --locked -- -D warnings` bersih untuk `lentera-core` (dengan dan tanpa `http`), `lentera-app` (dengan dan tanpa `snapshot`), dan `lentera-win32`.
- `cargo test -p lentera-core --locked`: 131 lulus, termasuk 2 tes baru:
  - Perjanjian Lama berisi 39 kitab dan berakhir di Maleakhi;
  - `Bible::books` hanya menyebut kitab yang punya ayat di terjemahan itu, dan kosong setelah terjemahannya dihapus.
- Uji alur UI build `ci` di folder kosong: 46/46 tanpa video (sebelumnya 41). Terjemahan uji kini berisi satu ayat untuk setiap kitab selain 36 ayat Yohanes 3 (102 ayat). Lima pemeriksaan baru:
  - setelah impor, tanpa referensi: tidak ada ayat, dan daftar berisi 39 + 27 kitab;
  - klik Yohanes lewat callback tampilan: kotak berisi `Yoh` dan spasi, judul "Yohanes", daftar "Yohanes 1", belum ada slide;
  - klik ayat tepat setelah klik kitab diabaikan (klik kedua dari klik ganda);
  - kotak referensi mengambil fokusnya;
  - kotak dikosongkan: daftar kitab tampil lagi.
- Uji alur yang sama lulus 46/46 di tiga ukuran jendela, dengan tangkapan layar:
  - **1360×840 (bawaan):** 5 kolom. Ke-66 kitab muat tanpa menggulir, dan "Kisah Para Rasul" tidak terpotong. Kolom **Hasil slide** disembunyikan selama daftar kitab tampil;
  - **1024×640:** 3 kolom, dan daftar bisa digulir;
  - **1920×1009 (jendela dimaksimalkan):** 6 kolom, semua kitab terlihat;
  - setelah kitab diklik: kotak berisi `Yoh` dan spasi dengan kursor di ujungnya tanpa teks terpilih, tombol **×** tampil, dan **Hasil slide** tampil lagi.
- Klik sungguhan dengan salinan `alkitab.db` pengguna (TB, 31.172 ayat) di folder data sementara. Elemen dicari lewat UI Automation, dan klik dikirim sebagai pesan mouse ke jendela uji:
  - 66 kitab terdaftar, dari Kejadian sampai Wahyu;
  - klik ganda pada Kejadian: kotak berisi `Kej` dan spasi, Kejadian 1 tampil dengan tombol **Pasal 2**, dan ayat 1 yang berada di bawah kursor tidak terpilih;
  - dengan jeda klik ganda dimatikan sementara, klik ganda yang sama memilih `Kej 1:1`, jadi jeda itulah yang mencegahnya;
  - setelah jeda lewat, klik di titik yang sama memilih `Kej 1:1`;
  - tombol **×** mengosongkan kotak dan menampilkan 66 kitab lagi;
  - Yohanes membuka pasal 1 dengan tombol **Pasal 2**. Yudas, yang hanya satu pasal, tampil tanpa tombol pasal.
- Folder data uji dan salinan `alkitab.db` dihapus setelah dipakai. Tangkapan layar tidak disimpan di repo.

Belum diuji:

- Mengetik pasal dan ayat dengan papan ketik asli setelah kitab diklik. Letak kursor di ujung teks hanya dilihat di tangkapan layar.
- Terjemahan yang tidak lengkap, misalnya hanya Perjanjian Baru, di aplikasi. Tes inti memeriksa daftar kitabnya.
- Skala tampilan selain 100%, layar sentuh, dan macOS (menunggu CI).

## Rilis 0.11.0 — 7 Desember 2026

Berisi daftar kitab di tab Alkitab (bagian di atas). Diuji di komputer pengembangan yang sama, di branch rilis yang dibuat dari `main` `89f0631` (PR #39). Tanggal 8 Desember di `CHANGELOG.md` adalah tanggal rilis yang direncanakan.

- Versi workspace 0.11.0 (`Cargo.lock`: 3 crate Lentera) dan `app.manifest` 0.11.0.0.
- `cargo fmt --all --check` bersih. `cargo clippy --all-targets --locked -- -D warnings` bersih untuk `lentera-core` (dengan dan tanpa `http`), `lentera-app` (dengan dan tanpa `snapshot`), dan `lentera-win32`.
- `cargo test --locked`: 131 tes `lentera-core` dan tes `lentera-app` lulus. Tiga tes di `tests/server.rs` langsung selesai karena `LENTERA_TEST_SERVER` tidak diisi.
- `THIRD-PARTY-NOTICES.txt` disusun ulang: 305 crate, tidak berubah dari 0.10.1.
- Build rilis `lentera.exe` tanpa `LENTERA_SERVER`: 14.832.128 byte (0.10.1: 14.757.376). FileVersion / ProductVersion 0.11.0, FileDescription "Lentera".
- Uji alur UI build rilis itu di folder kosong: 46/46 tanpa video (0.10.1: 41), versi 0.11.0. Kelima pemeriksaan daftar kitab lulus.
- Catatan rilis dari `CHANGELOG.md` terbaca dengan perintah `awk` yang sama dengan `rilis.yml` (10 baris, bagian `## 0.11.0`).
- CI `main` `89f0631` (PR #39) lulus: Inti dan Aplikasi Slint di Windows dan macOS, serta Aplikasi Win32. Job Aplikasi Slint memuat uji alur UI, jadi daftar kitab ikut teruji di runner Windows dan macOS.
- Sejak `v0.10.1` hanya `books.rs`, `store.rs`, `main.rs`, `app.slint`, dan dokumen yang berubah. Server, sinkron, format profil, dan format `alkitab.db` tidak berubah, jadi server tidak perlu diperbarui dan Alkitab tidak perlu diimpor ulang.

Belum diuji:

- Pembaruan otomatis 0.10.0 → 0.11.0 lewat GitHub Releases, setelah rilis diterbitkan. Saat bagian ini ditulis 0.10.1 masih draf, jadi rilis terbit terakhir adalah 0.10.0.
- Hal yang belum diuji di bagian **Daftar kitab di tab Alkitab**: papan ketik asli setelah kitab diklik, terjemahan yang tidak lengkap di aplikasi, skala tampilan selain 100%, layar sentuh, dan Mac sungguhan.
- PC gereja dan proyektor sungguhan.

## Gambar diam video dari akun — 8 Desember 2026

Belum dirilis. Dari laporan pengguna 0.11.0 di komputer kedua (laptop): video latar yang diunduh dari akun tampil sebagai kotak hitam, dan memilihnya memunculkan "Latar 3DDV1-005-01P-A29.mpg: The system cannot find the path specified. (os error 3) Latar umum kembali ke warna." Diperbaiki dan diuji di komputer pengembangan (Windows 11, dua monitor) dari `main` `3948e2c` (`v0.11.0`), dengan build profil `ci` di folder data sementara. Folder data asli hanya dibaca.

- Penyebab: gambar diam (`backgrounds/posters`) tidak ikut disinkron, jadi dibuat dari videonya di setiap komputer. `ensure_poster` membuatnya di thread tampilan. Di sana `Session::start` memanggil `CoInitializeEx(COINIT_MULTITHREADED)`, yang ditolak dengan `RPC_E_CHANGED_MODE` ("Cannot change thread mode after it is set.") karena winit sudah memasang COM satu-thread di thread itu (`OleInitialize`, untuk seret-lepas) saat jendela pertama dibuat. Galatnya dibuang. Karena berkas videonya ada, pilihan latar lalu dilepas, dan perubahan itu ikut tersinkron ke akun.
- Slint membuat jendela winit baru saat jendela ditampilkan. Jadi gambar diam masih bisa dibuat sebelum itu, yaitu untuk latar umum dan latar materi pertama saat Lentera dibuka, dan tidak pernah sesudahnya. Buktinya di profil pengguna di komputer pengembangan: 103 video, tetapi hanya 2 gambar diam, keduanya bertanggal saat Lentera dibuka 7 Desember. Sisanya terhapus 30 November dan tidak pernah dibuat lagi.
- Menambah video tidak terpengaruh: `add_background_file` berjalan di thread lain.
- Perbaikan pertama (`video.rs`): `Com::enter` memakai COM yang sudah terpasang di thread itu apa adanya, dan hanya melepas COM yang dipasangnya sendiri. Media Foundation bekerja di kedua mode.
- Perbaikan kedua (`main.rs`, `akun.rs`): gambar diam tidak lagi dibuat di thread tampilan. `make_posters` membuatnya satu per satu di thread lain:
  - dipanggil saat Lentera dibuka, saat profil dibuka, setelah sinkron mengubah latar, setelah latar selesai diunduh (`Work::Installed`), dan saat galeri dibuka;
  - video yang dipakai layar didahulukan. Selama video diputar di proyektor, video lain menunggu dan diperiksa lagi tiap 5 detik;
  - ubin galerinya bertanda **Menyiapkan…**, dan pilihan latarnya tidak dilepas selama itu;
  - video yang gagal dibuka dicatat bersama ukuran dan waktu ubah berkasnya, dan tidak dicoba lagi selama berkas itu sama; sinkron lain tidak mengulangnya. Berkas yang diunduh lagi langsung dicoba lagi. Berkas yang ditimpa di luar Lentera dicoba lagi saat gambar diam diperiksa berikutnya (misalnya slide berganti atau galeri dibuka), paling cepat 5 detik sesudah percobaan yang gagal supaya berkas yang masih disalin tidak dibuka terus. Video itu baru diputar setelah gambar diamnya berhasil dibuat. Gambar diam dari berkas yang diganti atau dihapus selama dibuka atau selama gambar diamnya disimpan dibuang. Semua video yang gagal juga dicoba lagi setelah profil dibuka lagi. Di profil yang tersambung ke akun pilihannya dipertahankan dan ubinnya bertanda **Tidak bisa dibuka**. Alasannya disebut saat video itu dipilih atau ubinnya diklik lagi, dan saat materi yang memakainya dipilih atau ditayangkan. Di macOS alasannya juga disebut saat video yang masih diunduh dipilih, karena di sana video dari akun tidak pernah tampil. Videonya tidak diputar di komputer itu: layar memakai latar umum, dan video latar umum yang sedang diputar tidak berhenti, kecuali selama versi barunya menunggu diunduh. Di profil tanpa akun pilihannya dilepas dengan pesan, seperti sebelumnya.
- Selama berkas latar materi yang tayang belum ada di komputer ini, video latar umum tidak diputar dan tampil sebagai gambar diamnya, seperti di 0.11.0. Pemindahan latar menunggu selama video diputar, jadi bila video itu terus berputar, unduhannya tidak pernah selesai. Pemeriksaan folder yang mengantrekan lagi berkas yang hilang, misalnya yang terhapus di luar Lentera, juga menunggu. Ini juga berlaku bila catatan latarnya belum datang dari komputer lain atau unduhannya belum bisa berjalan, misalnya offline. Aturan yang sama kini berlaku selama versi baru video yang tidak bisa dibuka di sini menunggu diunduh, selagi berkas lamanya masih ada.
- Keterangan di bawah **Layar jemaat** menyebut latar yang benar-benar tampil: latar materi, latar umum, atau warna bila latar umum juga belum bisa tampil di komputer ini. Sebelumnya keterangan itu bisa menyebut video yang tidak tampil.
- Galeri tidak lagi diisi ulang seluruhnya setiap kali satu gambar diam atau satu unduhan selesai (`update_rows`). Bila daftar ubinnya tetap sama, hanya ubin yang berubah yang diganti. Sebelumnya Slint membuat ulang semua ubin, di profil pengguna 173 ubin sekitar tiap 200 ms selama gambar diam dibuat massal, sehingga klik mouse yang tekan-lepasnya terpotong tidak terjadi.
- Galeri yang sudah pernah dibuka ikut diperbarui setelah sinkron yang mengubah materi atau latar umum (`sync_reply`). Masalah lama, sudah ada di 0.11.0: bila sinkron yang sama menghapus latar, ubinnya masih bisa dipilih, dan pilihan ke berkas yang tidak ada itu ikut tersinkron.
- Tinjauan independen atas commit pertama (`a867d5b`) dengan alur kerja multi-agen: lima sudut (thread pembuat gambar diam, pilihan latar, COM, lintas platform dan CI, tes dan dokumen), dan setiap temuan diuji dua peninjau skeptis. Tidak ada temuan yang membuat Lentera tertutup mendadak, salah sinkron, atau memecahkan CI. Lima temuan kecil diperbaiki di commit kedua: klik galeri yang hilang, alasan yang tidak disebut, video latar umum yang berhenti saat video materi tidak bisa dibuka, video gagal yang dicoba lagi setiap sinkron, dan satu kalimat CHANGELOG. Satu temuan lama tidak diubah: gambar diam yang ada tetapi rusak tidak dibuat ulang.
- Tinjauan kedua atas perbaikan lanjutan sebelum di-commit, dengan cara yang sama. Lagi-lagi tidak ada temuan yang membuat Lentera tertutup mendadak, salah sinkron, atau memecahkan CI. Yang diperbaiki: catatan video gagal yang hanya memakai nama, sehingga berkas yang ditimpa di luar Lentera tidak dicoba lagi; unduhan latar materi yang tertahan selama video latar umum terus diputar; keterangan tayang yang menyebut video yang tidak tampil; alasan yang tidak disebut di macOS untuk video yang masih diunduh; dan galeri yang tidak diperbarui setelah sinkron. Temuan unduhan yang tertahan tergabung dengan temuan lain saat pemilahan, jadi diperiksa ulang langsung di kode. Satu temuan ditolak kedua peninjau.
- Tinjauan ketiga, dengan cara yang sama ditambah satu pemeriksa kelengkapan. Lagi-lagi tidak ada temuan yang membuat Lentera tertutup mendadak, salah sinkron, atau memecahkan CI. Yang diperbaiki:
  - video gagal yang ditimpa di luar Lentera bisa diputar selagi masih disalin. Pemutarnya gagal, lalu tetap dipakai setelah gambar diamnya jadi, sehingga proyektor tertahan di warna. Ini akibat catatan berstempel dari tinjauan kedua;
  - gambar diam isi lama bisa tertinggal bila videonya diganti atau dihapus tepat saat gambar diamnya disimpan. Ini sudah ada sejak `a867d5b`;
  - video latar umum berhenti padahal unduhannya belum menunggu, misalnya karena catatan latarnya belum datang. Perbaikan ini dibatalkan setelah tinjauan keempat (lihat di bawah);
  - video latar umum terus berputar padahal versi baru latar materinya, video yang tidak bisa dibuka di sini, menunggu diunduh. Ini akibat perbaikan tinjauan pertama, yang membiarkan video latar umum berputar selama video materi tidak bisa dibuka;
  - pesan "tetap dipilih" yang salah saat ubin diklik di galeri yang masih terbuka untuk materi yang sudah dihapus lewat sinkron;
  - catatan uji ini.

  Tidak diubah: galeri yang tetap terbuka untuk materi yang dihapus lewat sinkron. Klik ubinnya tidak berbuat apa-apa, seperti di 0.11.0.
- Tinjauan keempat atas perbaikan tinjauan ketiga: tiga sudut, satu peninjau skeptis per temuan, dan satu pemeriksa kelengkapan. Tidak ada temuan yang membuat Lentera tertutup mendadak, salah sinkron, atau memecahkan CI. Pembuatan gambar diam dan catatan video gagal tidak bermasalah. Yang diubah:
  - satu perbaikan tinjauan ketiga dibatalkan: video latar umum yang terus berputar selama berkas latar materi belum ada dan unduhannya belum menunggu. Berkas yang tersinkron lalu terhapus di luar Lentera baru diantrekan lagi oleh pemeriksaan folder, dan pemeriksaan itu juga menunggu selama video diputar. Jadi selama video latar umum terus berputar, berkasnya tidak diunduh lagi. Kini video latar umum kembali berhenti selama berkas latar materi belum ada, seperti di 0.11.0;
  - kalimat CHANGELOG tentang video latar umum yang tetap berputar, PANDUAN, dan catatan uji ini.

  Tidak diubah: video latar umum juga berhenti selama versi baru video yang tidak bisa dibuka di sini menunggu diunduh, walaupun unduhannya belum bisa berjalan, misalnya offline. Berkas yang belum ada diperlakukan sama sejak 0.11.0. Untuk membedakannya, Lentera harus tahu apakah unduhan bisa berjalan, lalu menghentikan videonya lagi begitu online supaya unduhannya tidak menunggu. PANDUAN kini menyebut keadaan offline.
- Tinjauan kelima atas perbaikan tinjauan keempat: tiga sudut dan satu peninjau skeptis per temuan. Tidak ada temuan yang membuat Lentera tertutup mendadak, salah sinkron, atau memecahkan CI, dan temuan tinjauan keempat tentang berkas yang terhapus di luar Lentera dipastikan beres. Yang diubah:
  - gambar latar yang sudah dibuka tetap dipakai dari memori walaupun berkasnya terhapus di luar Lentera. Layar lalu menampilkan latar materi yang sudah tidak ada, sementara keterangan tayang menyebut video latar umum. Kini gambar dari memori hanya dipakai selama berkasnya masih ada. Di profil yang tersambung ke akun, layar lalu memakai gambar diam video latar umum sampai berkasnya diunduh lagi. Di profil tanpa akun, pilihannya dilepas dengan pesan, seperti latar yang hilang sebelum dibuka. Masalah keterangannya muncul sejak tinjauan ketiga, dan layarnya sama dengan 0.11.0;
  - kalimat catatan uji ini tentang tinjauan keempat yang berlebihan.

  Tidak diubah: video latar umum juga berhenti selama catatan latar materinya belum datang dari komputer lain, misalnya karena videonya masih diunggah atau akun penuh, walaupun belum ada yang bisa diunduh. Begitu juga di 0.11.0. Aturan yang lebih sempit harus membaca catatan galeri latar itu, dan hanya berguna selama latarnya belum dikirim. PANDUAN kini menyebut keadaan ini.
- `cargo fmt --all --check` bersih. `cargo clippy --all-targets --locked -- -D warnings` bersih untuk `lentera-core` (dengan dan tanpa `http`), `lentera-app` (dengan dan tanpa `snapshot`), dan `lentera-win32`.
- `cargo test --locked`: 131 tes `lentera-core` dan 5 tes `lentera-app` lulus, termasuk 4 tes baru:
  - di thread ber-COM satu-thread, `Com::enter` berhasil tanpa memasang COM, dan mode COM thread itu tidak berubah sesudah `Session` dilepas. Sebelum perbaikan tes ini gagal dengan "Cannot change thread mode after it is set.";
  - di thread sendiri, COM banyak-thread dipasang lalu dilepas lagi;
  - `changed_rows`: ubin diganti satu per satu hanya bila daftarnya tetap sama. Bila ada ubin yang bertambah, berkurang, atau pindah tempat, seluruh daftar diganti;
  - catatan video gagal (`Posters`) berlaku selama ukuran dan waktu ubah berkasnya sama. Setelah berkasnya ditimpa atau dihapus, catatan itu tidak berlaku lagi, tetapi videonya tetap tercatat pernah gagal sampai catatannya dilupakan. Tes ini hanya memeriksa catatannya, bukan pembuatan gambar diamnya.
- Tes video sungguhan (`real_video`, biasanya dilewati) dengan empat video dari profil pengguna (WMV 640×480, MPG 320×240, AVI 512×336, MP4 1080×1080):
  - tes baru membuat gambar diam dari thread ber-COM satu-thread. Sebelum perbaikan tes ini gagal dengan galat yang sama (dicoba dengan `002_JumpBack.mpg`); sesudahnya keempat video berhasil;
  - tes lama (gambar diam dan 4 detik pemutaran) tetap lulus.
- Uji alur UI build `ci` di folder kosong: 46/46 tanpa video, tidak berubah. Dengan `LENTERA_SMOKE_VIDEO`: 62/62 (0.11.0: 51), dijalankan dengan `3DDV1-005-01P-A29.mpg` dari laporan pengguna dan dengan `y2mate.com - Jesus Background Test_1080p.wmv`. Sebelas pemeriksaan baru:
  - selagi video diputar di proyektor, folder `posters` dan `thumbs` dihapus, lalu jalur "latar selesai diunduh" dipanggil: latar umum tetap terpilih, gambar diamnya sedang dibuat di thread lain, dan ubinnya bertanda **Menyiapkan…**;
  - gambar diamnya ada lagi, tampil di kotak **Latar umum** dan di ubinnya, dan latar umum masih tersimpan di profil;
  - video kedua yang datang selagi video diputar menunggu, dengan ubin **Menyiapkan…**;
  - setelah proyektor digelapkan, gambar diam video kedua dibuat pada pemeriksaan ulang berikutnya;
  - berkas bernama `Rusak.mp4` yang bukan video dicoba sekali: ubinnya bertanda **Tidak bisa dibuka**, tidak dicoba lagi, dan latar lain tidak terganggu;
  - profil uji dianggap tersambung ke akun (tanpa akun dan server), lalu materi yang sedang tayang diberi latar `Rusak.mp4`: pilihannya tetap, alasannya disebut, dan video latar umum terus berputar tanpa dimulai ulang;
  - alasannya disebut lagi saat ubin yang sama diklik lagi dan saat materinya dipilih;
  - saat materi itu ditayangkan, alasannya menggantikan petunjuk tombol "Tayang", dan video latar umum tetap berputar;
  - materi yang tayang diberi latar yang berkasnya tidak ada (dianggap masih diunduh): pilihannya tetap, video latar umum berhenti dan tampil sebagai gambar diamnya, dan keterangan tayang menyebut video latar umum, bukan latar yang belum ada;
  - materi itu diberi `Rusak.mp4`, dan versi barunya dianggap menunggu diunduh: video latar umum juga berhenti;
  - latar umum diganti `Rusak.mp4`: pilihannya tetap, proyektor memakai warna, dan keterangan tayang tidak menyebut video.
- Simulasi komputer kedua: profil uji berisi salinan ke-103 video profil pengguna (39 MP4, 24 WMV, 33 MPG, 7 AVI; 2.699 MB) tanpa folder `posters` dan `thumbs`, dengan latar umum sebuah video WMV. Build `ci` dijalankan seperti biasa (bukan uji alur), tanpa akun:
  - 103 dari 103 gambar diam dan gambar kecil dibuat dalam 19–20 detik (dua kali jalan), dan latar umum tetap terpilih di `library.db`;
  - thread tampilan tetap menjawab: pesan `WM_NULL` yang dikirim tiap ±50 ms dijawab dengan median 0,1 ms dan paling lama 8 ms;
  - memori proses naik sementara selama video besar dibuka (puncak working set sekitar 800 MB), lalu turun ke 113 MB setelah selesai.
- Simulasi video yang tidak bisa dibuka: profil uji berisi 4 video sungguhan dan `Rusak.mp4` (13 byte) sebagai latar umum. Keempat gambar diam dibuat di kedua profil.
  - Profil tanpa akun: latar umum dilepas (`background_image` kosong).
  - Profil bertanda tersambung ke akun (`sync_account` diisi, tanpa server): latar umum tetap `Rusak.mp4`.
- Folder data uji dihapus setelah dipakai. Tangkapan layar tidak disimpan di repo.

Belum diuji:

- Komputer kedua sungguhan dengan akun dan server: unduhan lewat sinkron, lalu gambar diam. Uji alur memanggil fungsi yang sama dengan yang dipanggil setelah unduhan selesai, tanpa server.
- Video yang bisa dibuka di satu komputer tetapi tidak di komputer lain (codec tidak ada). Aturannya hanya diuji dengan berkas yang bukan video. Uji alur memeriksa teks pesannya, tetapi pesan itu belum dilihat di layar dengan codec yang benar-benar tidak ada.
- Profil yang benar-benar tersambung ke akun. Uji alur hanya menganggap profil ujinya tersambung, tanpa akun dan server. Uji alur juga hanya menganggap versi baru `Rusak.mp4` menunggu diunduh, tanpa catatannya di basis data profil. Uji alur memeriksa bahwa video latar umum berhenti, tetapi unduhan yang kemudian berjalan belum dilihat. Berkas yang terhapus di luar Lentera lalu diantrekan lagi oleh pemeriksaan folder juga belum diuji. Galeri yang diperbarui setelah sinkron juga belum diuji dengan dua komputer.
- Klik ubin di galeri yang tetap terbuka untuk materi yang dihapus lewat sinkron. Uji alur hanya memeriksa klik ulang untuk materi yang masih ada.
- Berkas latar yang terhapus di luar Lentera setelah gambarnya dibuka, di profil tanpa akun maupun yang tersambung. Uji alur tidak menghapus berkas latar di luar Lentera.
- Video yang ditimpa di luar Lentera selagi Lentera terbuka. Belum diuji: percobaan ulang dengan jeda 5 detik, video yang baru diputar setelah gambar diamnya jadi, dan gambar diam dari berkas yang diganti selama dibuka atau disimpan. Uji unit hanya memeriksa catatan video gagal, dan `make_poster` belum pernah dijalankan dengan berkas yang berubah.
- Codec yang dipasang selagi Lentera terbuka. Video yang sudah gagal baru dicoba lagi setelah Lentera dibuka lagi; PANDUAN menyebutnya.
- macOS. CI hanya membangun Lentera dan menjalankan uji alur tanpa video di sana, jadi jalur video macOS belum diuji. Saat bagian ini ditulis, CI belum berjalan untuk perubahan ini, jadi build macOS-nya juga belum dicoba. Di sana video dari akun tidak punya gambar diam. Di profil yang tersambung ke akun, pilihannya dipertahankan, ubinnya bertanda **Tidak bisa dibuka**, dan videonya tidak diputar.
- Klik mouse sungguhan di galeri selama gambar diam dibuat massal. Uji unit memeriksa kapan ubin diganti satu per satu, dan uji alur tidak mengeklik.
- PC lemah: waktu membuat gambar diam, dan memori saat video besar dibuka.
- Menghapus video di Lentera tepat saat gambar diamnya dibuat. Percobaan terpisah di Windows 11 komputer pengembangan: berkas yang sedang dibuka lewat `MFCreateSourceReaderFromURL` tetap bisa dihapus, jadi penghapusannya diperkirakan berhasil. Gambar diam yang tersimpan sesudahnya dibuang lagi oleh `make_poster`.
- PC gereja dan proyektor sungguhan.

## Rilis 0.11.1 — 10 Desember 2026

Berisi perbaikan gambar diam video dari akun (bagian di atas). Diuji di komputer pengembangan yang sama, di branch rilis yang dibuat dari `main` `f8de702` (PR #41).

- Versi workspace 0.11.1 (`Cargo.lock`: 3 crate Lentera) dan `app.manifest` 0.11.1.0.
- `cargo fmt --all --check` bersih. `cargo clippy --all-targets --locked -- -D warnings` bersih untuk `lentera-core` (dengan dan tanpa `http`), `lentera-app` (dengan dan tanpa `snapshot`), dan `lentera-win32`.
- `cargo test --locked`: 131 tes `lentera-core` dan 5 tes `lentera-app` lulus. Tiga tes di `tests/server.rs` langsung selesai karena `LENTERA_TEST_SERVER` tidak diisi.
- `THIRD-PARTY-NOTICES.txt` disusun ulang: 305 crate, tidak berubah dari 0.11.0.
- Build rilis `lentera.exe` tanpa `LENTERA_SERVER`: 14.870.528 byte (0.11.0: 14.832.128). FileVersion / ProductVersion 0.11.1, FileDescription "Lentera".
- Uji alur UI build rilis itu di folder kosong, versi 0.11.1:
  - 46/46 tanpa video;
  - 62/62 dengan `LENTERA_SMOKE_VIDEO` berisi `3DDV1-005-01P-A29.mpg`, video dari laporan pengguna;
  - 62/62 dengan `001_JumpBack.mpg`, salah satu MPG kecil tanpa suara dari 0.10.1.

  Kedua video diambil dari salinan data EasyWorship di `F:\Lentera-Export`, yang hanya dibaca.
- Catatan rilis dari `CHANGELOG.md` terbaca dengan perintah `awk` yang sama dengan `rilis.yml` (14 baris, bagian `## 0.11.1`).
- CI `main` `f8de702` (PR #41) lulus: Inti dan Aplikasi Slint di Windows dan macOS, serta Aplikasi Win32. Ini build macOS pertama untuk perbaikan ini.
- Sejak `v0.11.0` hanya `akun.rs`, `main.rs`, `video.rs`, `app.slint`, `background.rs` (satu fungsi kini publik), dan dokumen yang berubah. Server, sinkron, dan format profil tidak berubah, jadi server tidak perlu diperbarui. Perbaikan server untuk latar yang hilang (`fix/server-latar-aman`) dan unggah ulang otomatis (`feature/pulih-latar-otomatis`) belum ikut.

Belum diuji:

- Pembaruan otomatis 0.11.0 → 0.11.1 lewat GitHub Releases, setelah rilis diterbitkan.
- Hal yang belum diuji di bagian **Gambar diam video dari akun**, terutama komputer kedua sungguhan dengan akun dan server, dan jalur video di macOS.
- PC gereja dan proyektor sungguhan.
