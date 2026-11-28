# Login dan sinkron Lentera — protokol API

Dokumen ini untuk pengembang. Isinya kontrak antara aplikasi Lentera dan server di folder [`server/`](../server/README.md), lalu cara aplikasi memakainya (bagian [Di aplikasi Lentera](#di-aplikasi-lentera)). Server sudah di-deploy dengan berkas di [`server/deploy/`](../server/deploy/README.md). Build rilis mengaktifkan layar masuk setelah variabel repositori `LENTERA_SERVER` diisi.

## Prinsip

- **Offline lebih dulu.** Aplikasi tetap menyimpan semuanya di SQLite per profil dan bisa dipakai tanpa internet. Server hanya tempat bertukar perubahan antarperangkat. Sesi yang berakhir atau internet yang mati tidak boleh mengunci aplikasi saat ibadah.
- **Id dibuat aplikasi.** Id profil (sama dengan nama foldernya) dan id materi (`uid` di `library.db`) berupa UUID v7 yang dibuat aplikasi, jadi tidak perlu bertanya ke server dulu.
- **Waktu dalam milidetik.** Semua `created_at`, `updated_at`, dan `deleted_at` adalah milidetik sejak 1970 (UTC), sama seperti di SQLite.
- **Perubahan terbaru menang.** Bentrok diputuskan per materi oleh `updated_at` yang lebih besar. Bila sama, versi server dipertahankan. Perangkat yang kalah menerima versi pemenang, jadi semua perangkat berakhir dengan data yang sama.
- **Hapus = tanda hapus.** Materi yang dihapus dikirim dengan `deleted_at` terisi. Server mengosongkan judul dan isinya, lalu meneruskan tanda hapus itu ke perangkat lain.

## Login

Login memakai kode 6 digit dari email. Tidak ada kata sandi.

1. `POST /v1/auth/code` dengan `{"email": "nama@gereja.org"}` mengirim kode, lalu menjawab `{"email", "sent", "seconds_until_resend", "expires_in_seconds"}`. Kode berlaku 10 menit. Dalam 60 detik setelah kode dikirim, permintaan berikutnya tidak mengirim email baru (`sent: false`).
2. `POST /v1/auth/verify` dengan `{"email", "code", "device"}`. `device` adalah nama perangkat untuk daftar sesi nanti, misalnya nama komputer. Jawabannya `{"token": "...", "account": {"id", "email"}}`. Email yang belum terdaftar langsung mendapat akun baru. Setelah 5 kali salah, kode dibuang.
3. Kirim token di setiap permintaan lain: `Authorization: Bearer <token>`. Simpan token di penyimpanan rahasia sistem operasi (Windows Credential Manager / macOS Keychain), bukan di `library.db`.

Sesi berlaku 180 hari sejak terakhir dipakai dan diperpanjang otomatis. `POST /v1/auth/logout` mengakhiri sesi perangkat ini. `GET /v1/me` mengembalikan akun yang sedang masuk. Jawaban `401` berarti aplikasi perlu meminta login lagi; data lokal tetap dipakai sampai itu.

## Profil

- `GET /v1/profiles` → `{"profiles": [{"id", "name", "role", "created_at", "name_updated_at", "revision"}]}`. Isinya hanya profil yang belum dihapus dan bisa diakses akun ini.
- `PUT /v1/profiles/{id}` dengan `{"name", "created_at", "updated_at"}` membuat profil dengan id itu (`201`, peran `owner`) atau mengganti namanya bila `updated_at` lebih baru daripada `name_updated_at` di server (`200`). Jawabannya selalu profil seperti tersimpan di server. Pakai nama itu bila berbeda dari nama lokal.
- `DELETE /v1/profiles/{id}` menghapus profil untuk semua anggotanya (`204`). Hanya `owner` yang boleh.

Aturan nama sama dengan aplikasi: spasi dirapikan, wajib diisi, dan paling panjang 40 karakter. Server tidak mewajibkan nama unik, karena satu profil bisa dipakai beberapa akun.

**Peran:** `owner` (semua), `editor` (ubah isi dan nama), `viewer` (hanya menerima). Satu akun bisa punya banyak profil dan satu profil bisa dipakai beberapa akun, jadi bentuk ini cocok untuk profil per orang, per pelayanan, atau per gereja. Endpoint untuk mengundang anggota belum ada.

## Sinkron

`POST /v1/profiles/{id}/sync`

```json
{
  "cursor": 0,
  "items": [
    {"id": "0190d2a0-…", "kind": "song", "title": "Kasih-Mu", "content": "Bait satu\n\nBait dua",
     "background": "Salib.jpg",
     "created_at": 1763550000000, "updated_at": 1763550000000, "deleted_at": null}
  ],
  "service": {"items": ["0190d2a0-…", "0190d2a0-…"], "updated_at": 1763550000000},
  "settings": {"background": 2, "background_image": "Natal.mp4", "updated_at": 1763550000000},
  "services": [
    {"id": "0190d2a1-…", "name": "Ibadah Natal", "items": ["0190d2a0-…"],
     "created_at": 1763550000000, "updated_at": 1763550000000, "deleted_at": null}
  ],
  "backgrounds": [
    {"name": "Natal.mp4", "sha256": "9f86d0…", "size": 48211000,
     "created_at": 1763550000000, "updated_at": 1763550000000, "deleted_at": null}
  ]
}
```

- `cursor`: revisi server terakhir yang sudah diterima perangkat ini untuk profil ini (0 = belum pernah).
- `items`: materi yang berubah di perangkat ini sejak sinkron terakhir (`kind`: `song` atau `verse`).
- `service`: urutan **Susunan utama** lengkap. Kirim hanya bila berubah, dan isi `null` bila tidak. Materi yang sama boleh muncul lebih dari sekali.
- `items[].background` (sejak 0.9): latar materi itu sendiri, berupa nama berkas di galeri profil, atau `null`.
- `settings`: latar layar. Kirim hanya bila berubah. `background` adalah warna latar (0–15), dan `background_image` (sejak 0.9) adalah latar umum dari galeri, atau `null`. **Pilihan monitor tidak dikirim**, karena itu milik perangkat, bukan profil.
- `services` (sejak 0.9): susunan tersimpan selain Susunan utama yang berubah, masing-masing lengkap dengan nama dan urutan materinya. Susunan yang dihapus dikirim sebagai tanda hapus (`deleted_at` terisi; nama dan isinya diabaikan). Boleh dihilangkan atau kosong. **Susunan yang sedang dipakai tidak dikirim**: itu pilihan perangkat, seperti monitor.
- `backgrounds` (sejak 0.9): catatan galeri latar yang berubah (lihat [Latar gambar dan video](#latar-gambar-dan-video)). Boleh dihilangkan atau kosong.

Jawaban:

```json
{"cursor": 7, "more": false, "items": [...], "service": null, "settings": null,
 "services": [], "backgrounds": [], "accepted": 3, "server_time": 1763550001234}
```

- `items` berisi perubahan dari perangkat lain sejak `cursor`, ditambah versi server untuk materi kiriman yang kalah bentrok atau waktunya dikoreksi. Terapkan semuanya ke SQLite lokal apa adanya, termasuk `updated_at`.
- `service` / `settings` terisi bila ada versi lebih baru dari perangkat lain, atau kiriman perangkat ini kalah. `null` berarti tidak ada perubahan.
- `services` berisi susunan tersimpan yang berubah di perangkat lain pada revisi halaman ini, ditambah versi server untuk kiriman yang kalah bentrok atau waktunya dikoreksi. Aplikasi sebelum 0.9 mengabaikannya. Server 0.9 selalu mengirim daftar, paling tidak `[]`. Bila `services` tidak ada atau `null`, server belum menyimpan susunan tersimpan: aplikasi membiarkan susunan tersimpannya tetap belum tersinkron, tidak mengirimnya lagi di putaran itu, dan memberi tahu pengguna. Materi, Susunan utama, dan latar tetap disinkron.
- `backgrounds` berisi catatan galeri yang berubah, dengan aturan yang sama seperti `services`. Server 0.9 selalu mengirim daftar, paling tidak `[]`. Bila tidak ada atau `null`, server belum menyimpan latar.
- Server selalu mengirim `background` di setiap materi dan `background_image` di `settings`, berisi nama atau `null`.
- Simpan `cursor` baru setelah semua isi jawaban tersimpan di SQLite (dalam satu transaksi), bukan sebelumnya.
- `more: true` berarti masih ada halaman berikutnya. Ulangi dengan `cursor` baru. `service` dan `services` bisa menyebut materi di halaman berikutnya, jadi kumpulkan dulu dan terapkan setelah `more` menjadi `false`.
- `server_time` bisa dipakai untuk memperingatkan bila jam komputer jauh berbeda.
- Kiriman perangkat sendiri tidak dikirim balik. Pengecualiannya saat jawaban dipecah per halaman: kiriman sendiri bisa muncul lagi di halaman berikutnya. Menerapkannya ulang tidak mengubah apa-apa karena isinya sama.

### Urutan sinkron di aplikasi

1. Tarik dulu: kirim `items: []` dan ulangi sampai `more: false`.
2. Kirim perubahan lokal dalam beberapa bagian, paling banyak 1.000 materi dan sekitar 8 MB per permintaan. Kirim `service` dan `services` (paling banyak 100 per permintaan) di bagian terakhir, setelah semua materi yang disebutnya terkirim. Materi yang dihapus atau tidak terkirim karena terlalu besar tidak disebut.
3. Kirim catatan galeri (paling banyak 200 per permintaan) dalam permintaan tersendiri, setelah materi, dan hanya untuk berkas yang sudah selesai diunggah. Dengan begitu, penolakan galeri (`409`, `413`, `422`) tidak menahan materi.
4. Tandai materi lokal sebagai sudah terkirim hanya setelah server menjawab `200`.

### Aturan bentrok

- Materi: `updated_at` yang lebih besar menang. Bila sama, versi server dipertahankan. `created_at` pertama yang diterima server tetap dipakai.
- Susunan utama dan latar: diputuskan dengan cara yang sama, masing-masing sebagai satu kesatuan.
- Susunan tersimpan: per susunan, seperti materi (nama dan isinya sebagai satu kesatuan). Dua komputer yang membuat susunan dengan nama sama mendapat dua susunan bernama sama.
- Materi yang dihapus tetap disebut di susunan di server. Aplikasi melepasnya dari semua susunan saat menerima tanda hapusnya.
- Latar di galeri: per nama berkas, tanpa membedakan huruf besar dan kecil. Lihat [Latar gambar dan video](#latar-gambar-dan-video).
- Waktu lebih dari 10 menit di depan jam server diganti dengan waktu server, supaya satu komputer dengan jam salah tidak selalu menang. Versi yang sudah dikoreksi dikirim balik di jawaban.

## Latar gambar dan video

Sejak 0.9, gambar dan video latar ikut tersimpan di akun. Setiap profil punya **galeri**: daftar latar menurut nama berkas, misalnya `Natal.mp4`. Materi dan latar umum menyebut latar dengan nama itu. Berkasnya sendiri diunggah terpisah, ditandai dengan SHA-256 isinya, dan disimpan di disk server.

### Catatan galeri

```json
{"name": "Natal.mp4", "sha256": "9f86d0…", "size": 48211000,
 "created_at": 1763550000000, "updated_at": 1763550000000, "deleted_at": null}
```

- `name`: nama berkas di folder `backgrounds/` profil, dengan ekstensi huruf kecil: `.jpg`, atau `.mp4`, `.m4v`, `.mov`, `.wmv`, `.mpg`, `.mpeg`, `.avi`. Nama dibandingkan tanpa membedakan huruf besar dan kecil, sama seperti di Windows.
- `sha256` dan `size`: isi berkas. Latar yang diganti dengan berkas lain tetap memakai nama yang sama, dengan `sha256` baru dan `updated_at` lebih besar.
- `created_at`: membedakan dua latar berbeda yang kebetulan diberi nama sama di dua komputer.
- `deleted_at`: tanda hapus. Catatan latar yang dihapus tetap menyimpan nama, waktu, dan berkas terakhirnya.

### Aturan galeri

- **Latar yang sama** (`created_at` sama): `updated_at` yang lebih besar menang, seperti materi.
- **Nama yang sudah dipakai latar lain** (`created_at` berbeda):
  - Kiriman yang berupa tanda hapus kalah. Server mengirim balik latarnya.
  - Isi yang sama (`sha256` sama) dianggap satu latar. Perangkat memakai catatan server.
  - Latar di server yang sudah dihapus boleh diganti latar baru dengan nama itu.
  - Selain itu ditolak dengan `409 background_name_taken`. Aplikasi lalu memberi latarnya nama lain, misalnya `Natal (2).mp4`, mengubah materi dan latar umum yang belum terkirim supaya ikut nama baru, lalu menarik latar dari server.
- **Berkas harus sudah diunggah** oleh akun ini sebelum catatan dengan berkas baru diterima. Bila belum, kiriman ditolak dengan `422 blob_missing`, dan `field` menunjuk `backgrounds[i]`.
- **Satu profil** paling banyak 2.000 latar yang belum dihapus (`422 backgrounds_full`).

### Latar materi dan latar umum

`items[].background` dan `settings.background_image` memakai tiga keadaan:

| Kiriman | Arti di server |
|---|---|
| Field tidak ada | Pertahankan latar yang tersimpan. Aplikasi sebelum 0.9 tidak mengirim field ini, jadi latar yang dipilih di 0.9 tidak terhapus. |
| `null` | Tanpa latar gambar atau video. |
| Nama berkas | Latar dari galeri profil. |

Server memeriksa bentuk nama (seperti `name` di catatan galeri), tetapi tidak memeriksa apakah nama itu ada di galeri. Latar bisa dipilih sebelum catatan galerinya sampai. Aplikasi menunggu berkasnya diunduh, dan sementara itu memakai latar umum atau warna.

### Mengunggah berkas

Unggahan dipecah menjadi beberapa potongan dan bisa dilanjutkan setelah terputus.

1. `POST /v1/blobs` dengan `{"sha256", "size", "kind"}`. `kind` bernilai `image` atau `video`. Jawabannya `{"received", "complete"}`, yaitu jumlah byte yang sudah diterima server dan apakah berkas sudah lengkap. Berkas yang sudah pernah diunggah akun ini langsung `complete: true`, tanpa diunggah lagi.
2. `PUT /v1/blobs/{sha256}?offset=<received>` dengan isi potongan apa adanya (`application/octet-stream`). Satu potongan paling besar 8 MB, dan aplikasi memakai 4 MiB. `offset` harus sama dengan yang sudah diterima server. Bila berbeda, jawabannya `409 offset_mismatch`; mulai lagi dari `POST /v1/blobs`. Jawabannya juga `{"received", "complete"}`.
3. Potongan pertama harus terlihat seperti JPEG atau video yang didukung. Setelah potongan terakhir, server memeriksa SHA-256. Bila berbeda, unggahan dibuang dan server menjawab `422 validation_failed` dengan `field: "sha256"`.
4. Setelah `complete: true`, kirim catatan galerinya lewat sinkron.

Berkas disimpan per akun dan per SHA-256, jadi gambar yang sama di beberapa profil satu akun hanya disimpan sekali. Unggahan yang tidak selesai atau tidak dipakai latar mana pun dibuang setelah 48 jam. Berkas latar yang dihapus dibuang setelah 30 hari.

### Ruang penyimpanan

- Setiap akun mendapat **10 GB** (`BACKGROUND_QUOTA_GB` di server). Hitungannya mencakup berkas yang dipakai latar yang belum dihapus, unggahan yang belum selesai, dan berkas yang diunggah atau dipakai dalam 48 jam terakhir. Berkas latar yang sudah dihapus tidak dihitung.
- Bila ruangnya penuh, `POST /v1/blobs` dijawab `422 storage_full`.
- Bila disk server tinggal kurang dari `STORAGE_MIN_FREE_GB` (bawaan 20 GB) setelah unggahan itu, server menjawab `507 server_full`.
- Gambar paling besar 40 MB dan video 500 MB (`413 file_too_large`), sama dengan batas di aplikasi.

### Mengunduh berkas

`GET /v1/profiles/{id}/backgrounds/{sha256}` mengirim berkas latar yang belum dihapus di galeri profil itu, dari akun mana pun yang mengunggahnya. Endpoint ini menerima `Range`, jadi video besar bisa diunduh per bagian dan dilanjutkan setelah terputus. Aplikasi meminta 4 MiB per permintaan. Bila latarnya sudah dihapus atau tidak ada, jawabannya `404 background_not_found`.

### Batas

| Hal | Batas |
|---|---|
| Nama profil | 40 karakter |
| Judul materi | 1.000 karakter |
| Isi materi | 1 MB (UTF-8) |
| Materi per permintaan sinkron | 1.000 |
| Ukuran permintaan sinkron | 16 MB (permintaan lain 1 MB) |
| Susunan ibadah (utama dan tersimpan) | 1.000 baris |
| Nama susunan tersimpan | 40 karakter |
| Susunan tersimpan per permintaan sinkron | 100 |
| Susunan tersimpan per profil | 1.000 di server; aplikasi membatasi 100 |
| Warna latar | 0–15 |
| Catatan galeri per permintaan sinkron | 200 |
| Latar per profil | 2.000 |
| Berkas latar | gambar 40 MB, video 500 MB |
| Potongan unggahan | 8 MB; aplikasi memakai 4 MiB |
| Ruang latar per akun | 10 GB (`BACKGROUND_QUOTA_GB`) |
| Profil milik satu akun | 100 |
| Satu halaman jawaban | 1.000 materi atau sekitar 4 MB |

Materi yang melewati batas ditolak bersama seluruh permintaan (`422`), jadi aplikasi perlu memeriksa batas ini sebelum mengirim dan memberi tahu pengguna materi mana yang terlalu besar. Sejak 0.9 seluruh permintaan yang ditolak juga tidak mengubah apa pun di server, termasuk materi yang dikirim bersama susunan yang menyebut materi tak dikenal.

Judul dan isi juga harus UTF-8 yang sah dan tidak boleh berisi karakter NUL. Pesan galatnya menyebut "karakter yang tidak sah", bukan ukuran. Aplikasi membuang karakter kontrol selain baris baru dan tab sebelum menyimpan dan sebelum mengirim. Karakter seperti itu, misalnya NUL di lirik EasyWorship 7, tidak tampil di layar.

## Di aplikasi Lentera

Logika sinkron ada di `crates/lentera-core/src/sync/`: `Engine` menjalankan satu putaran sebagai urutan permintaan, dan klien HTTP (`HttpApi`) hanya ikut dengan fitur `http`. Tampilan dan alurnya ada di `crates/lentera-app/src/akun.rs`.

### Alamat server

- Dibaca saat build dari variabel environment `LENTERA_SERVER`. Workflow rilis mengambilnya dari variabel repositori dengan nama yang sama, dan sejak 0.7.0 berhenti bila variabel itu kosong.
- Bila kosong, layar masuk dan sinkron tidak aktif dan Lentera berjalan seperti 0.6.0.
- Untuk uji, `lentera.exe --server http://127.0.0.1:8310` memakai server lain, dan `--server ""` mematikannya.
- Uji alur UI (`--ui-smoke-test`) hanya memakai server bila `--server` diberikan.

### Masuk

- Selama folder data belum punya `akun.json`, jendela **Masuk ke Lentera** muncul sebelum layar operator: email, lalu kode 6 digit.
- Bila server tidak terjangkau (offline atau `5xx`) dan folder data sudah berisi profil, ada tombol **Buka tanpa masuk untuk sementara**. Lentera lalu terbuka dengan status **Belum masuk**. Tanpa data lokal, tombol ini tidak ada.
- **Folder data kosong:** setelah masuk, profil akun diunduh dulu (langkah "Menyiapkan profil") sebelum folder data dibuka, supaya Profil utama contoh tidak ikut terkirim. Akun yang belum punya profil mendapat Profil utama baru, yang lalu dikirim ke akun.
- **Folder data yang sudah berisi** langsung dibuka, dan semua profilnya ditambahkan ke akun pada sinkron pertama. Profil dari server yang namanya sudah dipakai profil lokal diberi akhiran " (2)", " (3)", dan seterusnya.
- **Masuk lagi** (setelah `401`) harus memakai akun yang sama. Akun lain ditolak, dan sesi barunya langsung diakhiri.
- **Keluar dari akun** menghapus token dan `akun.json`, mengakhiri sesi di server, lalu menutup Lentera. Data profil tetap ada.

### Penyimpanan

- **Token sesi:** di Windows Credential Manager / macOS Keychain, dengan layanan `Lentera` dan nama `{server}|{folder data}`. Karena itu folder data uji (`--data-dir`) tidak memakai sesi folder utama.
- **`akun.json` di folder data:** alamat server, id dan email akun, serta daftar profil yang dihapus di perangkat ini. Token tidak disimpan di sini.
- **`library.db`:** catatan sinkron per profil ada di tabel `synced` (materi dan susunan tersimpan, menurut `uid`) dan kunci `meta` `sync_*`. Susunan tersimpan ada di tabel `services` dan `service_items`, dan susunan yang sedang dipakai di kunci `meta` `active_service`. Catatan galeri latar ada di tabel `background_files`. Semuanya tambahan pada skema 2, jadi profil tetap bisa dibuka Lentera 0.5 sampai 0.8; versi itu hanya melihat Susunan utama.
- **Unduhan latar yang belum selesai:** `backgrounds/.unduh/<sha256>.part` di folder profil. Berkas ini dipindah ke galeri setelah SHA-256-nya cocok.

### Kapan sinkron berjalan

- Saat aplikasi dibuka, lalu setiap 30 detik.
- Setelah profil diganti namanya, dibuka, atau dihapus.
- Saat pengguna menekan **Sinkron sekarang**.

Permintaan HTTP berjalan di thread lain. Basis data hanya diubah di thread tampilan, dan perubahan disimpan dulu sebelum setiap permintaan. Bila sinkron mengubah profil yang sedang dibuka, pustaka, susunan, dan latarnya dibaca ulang. Slide yang sedang tayang tidak berubah.

### Memindahkan berkas latar

Berkas latar dipindahkan oleh `Transfers` (`crates/lentera-core/src/sync/transfer.rs`), terpisah dari sinkron. Pemindahan dimulai setelah setiap sinkron dan setelah latar ditambahkan, lalu berjalan satu langkah kecil per kali di thread lain:

1. Periksa folder `backgrounds/` setiap profil sekali per putaran. Berkas baru dicatat, berkas yang diganti di luar Lentera dihitung ulang, dan berkas yang hilang diunduh lagi. Pemeriksaan ini tidak berjalan di thread tampilan, supaya video di proyektor tidak tersendat.
2. Hitung SHA-256 satu berkas.
3. Unggah satu potongan 4 MiB. Profil yang hanya bisa dilihat akun ini (`viewer`) tidak mengunggah.
4. Unduh satu potongan 4 MiB. Profil yang sedang dibuka didahulukan.

Setelah satu berkas selesai diunggah, sinkron berikutnya mengirim catatan galerinya. Hanya profil yang tersambung ke akun ini dan sudah menerima galeri dari server yang ikut. **Semua latar diunduh otomatis.**

Selama video diputar di proyektor, pemindahan menunggu dan diperiksa lagi setiap 5 detik. Kemajuannya tampil di menu akun, misalnya "Mengunduh latar Natal: 12 MB dari 48 MB". Latar yang belum selesai diunduh tampil di galeri sebagai ubin **Mengunduh…**. Pilihan latar itu tetap dipertahankan; sementara itu proyektor memakai latar umum atau warna.

**Nama sama, isi berbeda.** Bila dua komputer menambahkan latar dengan nama yang sama sebelum sempat sinkron:

- isi yang sama menjadi satu latar;
- isi berbeda membuat latar yang datang belakangan diberi nama lain, misalnya `Natal (2).jpg`. Materi dan latar umum di komputer itu ikut nama baru.

Gambar paling besar 16 MB dengan ukuran sama dibandingkan isinya saat itu juga. Video dibandingkan setelah SHA-256-nya selesai dihitung.

**Profil dari sebelum 0.9.** Pada sinkron pertama dengan server yang menyimpan latar, latar lokal digabung dengan galeri server. Materi dan latar umum yang latarnya belum diketahui server dikirim lagi, supaya pilihannya ikut tersimpan.

### Status

Tombol akun di bilah atas menampilkan salah satu status ini:

- **Menyinkron…** (hanya bila putaran berjalan lebih dari 0,8 detik)
- **Tersinkron**
- **Offline**
- **Menunggu** (`429`)
- **Masuk lagi** (`401`)
- **Perlu perhatian**
- **Sinkron gagal**
- **Belum masuk**

Jam komputer yang berbeda lebih dari 5 menit dari `server_time` diperingatkan di menu akun.

### Profil yang dihapus

- **Dihapus di perangkat ini:** dicatat di `akun.json`. Profil itu tidak diunduh lagi, dan dihapus di server bila akun ini pemiliknya.
- **Dihapus pemiliknya di server (`410`) atau tidak bisa diakses lagi (`404`):** profil tetap ada di komputer ini tetapi tidak disinkron lagi. Statusnya **Perlu perhatian** sampai profil itu dihapus lewat **Pilih profil**.

### Belum ikut sinkron

- Pilihan monitor dan susunan yang sedang dipakai, karena itu milik perangkat.
- Alkitab yang diimpor (`alkitab.db`), termasuk **Terakhir dibuka**.

## Kesalahan

Setiap kesalahan berbentuk `{"error": {"code": "...", "message": "...", "field": "..."}}`. `message` berbahasa Indonesia dan boleh ditampilkan apa adanya.

| Status | `code` | Tindakan aplikasi |
|---|---|---|
| 400 | `bad_request` | Bug di aplikasi; catat. |
| 401 | `unauthorized` | Minta login lagi; tetap pakai data lokal. |
| 403 | `read_only`, `owner_only`, `account_disabled` | Tampilkan pesan. |
| 404 | `profile_not_found`, `not_found` | Profil tidak ada atau akun ini bukan anggotanya. |
| 404 | `blob_not_found` | Unggahan belum dimulai atau sudah kedaluwarsa. Mulai lagi dari `POST /v1/blobs`. |
| 404 | `background_not_found` | Latar sudah dihapus atau berkasnya tidak ada. Tarik galeri lagi. |
| 409 | `cursor_ahead` | Server lebih lama daripada perangkat, misalnya setelah server dipulihkan dari cadangan. Ubah cursor ke 0 dan kirim ulang semua materi lokal. |
| 409 | `profile_taken`, `profile_busy` | Id profil bentrok; buat id baru atau coba lagi. |
| 409 | `background_name_taken` | Beri latar di sini nama lain, lalu tarik galeri. |
| 409 | `offset_mismatch` | Tanyakan lagi posisi unggahan lewat `POST /v1/blobs`. |
| 410 | `profile_deleted` | Profil dihapus pemiliknya. Simpan sebagai profil lokal yang tidak disinkron lagi, lalu beri tahu pengguna. |
| 413 | `request_too_large`, `file_too_large` | Pecah kiriman jadi lebih kecil; berkas latar yang terlalu besar tidak diunggah. |
| 422 | `validation_failed`, `service_unknown_item`, `services_full`, `backgrounds_full`, `code_expired`, `invalid_code`, `too_many_attempts`, `profile_limit` | Tampilkan pesan; `field` menunjuk bagian yang salah. |
| 422 | `blob_missing` | Unggah berkasnya lagi, lalu kirim catatan galerinya. |
| 422 | `storage_full` | Ruang latar akun penuh. Hentikan unggahan sampai ada latar yang dihapus; unduhan tetap jalan. |
| 429 | `rate_limited` | Tunggu sesuai header `Retry-After`. |
| 503 | `mail_failed` | Email kode gagal; coba lagi nanti. |
| 503 | `storage_unavailable` | Server ini belum menyimpan latar. Hentikan pemindahan berkas. |
| 507 | `server_full` | Disk server hampir penuh. Hentikan unggahan dan coba lagi nanti. |

## Belum ada

- Mengundang anggota dan mengatur peran.
- Daftar sesi per perangkat dan keluar dari semua perangkat.
- Login Google.
- Melihat pemakaian ruang latar akun di aplikasi.
- Memilih latar yang tidak diunduh ke komputer tertentu.
- Sinkron Alkitab yang diimpor.
- Deploy otomatis dari GitHub Actions. Deploy masih dijalankan manual dengan [`server/deploy/deploy.sh`](../server/deploy/README.md).
- Cadangan database dan berkas latar ke luar server.
