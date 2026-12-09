//! Lentera dengan tampilan Slint untuk Windows dan macOS.
//!
//! Data, susunan ibadah, dan penyimpanan ada di `lentera-core`. Berkas ini
//! menghubungkan data itu ke tampilan di `ui/app.slint`: jendela operator dan
//! jendela proyektor.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod akun;
#[cfg(windows)]
mod dialog_guard;
mod latar_easyworship;
mod update;
mod video;

use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    ffi::OsString,
    path::{Path, PathBuf},
    rc::{Rc, Weak},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

use lentera_core::background::{self, Added, Picture};
use lentera_core::bible::{self, Bible, ImportedBible, Lookup, Packing, Translation};
use lentera_core::easyworship;
use lentera_core::sync::MAX_SERVICE_ITEMS;
use lentera_core::{
    Cursor, DEFAULT_PROFILE_NAME, DELETED_PROFILES_DIR, DataLock, Item, Kind, LOCK_FILE, Library,
    MAIN_SERVICE_NAME, Opened, Slide, SongImport, Step, Store, default_data_dir, profiles,
    remove_profile, rename_profile, split_slides,
};
use rfd::{MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
use slint::winit_030::{WinitWindowAccessor, winit};
use slint::{
    CloseRequestResponse, ComponentHandle, Image, Model, ModelRc, Rgb8Pixel, Rgba8Pixel,
    SharedPixelBuffer, SharedString, Timer, TimerMode, VecModel,
};
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::monitor::MonitorHandle;
use winit::window::Fullscreen;

slint::include_modules!();

const VERSION: &str = env!("CARGO_PKG_VERSION");
const SAVE_DELAY: Duration = Duration::from_millis(1500);
const SAVED: &str = "Tersimpan otomatis";
/// Jumlah warna lingkaran profil (`Theme.avatar` di app.slint).
const PROFILE_TONES: u32 = 6;

struct Args {
    data_dir: Option<PathBuf>,
    update_source: Option<String>,
    /// Alamat server akun, mengganti alamat bawaan rilis.
    server: Option<String>,
    smoke: bool,
    /// Argumen asli, dipakai lagi saat Lentera dibuka ulang setelah pembaruan.
    raw: Vec<OsString>,
}

fn parse_args() -> Args {
    let raw: Vec<OsString> = std::env::args_os().skip(1).collect();
    let mut args = Args {
        data_dir: None,
        update_source: None,
        server: None,
        smoke: false,
        raw: raw.clone(),
    };
    let mut items = raw.iter();
    while let Some(arg) = items.next() {
        match arg.to_str() {
            Some("--data-dir") => args.data_dir = items.next().map(PathBuf::from),
            Some("--update-source") => {
                args.update_source = items.next().map(|v| v.to_string_lossy().into_owned())
            }
            Some("--server") => {
                args.server = items.next().map(|v| v.to_string_lossy().into_owned())
            }
            Some("--ui-smoke-test") => args.smoke = true,
            _ => {}
        }
    }
    args
}

fn kind_label(kind: Kind) -> &'static str {
    match kind {
        Kind::Song => "Lirik",
        Kind::Verse => "Ayat",
    }
}

fn item_meta(item: &Item) -> String {
    format!("{} · {} slide", kind_label(item.kind), item.slide_count())
}

/// Keterangan di samping label jenis, di atas judul materi terpilih. Urutan
/// di susunan ditambahkan oleh tampilan.
fn current_meta(item: &Item) -> String {
    if Library::is_scratch(item.id) {
        format!("{} slide · belum di pustaka", item.slide_count())
    } else {
        format!("{} slide", item.slide_count())
    }
}

/// Galeri latar sepanjang ini punya kotak cari (`bg-total >= 8` di app.slint).
const BG_SEARCH_MIN: usize = 8;

/// Nama warna latar umum, urutannya sama dengan `Theme.slide-names`.
const SLIDE_NAMES: [&str; 3] = ["Gelap", "Biru malam", "Terang"];

/// Slide tanpa keterangan referensi; keterangan hanya untuk slide yang
/// tayang (lihat `refresh_live`).
fn tile(text: &str, verse: bool) -> SlideTile {
    SlideTile {
        text: text.into(),
        first: text.lines().next().unwrap_or_default().into(),
        lines: text.lines().count().max(1) as i32,
        chars: text.lines().map(|l| l.chars().count()).max().unwrap_or(0) as i32,
        caption: SharedString::new(),
        verse,
    }
}

fn tiles(slides: &[String], verse: bool) -> Vec<SlideTile> {
    slides.iter().map(|s| tile(s, verse)).collect()
}

/// Huruf pertama nama profil, untuk lingkaran inisial.
fn profile_initial(name: &str) -> String {
    name.chars()
        .find(|c| c.is_alphanumeric())
        .map_or_else(|| "?".into(), |c| c.to_uppercase().collect())
}

/// Warna lingkaran profil. Diambil dari id, jadi tetap sama walau namanya diganti.
fn profile_tone(id: &str) -> i32 {
    let hash = id.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    (hash % PROFILE_TONES) as i32
}

/// Angka dengan titik ribuan: 31102 → "31.102".
fn count(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// Tulisan baku referensi Alkitab bila teks pencarian berupa referensi
/// lengkap dengan pasal: "yoh 3:16" → "Yohanes 3:16". Nama kitab saja
/// tidak dihitung, supaya pencarian lagu biasa tidak terganggu.
fn reference_label(text: &str) -> Option<String> {
    bible::parse_reference(text)
        .ok()
        .filter(|r| !r.spans.is_empty())
        .map(|r| r.label())
}

/// Usulan singkatan terjemahan dari nama berkas: "TB.xml" → "TB",
/// "Alkitab BIMK.xml" → "BIMK", "terjemahan-baru.xml" → "TB".
fn suggest_code(stem: &str) -> String {
    let words: Vec<&str> = stem
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let upper = words.iter().find(|w| {
        w.chars().count() <= 6 && w.chars().all(|c| c.is_uppercase() || c.is_ascii_digit())
    });
    match (upper, words.as_slice()) {
        (Some(word), _) => (*word).to_owned(),
        (None, [word]) if word.chars().count() <= 8 => word.to_uppercase(),
        _ => words
            .iter()
            .filter_map(|w| w.chars().next())
            .take(8)
            .collect::<String>()
            .to_uppercase(),
    }
}

fn ui_id(id: u64) -> i32 {
    i32::try_from(id).unwrap_or(-1)
}

/// Gambar dari inti Lentera untuk Slint.
fn to_image(picture: Picture) -> Image {
    let buffer = SharedPixelBuffer::<Rgb8Pixel>::clone_from_slice(
        &picture.rgb,
        picture.width,
        picture.height,
    );
    Image::from_rgb8(buffer)
}

/// Nama latar tanpa ekstensi, untuk ditampilkan.
fn background_label(name: &str) -> &str {
    background::label(name)
}

/// Nomor baris `new` yang berbeda dari `old`, bila keduanya memuat baris yang
/// sama menurut `key`, dalam urutan yang sama. `None` bila ada baris yang
/// bertambah, berkurang, atau pindah tempat.
fn changed_rows<T: PartialEq, K: PartialEq>(
    old: &[T],
    new: &[T],
    key: impl Fn(&T) -> K,
) -> Option<Vec<usize>> {
    if old.len() != new.len() || old.iter().zip(new).any(|(a, b)| key(a) != key(b)) {
        return None;
    }
    Some(
        old.iter()
            .zip(new)
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(i, _)| i)
            .collect(),
    )
}

/// Mengisi `model` dengan `rows`. Bila barisnya tetap sama (lihat
/// `changed_rows`), hanya baris yang berubah yang diganti. Mengganti seluruh
/// model membuat Slint membuat ulang semua elemennya: klik yang sedang ditekan
/// hilang, dan sorotan arahan tetikus padam.
fn update_rows<T: Clone + PartialEq + 'static, K: PartialEq>(
    model: &VecModel<T>,
    rows: Vec<T>,
    key: impl Fn(&T) -> K,
) {
    let old: Vec<T> = model.iter().collect();
    match changed_rows(&old, &rows, key) {
        Some(changed) => {
            for i in changed {
                model.set_row_data(i, rows[i].clone());
            }
        }
        None => model.set_vec(rows),
    }
}

/// Ukuran dan waktu ubah berkas. Berkas yang diganti, misalnya diunduh lagi
/// atau ditimpa di luar Lentera, dikenali dari sini.
type Stamp = (u64, std::time::SystemTime);

fn file_stamp(path: &Path) -> Option<Stamp> {
    let meta = std::fs::metadata(path).ok().filter(|meta| meta.is_file())?;
    Some((meta.len(), meta.modified().ok()?))
}

/// Membuat gambar diam video latar `name` dari videonya. Dijalankan di thread
/// lain (lihat `App::make_posters`): membuka video butuh sepersekian detik,
/// lebih lama di komputer yang lemah. Mengembalikan juga ukuran dan waktu ubah
/// berkas yang dibuka (lihat `Posters::failure`). Gambar diam dari berkas yang
/// diganti atau dihapus selama dibuka tidak disimpan.
fn make_poster(profile_dir: &Path, name: &str) -> (Option<Stamp>, Result<(), String>) {
    let file = background::folder(profile_dir).join(name);
    let stamp = file_stamp(&file);
    let replaced = || {
        Err(format!(
            "Video latar {} diganti selama dibuka.",
            background_label(name)
        ))
    };
    let result = background::video_path(profile_dir, name)
        .and_then(|path| video::poster(&path))
        .and_then(|poster| {
            if file_stamp(&file) != stamp {
                return replaced();
            }
            background::save_poster(profile_dir, name, &poster)?;
            // Berkas bisa diganti selagi gambar diamnya disimpan, misalnya
            // unduhan versi baru yang membuang gambar diam lama sebelum yang
            // ini tertulis. Gambar diam isi lama itu dibuang lagi.
            if file_stamp(&file) != stamp {
                background::forget_previews(profile_dir, name);
                return replaced();
            }
            Ok(())
        });
    (stamp, result)
}

/// Video untuk uji alur (`--ui-smoke-test`), dari variabel LENTERA_SMOKE_VIDEO.
fn smoke_video() -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os("LENTERA_SMOKE_VIDEO")?);
    (video::SUPPORTED && path.is_file()).then_some(path)
}

/// Nama berkas di uji alur yang bernama video tetapi bukan video.
const SMOKE_BROKEN_VIDEO: &str = "Rusak.mp4";
/// Latar uji alur yang dianggap masih diunduh: berkasnya tidak pernah ada.
const SMOKE_COMING: &str = "Belum Diunduh.jpg";

/// Nama video latar kedua di uji alur: salinan video `first`.
fn smoke_second_video(first: &str) -> String {
    let ext = first.rsplit_once('.').map_or("mp4", |(_, ext)| ext);
    format!("Video kedua.{ext}")
}

/// Menambahkan satu gambar atau video ke latar profil. Dijalankan di thread
/// lain: memperkecil foto atau membuka video butuh waktu di PC lemah.
fn add_background_file(profile_dir: &Path, path: &Path) -> Result<Added, String> {
    if !background::is_video_file(path) {
        return background::add(profile_dir, path);
    }
    match video::poster(path) {
        Ok(poster) => background::add_video(profile_dir, path, &poster),
        Err(e) => add_padded_mpeg(profile_dir, path).unwrap_or(Err(e)),
    }
}

/// Windows menolak MPG kecil tanpa suara (lihat [`background::padded_mpeg`]).
/// Salinan berpadding ditulis ke folder sementara dengan nama yang sama,
/// dicoba dibuka, lalu ditambahkan sebagai latar. `None` bila berkas itu
/// bukan MPG seperti itu atau salinannya tetap tidak bisa dibuka; pesan
/// galat aslinya yang dipakai.
fn add_padded_mpeg(profile_dir: &Path, path: &Path) -> Option<Result<Added, String>> {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    if !video::SUPPORTED {
        return None;
    }
    let bytes = background::padded_mpeg(path).ok()??;
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("lentera-mpg-{}-{n}", std::process::id()));
    let copy = dir.join(path.file_name()?);
    let result = std::fs::create_dir_all(&dir)
        .and_then(|()| std::fs::write(&copy, bytes))
        .ok()
        .and_then(|()| video::poster(&copy).ok())
        .map(|poster| background::add_video(profile_dir, &copy, &poster));
    let _ = std::fs::remove_dir_all(&dir);
    result
}

/// "Monitor 2" di tombol status proyektor; kosong bila monitor tidak terbaca.
fn projector_label(index: usize, count: usize) -> String {
    if index < count {
        format!("Monitor {}", index + 1)
    } else {
        String::new()
    }
}

fn ui_index(index: Option<usize>) -> i32 {
    index.and_then(|i| i32::try_from(i).ok()).unwrap_or(-1)
}

fn dialog(
    parent: Option<&slint::Window>,
    level: MessageLevel,
    title: &str,
    text: &str,
    buttons: MessageButtons,
) -> MessageDialogResult {
    let mut message = MessageDialog::new()
        .set_level(level)
        .set_title(title)
        .set_description(text)
        .set_buttons(buttons);
    if let Some(window) = parent {
        message = message.set_parent(&window.window_handle());
    }
    // Kotak pesan yang dibuka saat jendela masih perlu digambar ulang (misalnya
    // tepat setelah menu sembulan ditutup) tidak tampil sendiri.
    #[cfg(windows)]
    let _guard = dialog_guard::DialogGuard::start(title);
    message.show()
}

struct State {
    library: Library,
    /// Basis data profil yang sedang dibuka.
    store: Store,
    /// Materi yang terbuka di tengah (dan di editor).
    selected: Option<u64>,
    /// Baris susunan yang terpilih, bila materi dibuka dari susunan.
    selected_service: Option<usize>,
    /// Slide pratinjau.
    page: usize,
    /// Salinan slide yang sedang tayang; mengedit materi tidak mengubahnya.
    live: Option<Slide>,
    live_service: Option<usize>,
    blackout: bool,
    fullscreen: bool,
    output_visible: bool,
    /// Editor punya perubahan yang belum disimpan.
    dirty: bool,
    editing: bool,
    /// Hasil pencarian pustaka yang sedang tampil.
    filtered: Vec<u64>,
}

/// Tab Alkitab.
#[derive(Default)]
struct BibleState {
    /// `alkitab.db`, dibuka saat tab Alkitab pertama kali dipakai.
    db: Option<Bible>,
    translations: Vec<Translation>,
    /// Hasil referensi terakhir yang berhasil.
    lookup: Option<Lookup>,
    /// Baris daftar ayat tempat Shift+klik dimulai.
    anchor: Option<usize>,
    /// Berkas yang sudah dibaca dan menunggu disimpan, beserta nama berkasnya.
    pending: Option<(ImportedBible, String)>,
    scroll_serial: i32,
    /// Ayat yang tampil di tengah: judul materi, isi, dan keterangan
    /// (terjemahan, jumlah ayat dan slide) tanpa letaknya di pustaka.
    shown: Option<(String, String, String)>,
    /// Saat kitab diklik di daftar kitab, selama belum ada pencarian lain
    /// sesudahnya (lihat `BOOK_DOUBLE_CLICK`).
    book_clicked: Option<Instant>,
}

/// Daftar ayat tampil di tempat daftar kitab begitu kitab diklik, jadi klik
/// kedua dari klik ganda pada kitab jatuh di sebuah ayat. Selama waktu ini
/// klik ayat diabaikan, supaya ayat itu tidak ikut terpilih.
const BOOK_DOUBLE_CLICK: Duration = Duration::from_millis(500);

/// Gambar latar yang sedang ditambahkan di thread lain.
struct Adding {
    results: mpsc::Receiver<Result<Added, String>>,
    /// Profil dan sasaran galeri saat penambahan dimulai (lihat
    /// `App::bg_target`). Satu gambar yang ditambahkan langsung dipakai di sana.
    profile: String,
    target: Option<u64>,
    total: usize,
    added: Vec<String>,
    existing: Vec<String>,
    failed: Vec<String>,
}

impl Adding {
    fn done(&self) -> usize {
        self.added.len() + self.existing.len() + self.failed.len()
    }
}

/// Gambar diam video latar yang dibuat di thread lain (lihat
/// `App::make_posters`).
#[derive(Default)]
struct Posters {
    /// Satu video sedang dibuka di thread lain.
    busy: bool,
    /// Video profil yang sedang dibuka yang gambar diamnya tidak bisa dibuat
    /// di komputer ini, menurut namanya dalam huruf kecil. Tidak dicoba lagi
    /// selama berkasnya sama, sampai profil dibuka lagi. Dilupakan setelah
    /// gambar diamnya berhasil dibuat, berkasnya diunduh lagi, atau dihapus.
    failed: HashMap<String, PosterFailure>,
}

struct PosterFailure {
    /// Berkas yang dicoba (lihat `make_poster`).
    stamp: Option<Stamp>,
    error: String,
    at: Instant,
}

impl Posters {
    /// Gambar diam video `name` tidak bisa dibuat dari berkas `stamp`.
    fn fail(&mut self, name: &str, stamp: Option<Stamp>, error: String) {
        let at = Instant::now();
        self.failed
            .insert(name.to_lowercase(), PosterFailure { stamp, error, at });
    }

    /// Video `name` pernah gagal dicoba, mungkin dengan berkas yang lain.
    fn tried(&self, name: &str) -> bool {
        self.failed.contains_key(&name.to_lowercase())
    }

    /// Melupakan kegagalan video `name`.
    fn forget(&mut self, name: &str) {
        self.failed.remove(&name.to_lowercase());
    }

    /// Video `name` baru saja gagal dicoba. Bila berkasnya sudah berubah,
    /// berkas itu mungkin masih ditulis, misalnya sedang disalin.
    fn tried_lately(&self, name: &str) -> bool {
        self.failed
            .get(&name.to_lowercase())
            .is_some_and(|failure| failure.at.elapsed() < POSTER_PAUSE)
    }

    /// Pesan bila gambar diam video `name` di folder latar `folder` tidak bisa
    /// dibuat. Bila berkasnya sudah berubah sejak dicoba, videonya dicoba lagi.
    fn failure(&self, folder: &Path, name: &str) -> Option<&str> {
        let failure = self.failed.get(&name.to_lowercase())?;
        (failure.stamp == file_stamp(&folder.join(name))).then_some(failure.error.as_str())
    }
}

/// Jeda pemeriksaan ulang saat gambar diam menunggu video di proyektor
/// selesai diputar.
const POSTER_PAUSE: Duration = Duration::from_secs(5);

/// Lanjutan pesan untuk video latar yang tidak bisa dibuka di komputer ini
/// tetapi tetap dipilih, karena profilnya tersambung ke akun.
const NOT_SHOWN_HERE: &str = "Latar ini tetap dipilih, tetapi tidak tampil di komputer ini.";

struct Smoke {
    step: u32,
    /// Berapa kali langkah ini sudah menunggu (lihat `App::retry`).
    waits: u32,
    checks: Vec<(String, bool)>,
    report: PathBuf,
    /// Akhir jeda pemutaran video (LENTERA_SMOKE_HOLD).
    hold_until: Option<Instant>,
    /// Profil uji dianggap tersambung ke akun (lihat `App::linked`). Uji alur
    /// tidak memakai akun maupun server.
    linked: bool,
    /// Latar yang dianggap sedang menunggu diunduh dari akun (lihat
    /// `App::download_queued`).
    queued: Option<String>,
}

/// Batas tunggu satu langkah uji, dalam detak 450 ms (sekitar 5 detik).
const SMOKE_MAX_WAITS: u32 = 12;

struct App {
    ui: MainWindow,
    output: OutputWindow,
    state: RefCell<State>,
    library_rows: Rc<VecModel<LibraryRow>>,
    service_rows: Rc<VecModel<ServiceRow>>,
    service_choices: Rc<VecModel<ServiceChoice>>,
    slide_tiles: Rc<VecModel<SlideTile>>,
    editor_tiles: Rc<VecModel<SlideTile>>,
    profile_cards: Rc<VecModel<ProfileCard>>,
    verse_rows: Rc<VecModel<VerseRow>>,
    background_tiles: Rc<VecModel<BackgroundTile>>,
    /// Gambar latar yang sedang dipakai (latar umum, materi terpilih, materi
    /// tayang), menurut namanya. Gambar lain dilepas dari memori.
    pictures: RefCell<HashMap<String, Image>>,
    /// Sasaran galeri latar: materi ini, atau latar umum bila `None`.
    bg_target: Cell<Option<u64>>,
    /// Gambar kecil daftar latar profil yang sedang dibuka.
    bg_thumbs: RefCell<HashMap<String, Image>>,
    /// Video latar yang sedang diputar di proyektor, menurut letak berkasnya.
    video: RefCell<Option<(PathBuf, video::Player)>>,
    /// Naik setiap kali video berganti atau berhenti; frame dari pemutar lama
    /// yang masih di jalan diabaikan.
    video_serial: Arc<AtomicU64>,
    /// Jumlah frame video yang sudah tampil di proyektor (untuk uji alur).
    video_frames: Arc<AtomicU64>,
    /// Gambar diam video yang sedang dibuat di thread lain, dan yang gagal.
    posters: RefCell<Posters>,
    /// Menunda gambar diam selama video diputar di proyektor.
    poster_timer: Timer,
    /// Galeri latar sudah pernah dibuka sejak Lentera dijalankan.
    gallery_shown: Cell<bool>,
    adding: RefCell<Option<Adding>>,
    adding_timer: Timer,
    /// Impor latar EasyWorship yang sedang berjalan.
    ew_task: RefCell<Option<latar_easyworship::EwTask>>,
    ew_timer: Timer,
    bible: RefCell<BibleState>,
    /// Folder data (berisi semua profil).
    data_dir: PathBuf,
    monitors: RefCell<Vec<MonitorHandle>>,
    save_timer: Timer,
    status_timer: Timer,
    smoke_timer: Timer,
    smoke: RefCell<Option<Smoke>>,
    /// Server akun, bila Lentera memakai akun.
    server: RefCell<Option<String>>,
    /// Akun yang masuk dan putaran sinkronnya.
    account: RefCell<Option<akun::Account>>,
    sync_timer: Timer,
    sync_busy_timer: Timer,
    /// Menunda pemindahan berkas latar selama video diputar.
    transfer_timer: Timer,
    /// Layar masuk lagi yang sedang terbuka.
    relogin: RefCell<Option<Rc<akun::Login>>>,
    /// Referensi ke diri sendiri untuk callback timer dan thread latar.
    me: Weak<App>,
    _lock: DataLock,
}

/// Menghubungkan callback Slint ke metode `App` lewat referensi lemah, supaya
/// `App` bisa dilepas saat aplikasi ditutup.
macro_rules! connect {
    ($app:ident . $comp:ident . $setter:ident, |$a:ident $(, $arg:ident)*| $body:expr) => {{
        let weak = Rc::downgrade(&$app);
        $app.$comp.$setter(move |$($arg),*| {
            if let Some($a) = weak.upgrade() {
                $body;
            }
        });
    }};
}

impl App {
    fn new(
        library: Library,
        store: Store,
        lock: DataLock,
        data_dir: PathBuf,
    ) -> Result<Rc<Self>, String> {
        let ui = MainWindow::new().map_err(|e| e.to_string())?;
        let output = OutputWindow::new().map_err(|e| e.to_string())?;
        let background = library.background as i32;
        let app = Rc::new_cyclic(|me| Self {
            ui,
            output,
            state: RefCell::new(State {
                library,
                store,
                selected: None,
                selected_service: None,
                page: 0,
                live: None,
                live_service: None,
                blackout: false,
                fullscreen: false,
                output_visible: false,
                dirty: false,
                editing: false,
                filtered: Vec::new(),
            }),
            library_rows: Rc::new(VecModel::default()),
            service_rows: Rc::new(VecModel::default()),
            service_choices: Rc::new(VecModel::default()),
            slide_tiles: Rc::new(VecModel::default()),
            editor_tiles: Rc::new(VecModel::default()),
            profile_cards: Rc::new(VecModel::default()),
            verse_rows: Rc::new(VecModel::default()),
            background_tiles: Rc::new(VecModel::default()),
            pictures: RefCell::default(),
            bg_target: Cell::default(),
            bg_thumbs: RefCell::default(),
            video: RefCell::default(),
            video_serial: Arc::default(),
            video_frames: Arc::default(),
            posters: RefCell::default(),
            poster_timer: Timer::default(),
            gallery_shown: Cell::default(),
            adding: RefCell::default(),
            adding_timer: Timer::default(),
            ew_task: RefCell::default(),
            ew_timer: Timer::default(),
            bible: RefCell::default(),
            data_dir,
            monitors: RefCell::default(),
            save_timer: Timer::default(),
            status_timer: Timer::default(),
            smoke_timer: Timer::default(),
            smoke: RefCell::default(),
            server: RefCell::default(),
            account: RefCell::default(),
            sync_timer: Timer::default(),
            sync_busy_timer: Timer::default(),
            transfer_timer: Timer::default(),
            relogin: RefCell::default(),
            me: me.clone(),
            _lock: lock,
        });
        let ui = &app.ui;
        ui.set_version(VERSION.into());
        ui.set_video_supported(video::SUPPORTED);
        ui.set_library(ModelRc::from(app.library_rows.clone()));
        ui.set_service(ModelRc::from(app.service_rows.clone()));
        ui.set_service_choices(ModelRc::from(app.service_choices.clone()));
        ui.set_slides(ModelRc::from(app.slide_tiles.clone()));
        ui.set_editor_slides(ModelRc::from(app.editor_tiles.clone()));
        ui.set_profiles(ModelRc::from(app.profile_cards.clone()));
        ui.set_bible_verses(ModelRc::from(app.verse_rows.clone()));
        ui.set_backgrounds(ModelRc::from(app.background_tiles.clone()));
        ui.set_bg_index(background);
        app.output.set_bg_index(background);
        app.apply_background();
        Ok(app)
    }

    fn connect(self: &Rc<Self>) {
        let app = self.clone();
        connect!(app.ui.on_search_changed, |a| a.search_changed());
        connect!(app.ui.on_search_accepted, |a| a.search_accepted());
        connect!(app.ui.on_filter_changed, |a, _filter| a.refresh_library());
        connect!(app.ui.on_select_library, |a, id| a.select_library(id));
        connect!(app.ui.on_activate_library, |a, id| {
            a.select_library(id);
            a.go_live()
        });
        connect!(app.ui.on_add_to_service, |a, id| a.add_to_service(id));
        connect!(app.ui.on_select_service, |a, index| a.select_service(index));
        connect!(app.ui.on_activate_service, |a, index| {
            a.select_service(index);
            a.go_live()
        });
        connect!(app.ui.on_move_service, |a, index, delta| a
            .move_service(index, delta));
        connect!(app.ui.on_remove_service, |a, index| a.remove_service(index));
        connect!(app.ui.on_use_service, |a, id| a.use_service(id));
        connect!(app.ui.on_service_form_open, |a, kind| a
            .service_form_open(kind));
        connect!(app.ui.on_service_form_submit, |a| a.service_form_submit());
        connect!(app.ui.on_service_delete, |a| a.service_delete());
        connect!(app.ui.on_select_slide, |a, page| a.select_slide(page));
        connect!(app.ui.on_activate_slide, |a, page| {
            a.select_slide(page);
            a.go_live()
        });
        connect!(app.ui.on_go_live, |a| a.go_live());
        connect!(app.ui.on_navigate, |a, forward| a.navigate(forward));
        connect!(app.ui.on_toggle_blackout, |a| a.toggle_blackout());
        connect!(app.ui.on_toggle_fullscreen, |a| a.toggle_fullscreen());
        connect!(app.ui.on_toggle_projector, |a| a.toggle_projector());
        connect!(app.ui.on_projector_menu_opened, |a| a.refresh_monitors());
        connect!(app.ui.on_escape, |a| a.escape());
        connect!(app.ui.on_monitor_changed, |a, index| a
            .monitor_changed(index));
        connect!(app.ui.on_background_changed, |a, index| a
            .background_changed(index));
        connect!(app.ui.on_show_backgrounds, |a| a.show_backgrounds(None));
        connect!(app.ui.on_show_item_backgrounds, |a| a
            .show_item_backgrounds());
        connect!(app.ui.on_use_general_background, |a| a
            .use_general_background());
        connect!(app.ui.on_pick_background, |a, name| a
            .pick_background(&name));
        connect!(app.ui.on_add_backgrounds, |a| a.add_backgrounds());
        connect!(app.ui.on_bg_filter_edited, |a| a.refresh_background_tiles());
        connect!(app.ui.on_remove_background, |a, name| a
            .remove_background(&name));
        connect!(app.ui.on_new_item, |a| a.new_item());
        connect!(app.ui.on_edit_current, |a| a.edit_current());
        connect!(app.ui.on_close_editor, |a| a.close_editor());
        connect!(app.ui.on_editor_edited, |a| a.editor_edited());
        connect!(app.ui.on_set_song, |a, song| a.set_song(song));
        connect!(app.ui.on_add_current_to_service, |a| a
            .add_current_to_service());
        connect!(app.ui.on_delete_current, |a| a.delete_current());
        connect!(app.ui.on_save_now, |a| a.save_now());
        connect!(app.ui.on_import_lyrics, |a| a.import(false));
        connect!(app.ui.on_import_easyworship, |a| a.import_easyworship());
        connect!(app.ui.on_import_easyworship_backgrounds, |a| a
            .import_easyworship_backgrounds());
        connect!(app.ui.on_import_verses, |a| a.import(true));
        connect!(app.ui.on_update_now, |a| a.update_now());
        connect!(app.ui.on_show_profiles, |a| a.show_profiles());
        connect!(app.ui.on_close_profiles, |a| a.close_profiles());
        connect!(app.ui.on_choose_profile, |a, id| a.choose_profile(&id));
        connect!(app.ui.on_submit_profile_form, |a| a.submit_profile_form());
        connect!(app.ui.on_delete_profile, |a, id| a.delete_profile(&id));
        connect!(app.ui.on_sync_now, |a| a.sync_now());
        connect!(app.ui.on_sign_in_again, |a| a.sign_in_again());
        connect!(app.ui.on_sign_out, |a| a.sign_out());
        connect!(app.ui.on_left_tab_changed, |a, tab| a.left_tab_changed(tab));
        connect!(app.ui.on_bible_translation_changed, |a, _index| a
            .bible_translation_changed());
        connect!(app.ui.on_bible_ref_edited, |a| a.bible_lookup(true));
        connect!(app.ui.on_bible_go_live, |a| a.bible_go_live());
        connect!(app.ui.on_bible_verse_clicked, |a, index, shift| a
            .bible_verse_clicked(index, shift));
        connect!(app.ui.on_bible_verse_activated, |a, index| {
            if a.bible_verse_clicked(index, false) {
                a.go_live()
            }
        });
        connect!(app.ui.on_bible_add_to_service, |a| a.bible_add_to_service());
        connect!(app.ui.on_bible_packing_changed, |a| a.bible_lookup(false));
        connect!(app.ui.on_bible_import, |a| a.bible_import());
        connect!(app.ui.on_bible_import_save, |a| a.bible_import_save());
        connect!(app.ui.on_bible_import_cancel, |a| a.bible_import_cancel());
        connect!(app.ui.on_bible_remove_translation, |a| a
            .bible_remove_translation());
        connect!(app.ui.on_bible_history_clicked, |a, index| a
            .bible_history_clicked(index));
        connect!(app.ui.on_bible_chapter, |a, chapter| a
            .bible_chapter(chapter));
        connect!(app.ui.on_bible_book_clicked, |a, number| a
            .bible_book_clicked(number));

        connect!(app.output.on_go_live, |a| a.go_live());
        connect!(app.output.on_navigate, |a, forward| a.navigate(forward));
        connect!(app.output.on_toggle_blackout, |a| a.toggle_blackout());
        connect!(app.output.on_toggle_fullscreen, |a| a.toggle_fullscreen());
        connect!(app.output.on_escape, |a| a.escape());

        let weak = Rc::downgrade(self);
        self.ui.window().on_close_requested(move || {
            if let Some(a) = weak.upgrade() {
                a.close();
            }
            CloseRequestResponse::HideWindow
        });
        let weak = Rc::downgrade(self);
        self.output.window().on_close_requested(move || {
            if let Some(a) = weak.upgrade() {
                a.output_closed();
            }
            CloseRequestResponse::HideWindow
        });
    }

    // ----- Tampilan -----

    fn status(&self, text: &str, ok: bool) {
        self.ui.set_status(text.into());
        self.ui.set_status_ok(ok);
        let ui = self.ui.as_weak();
        self.status_timer
            .start(TimerMode::SingleShot, Duration::from_secs(8), move || {
                if let Some(ui) = ui.upgrade() {
                    ui.set_status(SAVED.into());
                    ui.set_status_ok(true);
                }
            });
    }

    fn refresh_library(&self) {
        let query = self.ui.get_query();
        let filter = match self.ui.get_filter() {
            1 => Some(Kind::Song),
            2 => Some(Kind::Verse),
            _ => None,
        };
        let mut st = self.state.borrow_mut();
        let rows: Vec<LibraryRow> = st
            .library
            .search(filter, query.as_str())
            .into_iter()
            .map(|item| LibraryRow {
                id: ui_id(item.id),
                title: item.title.as_str().into(),
                meta: item_meta(item).into(),
                song: item.kind == Kind::Song,
                in_service: st.library.order().contains(&item.id),
            })
            .collect();
        st.filtered = rows.iter().map(|r| r.id as u64).collect();
        drop(st);
        self.ui.set_library_count(count(rows.len()).into());
        self.library_rows.set_vec(rows);
        self.ui
            .set_query_reference(reference_label(&query).unwrap_or_default().into());
        self.refresh_bible_detail();
    }

    fn search_changed(&self) {
        self.refresh_library();
        // Hasil pencarian ada di tab Pustaka.
        if !self.ui.get_query().is_empty() && self.ui.get_left_tab() != 0 {
            self.ui.set_left_tab(0);
            self.left_tab_changed(0);
        }
    }

    /// Enter di kotak cari: referensi Alkitab dibuka di tab Alkitab.
    fn search_accepted(&self) {
        let query = self.ui.get_query();
        if reference_label(&query).is_none() {
            return;
        }
        self.ui.set_query(SharedString::new());
        self.refresh_library();
        self.ui.set_bible_ref(query.trim().into());
        self.ui.set_left_tab(1);
        if self.show_bible() {
            self.bible_lookup(true);
            self.ui.set_bible_focus(true);
        }
    }

    fn refresh_service(&self) {
        let st = self.state.borrow();
        let rows: Vec<ServiceRow> = st
            .library
            .order()
            .iter()
            .filter_map(|id| st.library.item(*id))
            .map(|item| ServiceRow {
                id: ui_id(item.id),
                title: item.title.as_str().into(),
                meta: item_meta(item).into(),
                song: item.kind == Kind::Song,
            })
            .collect();
        let selected = ui_index(st.selected_service);
        let live = ui_index(st.live_service);
        let library = &st.library;
        let materials = |n: usize| format!("{} materi", count(n));
        let mut choices = vec![ServiceChoice {
            id: 0,
            name: MAIN_SERVICE_NAME.into(),
            detail: materials(library.service.len()).into(),
            on: library.active.is_none(),
        }];
        choices.extend(
            library
                .services_by_use()
                .into_iter()
                .map(|s| ServiceChoice {
                    id: ui_id(s.id),
                    name: s.name.as_str().into(),
                    detail: materials(s.items.len()).into(),
                    on: library.active == Some(s.id),
                }),
        );
        let name = library.active_name().to_owned();
        let main = library.active.is_none();
        drop(st);
        self.service_rows.set_vec(rows);
        self.service_choices.set_vec(choices);
        self.ui.set_service_name(name.into());
        self.ui.set_service_main(main);
        self.ui.set_selected_service(selected);
        self.ui.set_live_service(live);
        self.mark_library_in_service();
        self.refresh_bible_detail();
    }

    /// Memakai susunan lain di komputer ini (`id` 0 = Susunan utama). Slide
    /// yang tayang tidak berubah; tombol berikutnya melanjutkan di susunan
    /// baru bila materinya ada di sana.
    fn use_service(&self, id: i32) {
        if !self.commit_editor() {
            return;
        }
        let target = u64::try_from(id).ok().filter(|id| *id > 0);
        let name = {
            let mut st = self.state.borrow_mut();
            if st.library.active == target || !st.library.select_service(target) {
                return;
            }
            Self::place_in_order(&mut st);
            st.library.active_name().to_owned()
        };
        self.refresh_service();
        if self.persist() {
            self.status(&format!("Memakai susunan “{name}”."), true);
        }
    }

    /// Mencari ulang letak materi terpilih dan yang tayang setelah susunan
    /// yang dipakai berganti.
    fn place_in_order(st: &mut State) {
        let selected = st.selected;
        st.selected_service = selected.and_then(|item| st.library.service_position(item, None));
        let live = st.live.as_ref().map(|s| s.item);
        st.live_service = live.and_then(|item| st.library.service_position(item, None));
    }

    /// Membuka kotak nama susunan: 1 susunan baru, 2 duplikat, 3 ganti nama.
    fn service_form_open(&self, kind: i32) {
        let name = {
            let st = self.state.borrow();
            match kind {
                1 => String::new(),
                2 => st.library.copy_name(st.library.active_name()),
                3 if st.library.active.is_some() => st.library.active_name().to_owned(),
                _ => return,
            }
        };
        self.ui.set_service_form_name(name.into());
        self.ui.set_service_form_error(SharedString::new());
        self.ui.set_service_form(kind);
    }

    fn service_form_submit(&self) {
        let kind = self.ui.get_service_form();
        let name = self.ui.get_service_form_name();
        if !self.commit_editor() {
            return;
        }
        let result = {
            let mut st = self.state.borrow_mut();
            let library = &mut st.library;
            let result = match kind {
                1 => library.create_service(&name, Vec::new()).map(|_| ()),
                2 => {
                    let items = library.order().to_vec();
                    library.create_service(&name, items).map(|_| ())
                }
                3 => match library.active {
                    Some(id) => library.rename_service(id, &name),
                    None => Err("Susunan utama tidak bisa diganti namanya.".into()),
                },
                _ => Ok(()),
            };
            if result.is_ok() {
                Self::place_in_order(&mut st);
            }
            result.map(|()| st.library.active_name().to_owned())
        };
        match result {
            Ok(name) => {
                self.ui.set_service_form(0);
                self.refresh_service();
                if self.persist() {
                    let done = match kind {
                        3 => format!("Nama susunan diganti menjadi “{name}”."),
                        _ => format!("Susunan “{name}” dibuat dan dipakai."),
                    };
                    self.status(&done, true);
                }
            }
            Err(e) => self.ui.set_service_form_error(e.into()),
        }
    }

    /// Menghapus susunan tersimpan yang sedang dipakai, setelah konfirmasi.
    fn service_delete(&self) {
        let current = {
            let st = self.state.borrow();
            st.library
                .active
                .map(|id| (id, st.library.active_name().to_owned()))
        };
        let Some((id, name)) = current else {
            return;
        };
        let answer = dialog(
            Some(self.ui.window()),
            MessageLevel::Warning,
            "Hapus susunan",
            &format!(
                "Hapus susunan “{name}”? Materinya tetap ada di pustaka. Susunan ini juga \
                 hilang di komputer lain yang memakai profil ini."
            ),
            MessageButtons::YesNo,
        );
        if answer == MessageDialogResult::Yes {
            self.remove_saved_service(id, &name);
        }
    }

    fn remove_saved_service(&self, id: u64, name: &str) {
        {
            let mut st = self.state.borrow_mut();
            st.library.remove_service(id);
            Self::place_in_order(&mut st);
        }
        self.refresh_service();
        if self.persist() {
            self.status(
                &format!("Susunan “{name}” dihapus. {MAIN_SERVICE_NAME} dipakai lagi."),
                true,
            );
        }
    }

    /// Memperbarui tanda "Di susunan" di daftar pustaka tanpa menyusun ulang
    /// daftarnya, supaya posisi gulir tetap.
    fn mark_library_in_service(&self) {
        let st = self.state.borrow();
        for i in 0..self.library_rows.row_count() {
            let Some(mut row) = self.library_rows.row_data(i) else {
                continue;
            };
            let in_service = st.library.order().contains(&(row.id as u64));
            if row.in_service != in_service {
                row.in_service = in_service;
                self.library_rows.set_row_data(i, row);
            }
        }
    }

    /// Materi terpilih: judul, semua slide, dan pratinjau.
    fn refresh_current(&self) {
        let st = self.state.borrow();
        let current = st.selected.and_then(|id| st.library.item(id)).map(|item| {
            (
                item.id,
                item.title.clone(),
                current_meta(item),
                item.kind == Kind::Song,
                item.slides(),
            )
        });
        drop(st);
        self.apply_view_background();
        let Some((id, title, meta, song, slides)) = current else {
            self.ui.set_has_current(false);
            self.ui.set_selected_id(-1);
            self.slide_tiles.set_vec(Vec::new());
            self.refresh_preview();
            return;
        };
        self.ui.set_has_current(true);
        self.ui.set_selected_id(ui_id(id));
        self.ui.set_current_title(title.into());
        self.ui.set_current_meta(meta.into());
        self.ui.set_current_song(song);
        self.slide_tiles.set_vec(tiles(&slides, !song));
        self.refresh_preview();
    }

    fn refresh_preview(&self) {
        let mut st = self.state.borrow_mut();
        let current = st
            .selected
            .and_then(|id| st.library.item(id))
            .map(|item| (item.title.clone(), item.kind == Kind::Verse, item.slides()));
        let Some((title, verse, slides)) = current.filter(|(_, _, slides)| !slides.is_empty())
        else {
            drop(st);
            self.ui.set_has_preview(false);
            self.ui.set_preview(SlideTile::default());
            self.ui.set_preview_meta(SharedString::new());
            self.ui.set_preview_title(SharedString::new());
            self.ui.set_preview_page(-1);
            return;
        };
        st.page = st.page.min(slides.len() - 1);
        let page = st.page;
        drop(st);
        self.ui.set_has_preview(true);
        self.ui.set_preview(tile(&slides[page], verse));
        self.ui
            .set_preview_meta(format!("{title} · {}/{}", page + 1, slides.len()).into());
        self.ui
            .set_preview_title(format!("Slide {} · {title}", page + 1).into());
        self.ui.set_preview_page(page as i32);
    }

    fn refresh_live(&self) {
        let st = self.state.borrow();
        let live_tile = st
            .live
            .as_ref()
            .map(|s| SlideTile {
                caption: s.caption.as_str().into(),
                ..tile(&s.text, s.kind == Kind::Verse)
            })
            .unwrap_or_default();
        let meta = match (&st.live, st.blackout) {
            (_, true) => "Layar digelapkan".to_owned(),
            (Some(s), false) => format!("{} · {}/{}", s.title, s.page + 1, s.total),
            (None, false) => "Belum ada yang tayang".to_owned(),
        };
        let has_live = st.live.is_some();
        let live_title = st
            .live
            .as_ref()
            .map(|s| s.title.clone())
            .unwrap_or_default();
        let live_total = st.live.as_ref().map_or(0, |s| s.total as i32);
        let item = st.live.as_ref().map_or(-1, |s| ui_id(s.item));
        let page = st.live.as_ref().map_or(-1, |s| s.page as i32);
        let service = ui_index(st.live_service);
        let (blackout, visible, fullscreen) = (st.blackout, st.output_visible, st.fullscreen);
        drop(st);
        self.ui.set_live(live_tile.clone());
        self.ui.set_has_live(has_live);
        self.ui.set_live_meta(meta.into());
        self.ui.set_live_title(live_title.into());
        self.ui.set_live_total(live_total);
        self.ui.set_live_item_id(item);
        self.ui.set_live_page(page);
        self.ui.set_live_service(service);
        self.ui.set_blackout(blackout);
        self.ui.set_output_visible(visible);
        self.ui.set_fullscreen(fullscreen);
        self.output.set_tile(live_tile);
        self.output.set_has_slide(has_live);
        self.output.set_dark(blackout);
        self.output.set_fullscreen(fullscreen);
        self.apply_live_background();
    }

    fn load_editor(&self) {
        let st = self.state.borrow();
        let item = st.selected.and_then(|id| st.library.item(id)).cloned();
        drop(st);
        match item {
            Some(item) => {
                self.editor_tiles
                    .set_vec(tiles(&item.slides(), item.kind == Kind::Verse));
                self.ui.set_editor_song(item.kind == Kind::Song);
                self.ui.set_editor_title(item.title.into());
                self.ui.set_editor_body(item.content.into());
            }
            None => {
                self.editor_tiles.set_vec(Vec::new());
                self.ui.set_editor_title(SharedString::new());
                self.ui.set_editor_body(SharedString::new());
            }
        }
    }

    // ----- Data -----

    fn persist(&self) -> bool {
        let result = {
            let st = self.state.borrow();
            st.store.save(&st.library)
        };
        match result {
            Ok(()) => true,
            Err(e) => {
                dialog(
                    Some(self.ui.window()),
                    MessageLevel::Error,
                    "Penyimpanan gagal",
                    &format!("Perubahan belum tersimpan.\n{e}"),
                    MessageButtons::Ok,
                );
                false
            }
        }
    }

    /// Menyimpan isi editor bila berubah. `false` bila penyimpanan gagal.
    fn commit_editor(&self) -> bool {
        self.save_timer.stop();
        let id = {
            let st = self.state.borrow();
            if !st.dirty {
                return true;
            }
            st.selected
        };
        if let Some(id) = id {
            let title = self.ui.get_editor_title();
            let body = self.ui.get_editor_body();
            self.state.borrow_mut().library.update(id, &title, &body);
        }
        if !self.persist() {
            return false;
        }
        self.state.borrow_mut().dirty = false;
        self.ui.set_editor_dirty(false);
        self.refresh_library();
        self.refresh_service();
        self.refresh_current();
        true
    }

    fn select(&self, id: u64, service: Option<usize>) {
        {
            let mut st = self.state.borrow_mut();
            st.selected = Some(id);
            st.selected_service = service;
            st.page = 0;
            st.dirty = false;
        }
        if !Library::is_scratch(id) {
            self.ui.set_bible_view(false);
        }
        self.ui.set_editor_dirty(false);
        self.ui.set_selected_service(ui_index(service));
        self.load_editor();
        self.refresh_current();
    }

    fn select_library(&self, id: i32) {
        if id < 0 || !self.commit_editor() {
            return;
        }
        self.select(id as u64, None);
        self.tell_hidden_background(id as u64);
    }

    fn select_service(&self, index: i32) {
        if !self.commit_editor() {
            return;
        }
        let id = usize::try_from(index)
            .ok()
            .and_then(|i| self.state.borrow().library.order().get(i).copied());
        if let Some(id) = id {
            self.select(id, Some(index as usize));
            self.tell_hidden_background(id);
        }
    }

    fn select_slide(&self, page: i32) {
        if let Ok(page) = usize::try_from(page) {
            self.state.borrow_mut().page = page;
            self.refresh_preview();
        }
    }

    fn add_to_service(&self, id: i32) {
        if id < 0 || !self.commit_editor() {
            return;
        }
        let Some(id) = self.materialize(id as u64) else {
            return;
        };
        let added = {
            let mut st = self.state.borrow_mut();
            let Some(title) = st.library.item(id).map(|i| i.title.clone()) else {
                return;
            };
            if st.library.order().len() >= MAX_SERVICE_ITEMS {
                Err(format!(
                    "Susunan ibadah paling banyak {} materi.",
                    count(MAX_SERVICE_ITEMS)
                ))
            } else {
                st.library.order_mut().push(id);
                Ok((title, st.library.active_name().to_owned()))
            }
        };
        let (title, service) = match added {
            Ok(added) => added,
            Err(e) => {
                self.status(&e, false);
                return;
            }
        };
        self.refresh_service();
        if self.persist() {
            let target = if service == MAIN_SERVICE_NAME {
                "susunan ibadah".to_owned()
            } else {
                format!("susunan “{service}”")
            };
            self.status(&format!("“{title}” ditambahkan ke {target}."), true);
        }
    }

    fn add_current_to_service(&self) {
        let selected = self.state.borrow().selected;
        if let Some(id) = selected {
            self.add_to_service(ui_id(id));
        }
    }

    fn move_service(&self, index: i32, delta: i32) {
        let Ok(index) = usize::try_from(index) else {
            return;
        };
        {
            let mut st = self.state.borrow_mut();
            let len = st.library.order().len();
            if index >= len {
                return;
            }
            let target = if delta < 0 {
                index.saturating_sub(1)
            } else {
                (index + 1).min(len - 1)
            };
            if target == index {
                return;
            }
            st.library.order_mut().swap(index, target);
            let fix = |p: Option<usize>| {
                p.map(|p| match p {
                    p if p == index => target,
                    p if p == target => index,
                    p => p,
                })
            };
            st.live_service = fix(st.live_service);
            st.selected_service = fix(st.selected_service);
        }
        self.refresh_service();
        self.persist();
    }

    fn remove_service(&self, index: i32) {
        let Ok(index) = usize::try_from(index) else {
            return;
        };
        {
            let mut st = self.state.borrow_mut();
            if index >= st.library.order().len() {
                return;
            }
            st.library.order_mut().remove(index);
            let fix = |p: Option<usize>| {
                p.and_then(|p| match p {
                    p if p == index => None,
                    p if p > index => Some(p - 1),
                    p => Some(p),
                })
            };
            st.live_service = fix(st.live_service);
            st.selected_service = fix(st.selected_service);
        }
        self.refresh_service();
        self.persist();
    }

    fn new_item(&self) {
        if !self.commit_editor() {
            return;
        }
        let kind = if self.ui.get_filter() == 2 {
            Kind::Verse
        } else {
            Kind::Song
        };
        let title = if kind == Kind::Verse {
            "Ayat baru"
        } else {
            "Lagu baru"
        };
        let id = self
            .state
            .borrow_mut()
            .library
            .add(kind, title.into(), String::new());
        self.ui.set_left_tab(0);
        self.ui.set_query(SharedString::new());
        self.refresh_library();
        self.select(id, None);
        self.persist();
        self.open_editor(true);
    }

    fn open_editor(&self, focus_title: bool) {
        self.state.borrow_mut().editing = true;
        self.ui.set_bible_view(false);
        self.ui.set_focus_title(focus_title);
        self.ui.set_editing(true);
    }

    fn edit_current(&self) {
        let Some(id) = self.state.borrow().selected else {
            self.status("Pilih materi yang ingin diedit.", false);
            return;
        };
        // Ayat Alkitab disimpan dulu ke pustaka, baru bisa diedit.
        if Library::is_scratch(id) && (self.materialize(id).is_none() || !self.persist()) {
            return;
        }
        self.load_editor();
        self.open_editor(false);
    }

    fn close_editor(&self) {
        if !self.commit_editor() {
            return;
        }
        self.state.borrow_mut().editing = false;
        self.ui.set_editing(false);
        self.refresh_current();
    }

    fn editor_edited(self: &Rc<Self>) {
        self.state.borrow_mut().dirty = true;
        self.ui.set_editor_dirty(true);
        let body = self.ui.get_editor_body();
        self.editor_tiles
            .set_vec(tiles(&split_slides(&body), !self.ui.get_editor_song()));
        let weak = Rc::downgrade(self);
        self.save_timer
            .start(TimerMode::SingleShot, SAVE_DELAY, move || {
                if let Some(app) = weak.upgrade() {
                    app.commit_editor();
                }
            });
    }

    fn set_song(&self, song: bool) {
        if !self.commit_editor() {
            return;
        }
        let kind = if song { Kind::Song } else { Kind::Verse };
        {
            let mut st = self.state.borrow_mut();
            let Some(id) = st.selected else {
                return;
            };
            if let Some(item) = st.library.items.iter_mut().find(|i| i.id == id) {
                item.kind = kind;
            }
        }
        self.ui.set_editor_song(song);
        let body = self.ui.get_editor_body();
        self.editor_tiles
            .set_vec(tiles(&split_slides(&body), !song));
        self.persist();
        self.refresh_library();
        self.refresh_service();
        self.refresh_current();
    }

    fn delete_current(&self) {
        let current = {
            let st = self.state.borrow();
            st.selected
                .filter(|id| !Library::is_scratch(*id))
                .and_then(|id| st.library.item(id))
                .map(|i| (i.id, i.title.clone()))
        };
        let Some((id, title)) = current else {
            return;
        };
        let answer = dialog(
            Some(self.ui.window()),
            MessageLevel::Warning,
            "Hapus materi",
            &format!("Hapus “{title}” dari pustaka dan semua susunan ibadah?"),
            MessageButtons::YesNo,
        );
        if answer != MessageDialogResult::Yes {
            return;
        }
        self.save_timer.stop();
        {
            let mut st = self.state.borrow_mut();
            st.library.remove(id);
            st.selected = None;
            st.selected_service = None;
            st.dirty = false;
            st.editing = false;
            let live_item = st.live.as_ref().map(|s| s.item);
            st.live_service = live_item.and_then(|item| st.library.service_position(item, None));
        }
        self.ui.set_editing(false);
        self.ui.set_editor_dirty(false);
        self.refresh_library();
        self.refresh_service();
        self.refresh_current();
        self.load_editor();
        self.refresh_live();
        if self.persist() {
            self.status(&format!("“{title}” dihapus."), true);
        }
    }

    fn save_now(&self) {
        let dirty = self.state.borrow().dirty;
        let saved = if dirty {
            self.commit_editor()
        } else {
            self.persist()
        };
        if saved {
            self.status("Materi dan susunan tersimpan.", true);
        }
    }

    /// Membuka dialog pilih berkas, lalu menjalankan `then` dengan berkas yang
    /// dipilih sesaat kemudian, setelah callback ini selesai.
    ///
    /// Setelah dialog berkas tertutup, jendela Lentera perlu digambar ulang.
    /// Selama callback Slint masih berjalan, winit terus mengulang permintaan
    /// gambar ulang itu, jadi antrean pesan Windows tidak pernah kosong.
    /// Dialog pesan (MessageBox) baru tampil saat antrean kosong, sehingga
    /// dialog konfirmasi atau galat sesudahnya tidak pernah muncul dan Lentera
    /// tampak macet.
    fn pick_file_then(
        self: &Rc<Self>,
        picker: rfd::FileDialog,
        then: impl FnOnce(&Self, &Path) + 'static,
    ) {
        let Some(path) = picker
            .set_parent(&self.ui.window().window_handle())
            .pick_file()
        else {
            return;
        };
        let weak = Rc::downgrade(self);
        Timer::single_shot(Duration::from_millis(50), move || {
            if let Some(app) = weak.upgrade() {
                then(&app, &path);
            }
        });
    }

    /// Seperti [`App::pick_file_then`], untuk beberapa berkas sekaligus.
    fn pick_files_then(
        self: &Rc<Self>,
        picker: rfd::FileDialog,
        then: impl FnOnce(&Rc<Self>, Vec<PathBuf>) + 'static,
    ) {
        let Some(paths) = picker
            .set_parent(&self.ui.window().window_handle())
            .pick_files()
        else {
            return;
        };
        let weak = Rc::downgrade(self);
        Timer::single_shot(Duration::from_millis(50), move || {
            if let Some(app) = weak.upgrade() {
                then(&app, paths);
            }
        });
    }

    /// Seperti [`App::pick_file_then`], untuk satu folder.
    fn pick_folder_then(
        self: &Rc<Self>,
        picker: rfd::FileDialog,
        then: impl FnOnce(&Rc<Self>, PathBuf) + 'static,
    ) {
        let Some(path) = picker
            .set_parent(&self.ui.window().window_handle())
            .pick_folder()
        else {
            return;
        };
        let weak = Rc::downgrade(self);
        Timer::single_shot(Duration::from_millis(50), move || {
            if let Some(app) = weak.upgrade() {
                then(&app, path);
            }
        });
    }

    fn import(self: &Rc<Self>, bible: bool) {
        if !self.commit_editor() {
            return;
        }
        let picker = if bible {
            rfd::FileDialog::new()
                .set_title("Impor ayat Alkitab")
                .add_filter("Ayat TSV UTF-8", &["tsv"])
        } else {
            rfd::FileDialog::new()
                .set_title("Impor lirik lagu")
                .add_filter("Lirik UTF-8", &["txt"])
        };
        self.pick_file_then(
            picker.add_filter("Semua berkas", &["*"]),
            move |app, path| app.import_file(bible, path),
        );
    }

    fn import_file(&self, bible: bool, path: &Path) {
        let result = {
            let mut st = self.state.borrow_mut();
            if bible {
                st.library
                    .import_verses_file(path)
                    .map(|count| (None, format!("{count} ayat baru diimpor.")))
            } else {
                st.library.import_song_file(path).map(|id| {
                    (
                        Some(id),
                        "Lirik diimpor. Baris kosong memisahkan slide.".to_owned(),
                    )
                })
            }
        };
        match result {
            Ok((id, message)) => {
                self.refresh_library();
                if let Some(id) = id {
                    self.select(id, None);
                }
                if self.persist() {
                    self.status(&message, true);
                }
            }
            Err(e) => {
                dialog(
                    Some(self.ui.window()),
                    MessageLevel::Error,
                    "Impor gagal",
                    &e,
                    MessageButtons::Ok,
                );
            }
        }
    }

    /// Mengimpor semua lagu dari database EasyWorship sekaligus, setelah
    /// jumlahnya ditunjukkan dan disetujui. Berkas EasyWorship hanya dibaca.
    fn import_easyworship(self: &Rc<Self>) {
        if !self.commit_editor() {
            return;
        }
        let mut picker = rfd::FileDialog::new()
            .set_title("Pilih database lagu EasyWorship (Songs.db)")
            .add_filter("Database lagu EasyWorship (Songs.db)", &["db"])
            .add_filter("Semua berkas", &["*"]);
        if let Some(dir) = easyworship::song_locations()
            .first()
            .and_then(|file| file.parent())
        {
            picker = picker.set_directory(dir);
        }
        self.pick_file_then(picker, |app, path| app.import_easyworship_file(path));
    }

    /// Membaca database lagu EasyWorship yang dipilih, menunjukkan jumlahnya,
    /// lalu mengimpor setelah disetujui.
    fn import_easyworship_file(&self, path: &Path) {
        let database = match easyworship::read_songs(path) {
            Ok(database) => database,
            Err(e) => {
                dialog(
                    Some(self.ui.window()),
                    MessageLevel::Error,
                    "Impor EasyWorship gagal",
                    &e,
                    MessageButtons::Ok,
                );
                return;
            }
        };
        let found = database.songs.len();
        let (plan, profile) = {
            let st = self.state.borrow();
            let songs = database.songs.into_iter().map(|s| (s.title, s.content));
            (
                st.library.plan_song_import(songs),
                st.store.name().to_owned(),
            )
        };
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        let mut text = format!(
            "{}: {} lagu ditemukan di {file}.\n",
            database.edition.name(),
            count(found)
        );
        if plan.songs.is_empty() {
            text.push_str(&format!(
                "\nSemua lagu itu sudah ada di pustaka profil \u{201c}{profile}\u{201d}."
            ));
            dialog(
                Some(self.ui.window()),
                MessageLevel::Info,
                "Impor lagu EasyWorship",
                &text,
                MessageButtons::Ok,
            );
            return;
        }
        text.push_str(&format!(
            "\n\u{2022} {} lagu baru ditambahkan ke profil \u{201c}{profile}\u{201d}.",
            count(plan.songs.len())
        ));
        if plan.existing > 0 {
            text.push_str(&format!(
                "\n\u{2022} {} lagu sudah ada di pustaka dan dilewati.",
                count(plan.existing)
            ));
        }
        if plan.renamed > 0 {
            text.push_str(&format!(
                "\n\u{2022} {} lagu judulnya sudah dipakai lagu dengan lirik lain, jadi \
                 diberi nomor, misalnya \u{201c}Kasih (2)\u{201d}.",
                count(plan.renamed)
            ));
        }
        if database.empty > 0 {
            text.push_str(&format!(
                "\n\u{2022} {} lagu tanpa lirik dilewati.",
                count(database.empty)
            ));
        }
        text.push_str("\n\nLabel bagian seperti \u{201c}Verse 1\u{201d} dan \u{201c}Chorus\u{201d} tidak ikut. Impor sekarang?");
        let answer = dialog(
            Some(self.ui.window()),
            MessageLevel::Info,
            "Impor lagu EasyWorship",
            &text,
            MessageButtons::YesNo,
        );
        if answer == MessageDialogResult::Yes {
            self.add_imported_songs(plan);
        }
    }

    /// Menambahkan lagu hasil impor ke pustaka, memilih lagu pertama, dan
    /// menyimpan. Mengembalikan jumlah lagu yang ditambahkan.
    fn add_imported_songs(&self, plan: SongImport) -> usize {
        let added = self.state.borrow_mut().library.add_songs(plan);
        self.refresh_library();
        if let Some(&first) = added.first() {
            self.select(first, None);
        }
        if self.persist() {
            self.status(
                &format!("{} lagu EasyWorship diimpor.", count(added.len())),
                true,
            );
        }
        added.len()
    }

    // ----- Alkitab -----

    /// Menyimpan materi sementara (ayat Alkitab) ke pustaka. Bila ayat yang
    /// sama sudah ada di pustaka, materi itu yang dipakai. Mengembalikan id
    /// materi di pustaka; materi biasa dikembalikan apa adanya. Belum disimpan
    /// ke basis data.
    fn materialize(&self, id: u64) -> Option<u64> {
        if !Library::is_scratch(id) {
            return Some(id);
        }
        {
            let mut st = self.state.borrow_mut();
            let scratch = st.library.item(id)?.clone();
            let saved = st
                .library
                .items
                .iter()
                .find(|i| {
                    i.kind == scratch.kind
                        && i.title == scratch.title
                        && i.content == scratch.content
                })
                .map(|i| i.id)
                .unwrap_or_else(|| st.library.add(scratch.kind, scratch.title, scratch.content));
            if st.selected == Some(id) {
                st.selected = Some(saved);
            }
            if let Some(live) = st.live.as_mut().filter(|live| live.item == id) {
                live.item = saved;
            }
            drop(st);
            self.refresh_library();
            self.refresh_current();
            self.refresh_live();
            Some(saved)
        }
    }

    /// Membuka `alkitab.db` bila belum. `false` bila gagal; pesannya sudah tampil.
    fn open_bible(&self) -> bool {
        if self.bible.borrow().db.is_some() {
            return true;
        }
        match Bible::open(&self.data_dir) {
            Ok(db) => {
                self.bible.borrow_mut().db = Some(db);
                self.refresh_translations(None);
                true
            }
            Err(e) => {
                dialog(
                    Some(self.ui.window()),
                    MessageLevel::Error,
                    "Alkitab tidak bisa dibuka",
                    &e,
                    MessageButtons::Ok,
                );
                false
            }
        }
    }

    /// Pilihan terjemahan. `select` (id) dipilih; bila tidak ada, terjemahan
    /// yang terakhir dipakai.
    fn refresh_translations(&self, select: Option<i64>) {
        let mut bible = self.bible.borrow_mut();
        let Some(db) = bible.db.as_ref() else {
            return;
        };
        let list = match db.translations() {
            Ok(list) => list,
            Err(e) => {
                drop(bible);
                self.status(&e, false);
                return;
            }
        };
        let wanted = select.or_else(|| db.last_translation());
        let index = wanted
            .and_then(|id| list.iter().position(|t| t.id == id))
            .unwrap_or(0);
        let labels: Vec<SharedString> = list
            .iter()
            .map(|t| {
                if t.name == t.code {
                    t.code.as_str().into()
                } else {
                    format!("{} · {}", t.code, t.name).into()
                }
            })
            .collect();
        bible.translations = list;
        drop(bible);
        self.ui
            .set_bible_translations(ModelRc::new(VecModel::from(labels)));
        self.ui.set_bible_translation(index as i32);
        self.refresh_books();
    }

    /// Daftar kitab di tab Alkitab: kitab yang ada di terjemahan terpilih,
    /// dipisah Perjanjian Lama dan Perjanjian Baru.
    fn refresh_books(&self) {
        let found = self.current_translation().and_then(|translation| {
            let bible = self.bible.borrow();
            bible.db.as_ref().map(|db| db.books(translation.id))
        });
        let numbers = match found {
            Some(Ok(numbers)) => numbers,
            Some(Err(e)) => {
                self.status(&e, false);
                Vec::new()
            }
            None => Vec::new(),
        };
        let (old, new): (Vec<&bible::Book>, Vec<&bible::Book>) = numbers
            .into_iter()
            .filter_map(bible::book)
            .partition(|book| book.old_testament());
        let rows = |books: Vec<&bible::Book>| {
            let rows: Vec<BookRow> = books
                .into_iter()
                .map(|book| BookRow {
                    name: book.name.into(),
                    number: i32::from(book.number),
                })
                .collect();
            ModelRc::new(VecModel::from(rows))
        };
        self.ui.set_bible_books_old(rows(old));
        self.ui.set_bible_books_new(rows(new));
    }

    fn current_translation(&self) -> Option<Translation> {
        let index = usize::try_from(self.ui.get_bible_translation()).ok()?;
        self.bible.borrow().translations.get(index).cloned()
    }

    fn left_tab_changed(&self, tab: i32) {
        if tab != 1 {
            self.ui.set_bible_view(false);
            return;
        }
        if self.show_bible() {
            // Ayat terakhir tampil lagi di tengah.
            self.bible_lookup(false);
        }
    }

    /// Menampilkan Alkitab di kolom tengah. `false` bila editor tidak bisa
    /// ditutup atau `alkitab.db` tidak bisa dibuka.
    fn show_bible(&self) -> bool {
        if self.state.borrow().editing {
            self.close_editor();
            if self.state.borrow().editing {
                return false;
            }
        }
        if !self.open_bible() {
            return false;
        }
        self.ui.set_bible_view(true);
        self.refresh_history();
        self.bible_ready_status();
        true
    }

    /// "Terjemahan Baru siap · 31.102 ayat" di bilah bawah.
    fn bible_ready_status(&self) {
        if let Some(t) = self.current_translation() {
            self.status(&format!("{} siap · {} ayat", t.name, count(t.verses)), true);
        }
    }

    /// Daftar "Terakhir dibuka" di tab Alkitab.
    fn refresh_history(&self) {
        let list = self
            .bible
            .borrow()
            .db
            .as_ref()
            .map(Bible::history)
            .unwrap_or_default();
        let rows: Vec<HistoryRow> = list
            .into_iter()
            .map(|r| HistoryRow {
                label: r.label.into(),
                detail: format!("{} ayat", r.verses).into(),
            })
            .collect();
        self.ui
            .set_bible_history(ModelRc::new(VecModel::from(rows)));
    }

    /// Mencatat ayat yang tampil di tengah ke "Terakhir dibuka".
    fn remember_passage(&self) {
        let result = {
            let bible = self.bible.borrow();
            let (Some(db), Some(found)) = (bible.db.as_ref(), bible.lookup.as_ref()) else {
                return;
            };
            if found.verses.is_empty() {
                return;
            }
            db.remember(&found.label, found.verses.len())
        };
        match result {
            Ok(()) => self.refresh_history(),
            Err(e) => self.status(&e, false),
        }
    }

    fn bible_history_clicked(&self, index: i32) {
        let label = usize::try_from(index)
            .ok()
            .and_then(|i| self.ui.get_bible_history().row_data(i))
            .map(|row| row.label);
        let Some(label) = label else {
            return;
        };
        self.ui.set_bible_ref(label);
        if self.show_bible() {
            self.bible_lookup(true);
        }
    }

    /// Tombol pasal sebelumnya / berikutnya: ayat pertama pasal itu.
    fn bible_chapter(&self, chapter: i32) {
        let short = self
            .bible
            .borrow()
            .lookup
            .as_ref()
            .map(|found| found.reference.book.short);
        let (Some(short), Ok(chapter)) = (short, u16::try_from(chapter)) else {
            return;
        };
        if chapter == 0 {
            return;
        }
        self.ui.set_bible_ref(format!("{short} {chapter}:1").into());
        self.bible_lookup(true);
    }

    /// Klik kitab di daftar kitab: pasal pertamanya tampil, dan kotak
    /// referensi berisi singkatan kitab, siap diketik pasal dan ayatnya.
    fn bible_book_clicked(&self, number: i32) {
        let Some(book) = u8::try_from(number).ok().and_then(bible::book) else {
            return;
        };
        self.ui.set_bible_ref(format!("{} ", book.short).into());
        self.bible_lookup(true);
        self.bible.borrow_mut().book_clicked = Some(Instant::now());
        self.ui.set_bible_focus_end(true);
    }

    fn bible_translation_changed(&self) {
        if let Some(translation) = self.current_translation()
            && let Some(db) = self.bible.borrow().db.as_ref()
        {
            let _ = db.set_last_translation(translation.id);
        }
        self.refresh_books();
        // Ayatnya tampil di tengah dengan terjemahan yang baru, juga bila
        // tengah sedang menampilkan materi lain.
        if self.show_bible() {
            self.bible_lookup(true);
        }
    }

    /// Mengosongkan hasil referensi di tab Alkitab.
    fn clear_bible_result(&self) {
        {
            let mut bible = self.bible.borrow_mut();
            bible.lookup = None;
            bible.anchor = None;
            bible.shown = None;
        }
        self.verse_rows.set_vec(Vec::new());
        self.ui.set_bible_label(SharedString::new());
        self.ui.set_bible_detail(SharedString::new());
        self.ui.set_bible_error(SharedString::new());
        self.ui.set_bible_chapter_title(SharedString::new());
        self.ui.set_bible_prev_chapter(0);
        self.ui.set_bible_next_chapter(0);
        self.ui.set_bible_has_passage(false);
        self.ui.set_bible_showing(false);
    }

    /// Mencari referensi di kotak Alkitab dan menampilkan ayatnya di tengah.
    /// `typed`: referensi diketik (bukan dari klik daftar ayat), jadi daftar
    /// digulir ke ayat pertama dan titik awal Shift+klik dipindah ke sana.
    fn bible_lookup(&self, typed: bool) {
        // Pencarian apa pun mengakhiri jeda klik ganda setelah klik kitab;
        // `bible_book_clicked` memasangnya lagi sesudah pencariannya sendiri.
        self.bible.borrow_mut().book_clicked = None;
        let input = self.ui.get_bible_ref();
        let Some(translation) = self.current_translation() else {
            self.clear_bible_result();
            return;
        };
        if input.trim().is_empty() {
            self.clear_bible_result();
            return;
        }
        let result = {
            let bible = self.bible.borrow();
            let Some(db) = bible.db.as_ref() else {
                return;
            };
            db.lookup(translation.id, &input)
        };
        match result {
            Ok(found) => self.show_lookup(found, &translation, typed),
            // Daftar ayat dan slide sebelumnya tetap tampil selama mengetik.
            Err(e) => {
                self.ui.set_bible_error(e.into());
                self.ui.set_bible_has_passage(false);
            }
        }
    }

    fn show_lookup(&self, found: Lookup, translation: &Translation, typed: bool) {
        let book = found.reference.book;
        let picked: HashSet<(u16, u16)> =
            found.verses.iter().map(|v| (v.chapter, v.verse)).collect();
        let rows: Vec<VerseRow> = found
            .chapter_verses
            .iter()
            .map(|v| VerseRow {
                number: v.number().into(),
                text: v.text.as_str().into(),
                picked: picked.contains(&(v.chapter, v.verse)),
            })
            .collect();
        let first = rows.iter().position(|r| r.picked);
        let same_chapter = self.bible.borrow().lookup.as_ref().is_some_and(|old| {
            old.reference.book.number == book.number && old.chapter == found.chapter
        });
        if same_chapter && rows.len() == self.verse_rows.row_count() {
            // Pasal yang sama: hanya tanda pilihan yang berubah, jadi daftar
            // tidak disusun ulang dan posisi gulirnya tetap.
            for (i, row) in rows.into_iter().enumerate() {
                if self
                    .verse_rows
                    .row_data(i)
                    .is_none_or(|old| old.picked != row.picked)
                {
                    self.verse_rows.set_row_data(i, row);
                }
            }
        } else {
            self.verse_rows.set_vec(rows);
        }
        self.ui.set_bible_error(SharedString::new());
        self.ui
            .set_bible_chapter_title(format!("{} {}", book.name, found.chapter).into());
        let chapter = i32::from(found.chapter);
        self.ui
            .set_bible_prev_chapter(if chapter > 1 { chapter - 1 } else { 0 });
        self.ui
            .set_bible_next_chapter(if found.chapter < found.chapters {
                chapter + 1
            } else {
                0
            });
        // Daftar yang baru tampil lagi digulir ke ayat pertama yang dipilih.
        self.ui.set_bible_scroll_row(first.unwrap_or(0) as i32);
        if typed || !same_chapter {
            let mut bible = self.bible.borrow_mut();
            bible.scroll_serial += 1;
            if typed {
                bible.anchor = first;
            }
            self.ui.set_bible_scroll_serial(bible.scroll_serial);
        }
        if found.verses.is_empty() {
            // Baru nama kitab: daftar pasal pertama untuk dipilih.
            self.ui.set_bible_label(book.name.into());
            self.ui
                .set_bible_detail("Ketik pasal dan ayat, atau klik ayat di bawah.".into());
            self.ui.set_bible_has_passage(false);
            self.ui.set_bible_showing(false);
            let mut bible = self.bible.borrow_mut();
            bible.lookup = Some(found);
            bible.shown = None;
            return;
        }
        let packing = if self.ui.get_bible_one_per_slide() {
            Packing::One
        } else {
            Packing::Auto
        };
        let content = bible::passage_text(&found.verses, packing);
        let title = format!("{} ({})", found.label, translation.code);
        let slides = split_slides(&content).len();
        let about = format!(
            "{} · {} ayat · {slides} slide",
            translation.name,
            found.verses.len()
        );
        self.ui.set_bible_label(found.label.as_str().into());
        self.ui.set_bible_has_passage(true);
        self.ui.set_bible_showing(true);
        {
            let mut bible = self.bible.borrow_mut();
            bible.lookup = Some(found);
            bible.shown = Some((title.clone(), content.clone(), about));
        }
        self.show_scratch(title, content);
        self.refresh_bible_detail();
    }

    /// Keterangan ayat di tengah, termasuk apakah ayat itu sudah ada di
    /// pustaka atau susunan.
    fn refresh_bible_detail(&self) {
        let detail = {
            let bible = self.bible.borrow();
            let Some((title, content, about)) = bible.shown.as_ref() else {
                return;
            };
            let st = self.state.borrow();
            let saved = st
                .library
                .items
                .iter()
                .find(|i| {
                    !Library::is_scratch(i.id)
                        && i.kind == Kind::Verse
                        && &i.title == title
                        && &i.content == content
                })
                .map(|i| i.id);
            let place = match saved {
                Some(id) if st.library.order().contains(&id) => "ada di susunan",
                Some(_) => "ada di pustaka",
                None => "belum di pustaka",
            };
            format!("{about} · {place}")
        };
        self.ui.set_bible_detail(detail.into());
    }

    /// Menampilkan ayat di tengah sebagai materi sementara.
    fn show_scratch(&self, title: String, content: String) {
        if self.state.borrow().editing {
            self.close_editor();
            if self.state.borrow().editing {
                return;
            }
        }
        let id = {
            let mut st = self.state.borrow_mut();
            // Ayat yang sama sudah tampil: pratinjau tetap di slide yang sama.
            let shown = st
                .selected
                .filter(|id| Library::is_scratch(*id))
                .and_then(|id| st.library.item(id))
                .is_some_and(|i| i.title == title && i.content == content);
            if shown {
                return;
            }
            let keep = st
                .live
                .as_ref()
                .map(|s| s.item)
                .filter(|id| Library::is_scratch(*id));
            st.library.set_scratch(Kind::Verse, title, content, keep)
        };
        self.select(id, None);
    }

    /// Enter di kotak referensi: tayangkan ayatnya.
    fn bible_go_live(self: &Rc<Self>) {
        self.bible_lookup(false);
        if self.ui.get_bible_has_passage() {
            self.go_live();
        }
    }

    /// Klik ayat di daftar: pilih ayat itu. Shift+klik: rentang dari ayat
    /// yang terakhir diklik. `false` bila tidak ada ayat yang dipilih.
    fn bible_verse_clicked(&self, index: i32, shift: bool) -> bool {
        let Ok(index) = usize::try_from(index) else {
            return false;
        };
        let (text, anchor) = {
            let bible = self.bible.borrow();
            if bible
                .book_clicked
                .is_some_and(|at| at.elapsed() < BOOK_DOUBLE_CLICK)
            {
                return false;
            }
            let Some(found) = bible.lookup.as_ref() else {
                return false;
            };
            let Some(verse) = found.chapter_verses.get(index) else {
                return false;
            };
            let from = bible
                .anchor
                .filter(|_| shift)
                .and_then(|a| found.chapter_verses.get(a))
                .unwrap_or(verse);
            let (first, last) = if from.verse <= verse.verse {
                (from, verse)
            } else {
                (verse, from)
            };
            let short = found.reference.book.short;
            let text = if first.verse == last.last {
                format!("{short} {}:{}", found.chapter, first.verse)
            } else {
                format!("{short} {}:{}-{}", found.chapter, first.verse, last.last)
            };
            let anchor = if shift && bible.anchor.is_some() {
                bible.anchor
            } else {
                Some(index)
            };
            (text, anchor)
        };
        self.bible.borrow_mut().anchor = anchor;
        self.ui.set_bible_ref(text.into());
        self.bible_lookup(false);
        true
    }

    fn bible_add_to_service(&self) {
        self.bible_lookup(false);
        if !self.ui.get_bible_has_passage() {
            return;
        }
        let selected = self.state.borrow().selected;
        if let Some(id) = selected.filter(|id| Library::is_scratch(*id)) {
            self.add_to_service(ui_id(id));
            self.remember_passage();
        }
    }

    fn bible_import(self: &Rc<Self>) {
        if !self.commit_editor() || !self.open_bible() {
            return;
        }
        let mut picker = rfd::FileDialog::new()
            .set_title("Impor Alkitab")
            .add_filter(
                "Alkitab (OpenSong / Zefania XML, TSV, EasyWorship)",
                &["xml", "tsv", "txt", "ewb"],
            )
            .add_filter("Semua berkas", &["*"]);
        // Alkitab EasyWorship ada di folder tersembunyi; buka di sana bila ada.
        if let Some(dir) = easyworship::bible_locations().first() {
            picker = picker.set_directory(dir);
        }
        self.pick_file_then(picker, |app, path| {
            if let Err(e) = app.bible_read_file(path) {
                dialog(
                    Some(app.ui.window()),
                    MessageLevel::Error,
                    "Impor Alkitab gagal",
                    &e,
                    MessageButtons::Ok,
                );
            }
        });
    }

    /// Membaca berkas Alkitab lalu membuka formulir impor di tab Alkitab.
    fn bible_read_file(&self, path: &Path) -> Result<(), String> {
        let imported = bible::read_bible_file(path)?;
        let file = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let stem = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let code = imported
            .code
            .clone()
            .filter(|c| c.chars().count() <= 12 && !c.contains(char::is_whitespace))
            .unwrap_or_else(|| suggest_code(&stem));
        let name = imported.name.clone().unwrap_or(stem);
        let mut info = format!(
            "{}: {} kitab, {} ayat dari {file}.",
            imported.format,
            imported.books(),
            count(imported.verses.len())
        );
        if imported.skipped > 0 {
            info.push_str(&format!(
                " {} ayat dilewati (di luar 66 kitab, nomor ganda, atau kosong).",
                count(imported.skipped)
            ));
        }
        self.bible.borrow_mut().pending = Some((imported, file));
        self.ui.set_bible_import_info(info.into());
        self.ui.set_bible_import_code(code.into());
        self.ui.set_bible_import_name(name.into());
        self.ui.set_bible_import_error(SharedString::new());
        self.ui.set_bible_importing(true);
        self.ui.set_left_tab(1);
        self.show_bible();
        Ok(())
    }

    fn bible_import_save(&self) {
        let code = self.ui.get_bible_import_code();
        let name = self.ui.get_bible_import_name();
        let result = {
            let mut bible = self.bible.borrow_mut();
            let BibleState { db, pending, .. } = &mut *bible;
            let (Some(db), Some((imported, file))) = (db.as_mut(), pending.as_ref()) else {
                return;
            };
            db.add(&code, &name, file, &imported.verses)
        };
        match result {
            Err(e) => self.ui.set_bible_import_error(e.into()),
            Ok(added) => {
                {
                    let mut bible = self.bible.borrow_mut();
                    bible.pending = None;
                    if let Some(db) = bible.db.as_ref() {
                        let _ = db.set_last_translation(added.id);
                    }
                }
                self.ui.set_bible_importing(false);
                self.refresh_translations(Some(added.id));
                self.bible_lookup(true);
                self.status(
                    &format!(
                        "{} tersimpan: {} ayat. Ketik referensi atau klik kitab untuk menampilkan ayat.",
                        added.code,
                        count(added.verses)
                    ),
                    true,
                );
            }
        }
    }

    fn bible_import_cancel(&self) {
        self.bible.borrow_mut().pending = None;
        self.ui.set_bible_importing(false);
        self.ui.set_bible_import_error(SharedString::new());
    }

    fn bible_remove_translation(&self) {
        let Some(translation) = self.current_translation() else {
            return;
        };
        let answer = dialog(
            Some(self.ui.window()),
            MessageLevel::Warning,
            "Hapus terjemahan",
            &format!(
                "Hapus {} ({} ayat) dari komputer ini?\n\n\
                 Ayat yang sudah ada di susunan atau pustaka tidak ikut terhapus. \
                 Terjemahan bisa diimpor lagi dari berkasnya.",
                translation.code,
                count(translation.verses)
            ),
            MessageButtons::YesNo,
        );
        if answer != MessageDialogResult::Yes {
            return;
        }
        self.bible_remove_now(translation.id, &translation.code);
    }

    fn bible_remove_now(&self, id: i64, code: &str) {
        let result = self.bible.borrow_mut().db.as_mut().map(|db| db.remove(id));
        if let Some(Err(e)) = result {
            dialog(
                Some(self.ui.window()),
                MessageLevel::Error,
                "Terjemahan tidak bisa dihapus",
                &e,
                MessageButtons::Ok,
            );
            return;
        }
        self.refresh_translations(None);
        if self.show_bible() {
            self.bible_lookup(true);
        }
        self.status(&format!("{code} dihapus dari komputer ini."), true);
    }

    // ----- Tayang -----

    fn go_live(self: &Rc<Self>) {
        if !self.commit_editor() {
            return;
        }
        let next = {
            let st = self.state.borrow();
            st.selected.map(|id| {
                (
                    st.library.slide(id, st.page),
                    st.library.service_position(id, st.selected_service),
                )
            })
        };
        match next {
            None => self.status("Pilih materi terlebih dahulu.", false),
            Some((None, _)) => self.status("Materi masih kosong. Isi teks terlebih dahulu.", false),
            Some((Some(slide), service)) => {
                let (item, passage) = (slide.item, Library::is_scratch(slide.item));
                {
                    let mut st = self.state.borrow_mut();
                    st.live = Some(slide);
                    st.live_service = service;
                    st.blackout = false;
                }
                self.show_output();
                self.refresh_live();
                if passage {
                    self.remember_passage();
                }
                if !self.tell_hidden_background(item) {
                    self.status(
                        "Tayang. PageDown / PageUp: pindah slide. F6: gelapkan. F11: layar penuh.",
                        true,
                    );
                }
            }
        }
    }

    fn navigate(self: &Rc<Self>, forward: bool) {
        if !self.commit_editor() {
            return;
        }
        let (current, live_service) = {
            let st = self.state.borrow();
            (st.live.clone(), st.live_service)
        };
        let Some(current) = current else {
            self.go_live();
            return;
        };
        let from = Cursor {
            item: current.item,
            page: current.page,
            service: live_service,
        };
        let step = self.state.borrow().library.step(from, forward);
        let to = match step {
            Step::Moved(to) => to,
            Step::EndOfItem => {
                self.status(
                    "Sudah di batas materi. Tambahkan materi ke susunan untuk berpindah otomatis.",
                    false,
                );
                return;
            }
            Step::EndOfService => {
                self.status("Sudah di awal / akhir susunan ibadah.", false);
                return;
            }
        };
        let (editing, follow) = {
            let mut st = self.state.borrow_mut();
            st.live = st.library.slide(to.item, to.page);
            st.live_service = to.service;
            let follow = st.selected != Some(to.item) || st.selected_service != to.service;
            (st.editing, follow)
        };
        // Tampilan tengah mengikuti slide yang tayang, kecuali saat mengedit.
        if !editing {
            if follow {
                self.select(to.item, to.service);
            }
            self.state.borrow_mut().page = to.page;
            self.refresh_preview();
        }
        self.refresh_live();
        if to.item != current.item {
            self.tell_hidden_background(to.item);
        }
    }

    fn toggle_blackout(&self) {
        {
            let mut st = self.state.borrow_mut();
            st.blackout = !st.blackout;
        }
        self.refresh_live();
    }

    fn refresh_monitors(&self) {
        let found = self.ui.window().with_winit_window(|w| {
            let primary = w.primary_monitor();
            let mut list: Vec<MonitorHandle> = w.available_monitors().collect();
            list.sort_by_key(|m| Some(m) != primary.as_ref());
            (list, primary)
        });
        let Some((list, primary)) = found else {
            return;
        };
        let labels: Vec<SharedString> = list
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let size = m.size();
                let main = if Some(m) == primary.as_ref() {
                    " · utama"
                } else {
                    ""
                };
                format!("Monitor {} · {}×{}{main}", i + 1, size.width, size.height).into()
            })
            .collect();
        let count = list.len();
        *self.monitors.borrow_mut() = list;
        let index = self
            .state
            .borrow()
            .library
            .monitor
            .min(count.saturating_sub(1));
        self.ui.set_monitors(ModelRc::new(VecModel::from(labels)));
        self.ui.set_monitor_index(index as i32);
        self.ui
            .set_projector_label(projector_label(index, count).into());
    }

    fn show_output(self: &Rc<Self>) {
        if self.state.borrow().output_visible {
            return;
        }
        self.refresh_monitors();
        let several = self.monitors.borrow().len() > 1;
        {
            let mut st = self.state.borrow_mut();
            st.output_visible = true;
            st.fullscreen = several;
        }
        if self.output.show().is_err() {
            self.state.borrow_mut().output_visible = false;
            self.status("Jendela proyektor tidak bisa dibuka.", false);
            return;
        }
        self.place_output(0);
        self.refresh_live();
    }

    fn hide_output(&self) {
        let _ = self.output.hide();
        self.output_closed();
    }

    fn output_closed(&self) {
        {
            let mut st = self.state.borrow_mut();
            st.output_visible = false;
            st.fullscreen = false;
        }
        self.refresh_live();
    }

    fn toggle_projector(self: &Rc<Self>) {
        if self.state.borrow().output_visible {
            self.hide_output();
        } else {
            self.show_output();
        }
    }

    fn toggle_fullscreen(self: &Rc<Self>) {
        if !self.state.borrow().output_visible {
            self.show_output();
            self.state.borrow_mut().fullscreen = true;
        } else {
            let mut st = self.state.borrow_mut();
            st.fullscreen = !st.fullscreen;
        }
        self.place_output(0);
        self.refresh_live();
    }

    fn escape(self: &Rc<Self>) {
        if self.ui.get_picking_profile() {
            if self.ui.get_profile_form() != 0 {
                self.ui.set_profile_form(0);
            } else {
                self.close_profiles();
            }
            return;
        }
        let (visible, fullscreen) = {
            let st = self.state.borrow();
            (st.output_visible, st.fullscreen)
        };
        if fullscreen {
            self.state.borrow_mut().fullscreen = false;
            self.place_output(0);
            self.refresh_live();
        } else if visible {
            self.hide_output();
        }
    }

    /// Menaruh jendela proyektor di monitor pilihan. Jendela winit baru ada
    /// setelah `show()` diproses event loop, jadi dicoba ulang sebentar.
    fn place_output(self: &Rc<Self>, attempt: u32) {
        let (index, fullscreen) = {
            let st = self.state.borrow();
            (st.library.monitor, st.fullscreen)
        };
        let monitor = {
            let list = self.monitors.borrow();
            list.get(index).or(list.first()).cloned()
        };
        let placed = self.output.window().with_winit_window(|w| {
            w.set_fullscreen(None);
            let Some(m) = &monitor else {
                return;
            };
            let pos = m.position();
            if fullscreen {
                w.set_outer_position(pos);
                w.set_fullscreen(Some(Fullscreen::Borderless(Some(m.clone()))));
            } else {
                let scale = m.scale_factor();
                let width =
                    (f64::from(m.size().width) - 80.0 * scale).clamp(320.0 * scale, 960.0 * scale);
                let inset = (40.0 * scale) as i32;
                w.set_outer_position(PhysicalPosition::new(pos.x + inset, pos.y + inset));
                let _ = w.request_inner_size(PhysicalSize::new(
                    width as u32,
                    (width * 9.0 / 16.0) as u32,
                ));
            }
        });
        if placed.is_some() {
            window_icons(self.output.window());
            // Operator tetap bisa memakai keyboard di jendela utama.
            self.ui.window().with_winit_window(|w| w.focus_window());
        } else if attempt < 40 {
            let weak = Rc::downgrade(self);
            Timer::single_shot(Duration::from_millis(50), move || {
                if let Some(app) = weak.upgrade() {
                    app.place_output(attempt + 1);
                }
            });
        }
    }

    fn monitor_changed(self: &Rc<Self>, index: i32) {
        let Ok(index) = usize::try_from(index) else {
            return;
        };
        self.state.borrow_mut().library.monitor = index;
        let count = self.monitors.borrow().len();
        self.ui
            .set_projector_label(projector_label(index, count).into());
        if self.state.borrow().output_visible {
            self.place_output(0);
        }
        self.persist();
    }

    // ----- Latar -----

    /// Warna latar umum dipilih; gambar latar umum tidak dipakai lagi.
    fn background_changed(&self, index: i32) {
        let Ok(index) = usize::try_from(index) else {
            return;
        };
        {
            let mut st = self.state.borrow_mut();
            st.library.background = index;
            st.library.background_image = None;
        }
        self.apply_background();
        self.persist();
        if self.selected_has_own_background() {
            self.status(
                "Latar umum diganti. Materi ini tetap memakai latarnya sendiri.",
                true,
            );
        }
    }

    /// Materi terpilih punya gambar latar sendiri.
    fn selected_has_own_background(&self) -> bool {
        let st = self.state.borrow();
        st.selected
            .and_then(|id| st.library.item(id))
            .is_some_and(|item| item.background.is_some())
    }

    /// Folder profil yang sedang dibuka.
    fn profile_dir(&self) -> PathBuf {
        let st = self.state.borrow();
        st.store
            .path()
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default()
    }

    /// Menerapkan latar ke semua layar: latar umum (kotak Latar umum), latar
    /// materi terpilih (slide, pratinjau, editor), dan latar materi yang
    /// tayang (layar Tayang dan proyektor). Materi tanpa gambar sendiri
    /// memakai latar umum.
    fn apply_background(&self) {
        let index = self.state.borrow().library.background as i32;
        self.ui.set_bg_index(index);
        self.output.set_bg_index(index);
        let general = self.general_picture();
        self.ui.set_has_bg_picture(general.is_some());
        self.ui.set_bg_picture(general.unwrap_or_default());
        self.apply_view_background();
        self.apply_live_background();
    }

    /// Latar materi terpilih: slide di tengah, pratinjau, dan hasil editor.
    fn apply_view_background(&self) {
        let selected = self.state.borrow().selected;
        let picture = self.picture_for(selected);
        self.ui.set_has_view_picture(picture.is_some());
        self.ui.set_view_picture(picture.unwrap_or_default());
        let own = {
            let st = self.state.borrow();
            selected
                .and_then(|id| st.library.item(id))
                .and_then(|item| item.background.as_deref().map(background_label))
                .unwrap_or_default()
                .to_owned()
        };
        self.ui.set_current_background(own.into());
        self.prune_pictures();
    }

    /// Latar materi yang sedang tayang: layar Tayang dan proyektor. Tanpa
    /// tayangan, layar memakai latar umum.
    fn apply_live_background(&self) {
        let live = self.state.borrow().live.as_ref().map(|slide| slide.item);
        let picture = self.picture_for(live);
        let dir = self.profile_dir();
        let (caption, name, waiting, showing) = {
            let st = self.state.borrow();
            let item = live.and_then(|id| st.library.item(id));
            let own = item.and_then(|item| item.background.clone());
            // Sesudah `picture_for`: latar yang hilang sudah dilepas. Latar
            // yang tetap dipilih tetapi belum bisa tampil di sini (masih
            // diunduh, atau video yang tidak bisa dibuka) digantikan latar
            // umum, lalu warna. Keterangannya menyebut latar yang tampil.
            let shown = |name: &String| self.shown_here(&dir, name);
            // Latar materi yang berkasnya belum ada (masih diunduh, akan
            // diunduh lagi, atau catatannya belum datang), atau yang versi
            // barunya menunggu diunduh.
            let waiting = own.as_ref().is_some_and(|name| {
                !shown(name)
                    && (!background::folder(&dir).join(name).is_file()
                        || self.download_queued(name))
            });
            let name = own
                .filter(shown)
                .or_else(|| st.library.background_image.clone().filter(shown));
            let caption = item.map_or_else(String::new, |item| {
                let latar = match &name {
                    Some(name) if background::is_video(name) => {
                        format!("video {}", background_label(name))
                    }
                    Some(name) => background_label(name).to_owned(),
                    None => SLIDE_NAMES
                        .get(st.library.background)
                        .copied()
                        .unwrap_or_default()
                        .to_owned(),
                };
                format!("{} · latar {latar}", kind_label(item.kind))
            });
            (caption, name, waiting, st.output_visible && !st.blackout)
        };
        self.ui.set_live_caption(caption.into());
        // Video hanya diputar saat proyektor terbuka dan tidak digelapkan.
        // Pemindahan latar, termasuk pemeriksaan folder yang mengantrekan lagi
        // berkas yang hilang, menunggu selama video diputar (`transfer_step`).
        // Jadi video latar umum juga berhenti selama berkas latar materi belum
        // ada di sini, seperti di 0.11.0, atau selama versi barunya menunggu
        // diunduh. Pemutar yang gagal tetap dianggap memutar, dan menahan
        // pemindahan latar serta gambar diam video lain.
        let video = name.filter(|name| showing && !waiting && background::is_video(name));
        let has = picture.is_some();
        if !self.play_video(video) {
            let image = picture.unwrap_or_default();
            self.ui.set_live_picture(image.clone());
            self.ui.set_has_live_picture(has);
            self.output.set_picture(image);
            self.output.set_has_picture(has);
        }
        self.prune_pictures();
    }

    /// Memutar video latar `name` di proyektor, atau menghentikan video yang
    /// sedang diputar (`None`). Mengembalikan `true` bila video itu memang
    /// sudah berputar, supaya frame yang tampil tidak ditimpa gambar diamnya
    /// setiap kali slide berganti.
    fn play_video(&self, name: Option<String>) -> bool {
        let path = name.and_then(|name| background::video_path(&self.profile_dir(), &name).ok());
        let mut current = self.video.borrow_mut();
        if path.is_some() && current.as_ref().map(|(p, _)| p) == path.as_ref() {
            return true;
        }
        // Pemutar lama berhenti sendiri; frame yang masih di jalan diabaikan.
        *current = None;
        let serial = self.video_serial.fetch_add(1, Ordering::SeqCst) + 1;
        let Some(path) = path else {
            return false;
        };
        let (output, ui) = (self.output.as_weak(), self.ui.as_weak());
        let (now, shown) = (self.video_serial.clone(), self.video_frames.clone());
        let busy = Arc::new(AtomicBool::new(false));
        let mut frames = 0u32;
        let deliver = move |frame: SharedPixelBuffer<Rgba8Pixel>| {
            // Tampilan belum selesai dengan frame sebelumnya: buang yang ini.
            if busy.swap(true, Ordering::SeqCst) {
                return false;
            }
            // Layar jemaat di jendela operator kecil; sepertiga frame cukup dan
            // menghemat CPU.
            frames = frames.wrapping_add(1);
            let mirror = frames % 3 == 1;
            let (output, ui) = (output.clone(), ui.clone());
            let (done, now, shown) = (busy.clone(), now.clone(), shown.clone());
            let sent = slint::invoke_from_event_loop(move || {
                done.store(false, Ordering::SeqCst);
                if now.load(Ordering::SeqCst) != serial {
                    return;
                }
                let image = Image::from_rgba8(frame);
                if mirror && let Some(ui) = ui.upgrade() {
                    ui.set_live_picture(image.clone());
                    ui.set_has_live_picture(true);
                }
                if let Some(output) = output.upgrade() {
                    output.set_picture(image);
                    output.set_has_picture(true);
                    shown.fetch_add(1, Ordering::Relaxed);
                }
            });
            if sent.is_err() {
                busy.store(false, Ordering::SeqCst);
            }
            sent.is_ok()
        };
        let (ui, now) = (self.ui.as_weak(), self.video_serial.clone());
        let failed = move |error: String| {
            let _ = slint::invoke_from_event_loop(move || {
                if now.load(Ordering::SeqCst) == serial
                    && let Some(ui) = ui.upgrade()
                {
                    ui.set_status(
                        format!("Video latar tidak bisa diputar: {error} Proyektor memakai gambar diamnya.")
                            .into(),
                    );
                    ui.set_status_ok(false);
                }
            });
        };
        *current = Some((path.clone(), video::play(path, deliver, failed)));
        false
    }

    /// Menghentikan video yang sedang diputar dan menunggu berkasnya dilepas,
    /// sebelum berkas itu dihapus.
    fn stop_video_now(&self) {
        self.video_serial.fetch_add(1, Ordering::SeqCst);
        if let Some((_, player)) = self.video.borrow_mut().take() {
            player.stop_and_wait();
        }
    }

    /// Latar `name` belum bisa ditampilkan, tetapi pilihannya tidak dilepas;
    /// untuk sementara layar memakai latar umum atau warna:
    ///
    /// - berkasnya belum ada di folder profil yang tersambung ke akun: bisa
    ///   masih diunduh, atau catatannya belum datang dari komputer lain;
    /// - video yang gambar diamnya masih dibuat (lihat `make_posters`);
    /// - video di profil yang tersambung ke akun yang tidak bisa dibuka di
    ///   komputer ini. Komputer lain mungkin bisa membukanya.
    ///
    /// Di profil yang tersambung ke akun, pilihan yang dilepas ikut terkirim
    /// ke akun dan hilang juga di komputer lain.
    fn background_may_arrive(&self, name: &str) -> bool {
        let dir = self.profile_dir();
        let linked = self.linked();
        if !background::folder(&dir).join(name).exists() {
            return linked;
        }
        background::is_video(name)
            && !background::has_poster(&dir, name)
            && (linked || self.poster_pending(&dir, name))
    }

    /// Profil yang dibuka tersambung ke akun. Langkah video uji alur
    /// menganggap profil ujinya tersambung (`Smoke::linked`).
    fn linked(&self) -> bool {
        self.state.borrow().store.linked()
            || self
                .smoke
                .borrow()
                .as_ref()
                .is_some_and(|smoke| smoke.linked)
    }

    /// Latar `name` bisa tampil di komputer ini: berkasnya sudah ada, dan bila
    /// video, bisa dibuka di sini. Gambar diamnya boleh belum selesai dibuat,
    /// kecuali bila video itu pernah gagal dibuka: berkas yang berubah
    /// sesudahnya, misalnya masih disalin, baru diputar setelah gambar diamnya
    /// berhasil dibuat.
    fn shown_here(&self, dir: &Path, name: &str) -> bool {
        background::folder(dir).join(name).is_file()
            && self.poster_failure(dir, name).is_none()
            && (background::has_poster(dir, name) || !self.posters.borrow().tried(name))
    }

    /// Latar `name` dari akun menunggu diunduh ke profil yang sedang dibuka,
    /// termasuk versi baru latar yang berkas lamanya masih ada. Uji alur bisa
    /// menganggap satu latar menunggu (`Smoke::queued`).
    fn download_queued(&self, name: &str) -> bool {
        let key = name.to_lowercase();
        let smoke = self.smoke.borrow().as_ref().and_then(|s| s.queued.clone());
        smoke.is_some_and(|queued| queued.to_lowercase() == key)
            || self
                .state
                .borrow()
                .store
                .pending_backgrounds()
                .unwrap_or_default()
                .iter()
                .any(|pending| pending.name.to_lowercase() == key)
    }

    /// Alasan latar `name` tidak tampil di komputer ini walaupun tetap
    /// dipilih: video yang tidak bisa dibuka di sini. Latar yang masih diunduh
    /// atau disiapkan tidak punya alasan; sebentar lagi latar itu tampil,
    /// kecuali video di sistem yang belum bisa membuka video.
    fn hidden_reason(&self, name: &str) -> Option<String> {
        let dir = self.profile_dir();
        let coming = !background::folder(&dir).join(name).is_file();
        if coming && (video::SUPPORTED || !background::is_video(name)) {
            return None;
        }
        let error = self.poster_failure(&dir, name)?;
        Some(format!("{error} {NOT_SHOWN_HERE}"))
    }

    /// Menyebut alasannya bila latar materi `id` sendiri tetap dipilih tetapi
    /// tidak tampil di komputer ini. Mengembalikan `true` bila pesan tampil.
    fn tell_hidden_background(&self, id: u64) -> bool {
        let own = self
            .state
            .borrow()
            .library
            .item(id)
            .and_then(|item| item.background.clone());
        let Some(reason) = own.and_then(|name| self.hidden_reason(&name)) else {
            return false;
        };
        self.status(&reason, false);
        true
    }

    /// Gambar latar umum. Gambar yang hilang atau rusak dilepas: latar umum
    /// kembali ke warna, dengan pesan.
    fn general_picture(&self) -> Option<Image> {
        let name = self.state.borrow().library.background_image.clone()?;
        match self.picture(&name) {
            Ok(image) => Some(image),
            Err(_) if self.background_may_arrive(&name) => None,
            Err(e) => {
                self.state.borrow_mut().library.background_image = None;
                self.persist();
                self.ui.set_has_bg_picture(false);
                self.status(&format!("{e} Latar umum kembali ke warna."), false);
                None
            }
        }
    }

    /// Gambar latar materi `id`: gambarnya sendiri, atau latar umum. Gambar
    /// sendiri yang hilang atau rusak dilepas dari materi, dengan pesan.
    fn picture_for(&self, id: Option<u64>) -> Option<Image> {
        let own = {
            let st = self.state.borrow();
            id.and_then(|id| st.library.item(id))
                .and_then(|item| item.background.clone())
        };
        if let (Some(id), Some(name)) = (id, own) {
            match self.picture(&name) {
                Ok(image) => return Some(image),
                Err(_) if self.background_may_arrive(&name) => {}
                Err(e) => {
                    self.state
                        .borrow_mut()
                        .library
                        .set_item_background(id, None);
                    self.persist();
                    self.status(&format!("{e} Materi ini memakai latar umum."), false);
                }
            }
        }
        self.general_picture()
    }

    /// Gambar latar yang sudah dibuka, atau dibuka sekarang. Gambar yang
    /// berkasnya sudah hilang, misalnya terhapus di luar Lentera, tidak
    /// dipakai lagi, supaya layar dan keterangan tayang sama dengan latar
    /// yang belum dibuka.
    fn picture(&self, name: &str) -> Result<Image, String> {
        let dir = self.profile_dir();
        let cached = self.pictures.borrow().get(name).cloned();
        if let Some(image) = cached {
            if background::folder(&dir).join(name).is_file() {
                return Ok(image);
            }
            self.pictures.borrow_mut().remove(name);
        }
        let picture = match background::load(&dir, name) {
            Ok(picture) => picture,
            Err(e) => {
                // Video tanpa gambar diam: dibuat di thread lain, lalu latar
                // diterapkan lagi (`poster_made`). Bila tidak bisa dibuat,
                // pesan pembuatnya lebih jelas daripada "berkas tidak ada".
                if !background::folder(&dir).join(name).is_file() {
                    return Err(e);
                }
                if self.poster_pending(&dir, name) {
                    self.make_posters();
                }
                return Err(self.poster_failure(&dir, name).unwrap_or(e));
            }
        };
        let image = to_image(picture);
        self.pictures
            .borrow_mut()
            .insert(name.to_owned(), image.clone());
        Ok(image)
    }

    /// Latar yang sedang dipakai layar: latar umum, latar materi terpilih,
    /// dan latar materi yang tayang.
    fn backgrounds_in_use(&self) -> Vec<String> {
        let st = self.state.borrow();
        let own = |id: Option<u64>| {
            id.and_then(|id| st.library.item(id))
                .and_then(|item| item.background.clone())
        };
        [
            st.library.background_image.clone(),
            own(st.selected),
            own(st.live.as_ref().map(|slide| slide.item)),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// Melepas gambar yang tidak dipakai lagi dari memori. Satu gambar
    /// 1920×1080 sekitar 6 MB.
    fn prune_pictures(&self) {
        let used = self.backgrounds_in_use();
        self.pictures
            .borrow_mut()
            .retain(|name, _| used.contains(name));
    }

    /// Layar memakai latar `name`, tanpa membedakan huruf besar dan kecil.
    fn background_in_use(&self, name: &str) -> bool {
        let key = name.to_lowercase();
        self.backgrounds_in_use()
            .iter()
            .any(|used| used.to_lowercase() == key)
    }

    /// Berkas latar `name` di profil yang sedang dibuka, atau gambar diamnya,
    /// baru saja datang atau berubah: gambarnya dibuka lagi dari berkas, dan
    /// layar yang memakainya diperbarui. Galeri diperbarui pemanggilnya.
    fn reopen_background(&self, name: &str) {
        let key = name.to_lowercase();
        self.pictures
            .borrow_mut()
            .retain(|cached, _| cached.to_lowercase() != key);
        self.bg_thumbs
            .borrow_mut()
            .retain(|cached, _| cached.to_lowercase() != key);
        if self.background_in_use(name) {
            self.apply_background();
        }
    }

    // ----- Gambar diam video -----

    /// Video latar `name` di folder profil `dir` belum punya gambar diam, dan
    /// gambar diamnya masih akan dibuat (lihat `make_posters`).
    fn poster_pending(&self, dir: &Path, name: &str) -> bool {
        video::SUPPORTED
            && background::is_video(name)
            && !background::has_poster(dir, name)
            && self
                .posters
                .borrow()
                .failure(&background::folder(dir), name)
                .is_none()
    }

    /// Pesan bila video latar `name` tidak bisa ditampilkan di komputer ini:
    /// gambar diamnya tidak ada, dan tidak bisa dibuat atau sistem ini belum
    /// bisa membuka video.
    fn poster_failure(&self, dir: &Path, name: &str) -> Option<String> {
        if !background::is_video(name) || background::has_poster(dir, name) {
            return None;
        }
        if !video::SUPPORTED {
            return Some(format!(
                "Video latar {} belum bisa dibuka di sistem ini.",
                background_label(name)
            ));
        }
        self.posters
            .borrow()
            .failure(&background::folder(dir), name)
            .map(str::to_owned)
    }

    /// Membuat gambar diam untuk video latar profil ini yang belum punya,
    /// satu per satu di thread lain. Gambar diam tidak ikut disinkron, jadi
    /// video dari akun datang tanpanya; folder `posters` juga bisa terhapus.
    /// Membuka video butuh sepersekian detik, lebih lama di komputer yang
    /// lemah, jadi tidak dikerjakan di thread tampilan.
    ///
    /// Video yang dipakai layar didahulukan. Selama video diputar di
    /// proyektor, video lain menunggu supaya pemutarannya tidak tersendat.
    fn make_posters(&self) {
        if !video::SUPPORTED || self.posters.borrow().busy {
            return;
        }
        let dir = self.profile_dir();
        let waiting: Vec<String> = background::list(&dir)
            .into_iter()
            .filter(|name| self.poster_pending(&dir, name))
            .collect();
        // Video yang berubah sesudah gagal dicoba lagi paling cepat sesudah
        // POSTER_PAUSE, supaya berkas yang masih disalin tidak dibuka terus.
        let ready: Vec<&String> = {
            let posters = self.posters.borrow();
            waiting
                .iter()
                .filter(|name| !posters.tried_lately(name))
                .collect()
        };
        let used: Vec<String> = self
            .backgrounds_in_use()
            .iter()
            .map(|name| name.to_lowercase())
            .collect();
        let urgent = ready
            .iter()
            .find(|name| used.contains(&name.to_lowercase()))
            .copied();
        let next = if self.video.borrow().is_some() {
            urgent
        } else {
            urgent.or(ready.first().copied())
        };
        let Some(name) = next.cloned() else {
            if !waiting.is_empty() {
                let weak = self.me.clone();
                self.poster_timer
                    .start(TimerMode::SingleShot, POSTER_PAUSE, move || {
                        if let Some(app) = weak.upgrade() {
                            app.make_posters();
                        }
                    });
            }
            return;
        };
        self.posters.borrow_mut().busy = true;
        let weak = self.me.clone();
        let (job_dir, job_name) = (dir.clone(), name.clone());
        akun::in_background(
            move || make_poster(&job_dir, &job_name),
            move |(stamp, result)| {
                if let Some(app) = weak.upgrade() {
                    app.poster_made(&dir, &name, stamp, result);
                }
            },
        );
    }

    /// Gambar diam video `name` di folder profil `dir` selesai dibuat dari
    /// berkas `stamp`, atau tidak bisa dibuat.
    fn poster_made(
        &self,
        dir: &Path,
        name: &str,
        stamp: Option<Stamp>,
        result: Result<(), String>,
    ) {
        self.posters.borrow_mut().busy = false;
        // Profil bisa berganti selama videonya dibuka.
        if dir == self.profile_dir() {
            let failed = match result {
                Ok(()) => {
                    self.posters.borrow_mut().forget(name);
                    None
                }
                Err(error) => {
                    self.posters.borrow_mut().fail(name, stamp, error);
                    // Berkas yang diganti selama dibuka tidak dihitung gagal:
                    // isinya yang baru dicoba di bawah.
                    self.poster_failure(dir, name)
                }
            };
            let used = self.background_in_use(name);
            // Latar yang dipakai layar diterapkan lagi: gambar diamnya tampil,
            // atau video yang tidak bisa dibuka dilepas dengan pesan.
            self.reopen_background(name);
            // Galeri yang belum pernah dibuka diisi saat dibuka; mengisinya
            // sekarang berarti membuka semua gambar kecil tanpa ada yang
            // melihatnya.
            if self.gallery_shown.get() {
                self.refresh_background_tiles();
            }
            // Di profil yang tersambung ke akun pilihannya tidak dilepas
            // (lihat `background_may_arrive`), jadi alasannya disebut di sini.
            if let Some(error) = failed
                && used
                && self.linked()
            {
                self.status(&format!("{error} {NOT_SHOWN_HERE}"), false);
            }
        }
        self.make_posters();
    }

    /// Membuka galeri latar untuk materi `target`, atau untuk latar umum.
    fn show_backgrounds(&self, target: Option<u64>) {
        self.bg_target.set(target);
        self.gallery_shown.set(true);
        self.ui.set_bg_filter(SharedString::new());
        self.refresh_background_tiles();
        // Gambar diam bisa terhapus dari folder profil selagi Lentera terbuka.
        self.make_posters();
        self.ui.invoke_open_backgrounds();
    }

    /// Galeri latar untuk materi terpilih. Ayat Alkitab disimpan dulu ke
    /// pustaka, seperti saat diedit.
    fn show_item_backgrounds(&self) {
        let Some(id) = self.state.borrow().selected else {
            self.status("Pilih materi yang ingin diberi latar.", false);
            return;
        };
        if Library::is_scratch(id) && (self.materialize(id).is_none() || !self.persist()) {
            return;
        }
        let selected = self.state.borrow().selected;
        self.show_backgrounds(selected);
    }

    /// Mengisi daftar latar. Gambar kecil dibuka sekali per profil; gambar
    /// yang rusak tetap tampil (kosong) supaya bisa dihapus.
    fn refresh_background_tiles(&self) {
        let dir = self.profile_dir();
        let (current, item_title) = {
            let st = self.state.borrow();
            match self.bg_target.get() {
                Some(id) => {
                    let item = st.library.item(id);
                    (
                        item.and_then(|i| i.background.clone()),
                        Some(item.map(|i| i.title.clone()).unwrap_or_default()),
                    )
                }
                None => (st.library.background_image.clone(), None),
            }
        };
        self.ui.set_bg_for_item(item_title.is_some());
        self.ui
            .set_bg_item_title(item_title.unwrap_or_default().into());
        self.ui.set_bg_item_own(current.is_some());
        let mut names = background::list(&dir);
        // Latar dari akun yang belum selesai diunduh ikut tampil.
        let pending: Vec<String> = self
            .state
            .borrow()
            .store
            .pending_backgrounds()
            .unwrap_or_default()
            .into_iter()
            .map(|p| p.name)
            .collect();
        let pending_keys: Vec<String> = pending.iter().map(|n| n.to_lowercase()).collect();
        let here: Vec<String> = names.iter().map(|n| n.to_lowercase()).collect();
        let missing: Vec<String> = pending
            .iter()
            .filter(|name| !here.contains(&name.to_lowercase()))
            .cloned()
            .collect();
        names.extend(missing.iter().cloned());
        names.sort_by_cached_key(|name| (name.to_lowercase(), name.clone()));
        self.ui
            .set_bg_total(names.len().try_into().unwrap_or(i32::MAX));
        let mut thumbs = self.bg_thumbs.borrow_mut();
        thumbs.retain(|name, _| names.contains(name));
        // Kotak cari galeri: nama latar yang memuat teksnya. Tanpa kotak cari
        // (galeri pendek) semua latar tampil.
        if names.len() < BG_SEARCH_MIN {
            self.ui.set_bg_filter(SharedString::new());
        }
        let filter = self.ui.get_bg_filter().trim().to_lowercase();
        let tiles: Vec<BackgroundTile> = names
            .iter()
            .filter(|name| {
                filter.is_empty() || background::label(name).to_lowercase().contains(&filter)
            })
            .map(|name| {
                let picture = if missing.contains(name) {
                    Image::default()
                } else {
                    thumbs
                        .entry(name.clone())
                        .or_insert_with(|| {
                            background::thumbnail(&dir, name)
                                .map(to_image)
                                .unwrap_or_default()
                        })
                        .clone()
                };
                let pending = pending_keys.contains(&name.to_lowercase());
                // Video yang gambar diamnya masih dibuat di thread lain.
                let preparing = !pending && self.poster_pending(&dir, name);
                BackgroundTile {
                    name: name.into(),
                    label: background::label(name).into(),
                    picture,
                    on: current.as_deref() == Some(name),
                    video: background::is_video(name),
                    pending,
                    preparing,
                    // Video yang tidak bisa dibuka di komputer ini.
                    failed: !pending && !preparing && self.poster_failure(&dir, name).is_some(),
                }
            })
            .collect();
        // Setiap gambar diam atau unduhan yang selesai memperbarui galeri;
        // ubin lain tidak dibuat ulang, supaya klik di galeri tidak hilang.
        update_rows(&self.background_tiles, tiles, |tile| tile.name.clone());
    }

    /// Gambar di galeri diklik: dipakai untuk sasaran galeri (materi atau
    /// latar umum).
    fn pick_background(&self, name: &str) {
        self.use_background(self.bg_target.get(), Some(name.to_owned()));
    }

    /// Materi sasaran galeri kembali memakai latar umum.
    fn use_general_background(&self) {
        if let Some(id) = self.bg_target.get() {
            self.use_background(Some(id), None);
        }
    }

    /// Memasang gambar latar `name` ke materi `target`, atau ke latar umum.
    /// `None` melepas gambar materi (kembali ke latar umum); untuk latar umum
    /// pakai `background_changed`.
    fn use_background(&self, target: Option<u64>, name: Option<String>) {
        let changed = {
            let mut st = self.state.borrow_mut();
            match target {
                Some(id) => st.library.set_item_background(id, name.clone()),
                None if name.is_some() && st.library.background_image != name => {
                    st.library.background_image = name.clone();
                    true
                }
                None => false,
            }
        };
        if !changed {
            // Ubin yang sudah terpilih diklik lagi: video yang tidak tampil di
            // komputer ini menyebut alasannya lagi. Materi yang sudah dihapus,
            // misalnya lewat sinkron selagi galerinya terbuka, tidak memakai
            // latar apa pun.
            let exists = target.is_none_or(|id| self.state.borrow().library.item(id).is_some());
            if exists && let Some(reason) = name.as_deref().and_then(|n| self.hidden_reason(n)) {
                self.status(&reason, false);
            }
            return;
        }
        self.persist();
        self.apply_background();
        self.refresh_background_tiles();
        let label = name.as_deref().map(background_label);
        let message = match (target, label) {
            (Some(_), Some(label)) => format!("Latar materi ini: {label}."),
            (Some(_), None) => "Materi ini kembali memakai latar umum.".to_owned(),
            (None, Some(label)) if self.selected_has_own_background() => {
                format!("Latar umum: {label}. Materi ini tetap memakai latarnya sendiri.")
            }
            (None, label) => format!("Latar umum: {}.", label.unwrap_or_default()),
        };
        // Gambar yang gagal dibuka sudah dilepas dengan pesannya sendiri.
        let applied = {
            let st = self.state.borrow();
            match target {
                Some(id) => st.library.item(id).map(|i| &i.background) == Some(&name),
                None => st.library.background_image == name,
            }
        };
        if applied {
            // Video yang tidak bisa dibuka di komputer ini tetap dipilih di
            // profil yang tersambung ke akun (lihat `background_may_arrive`).
            match name.as_deref().and_then(|name| self.hidden_reason(name)) {
                Some(reason) => self.status(&reason, false),
                None => self.status(&message, true),
            }
        }
    }

    fn add_backgrounds(self: &Rc<Self>) {
        if self.adding.borrow().is_some() || self.ew_task.borrow().is_some() {
            self.status("Latar masih ditambahkan; tunggu sebentar.", false);
            return;
        }
        let mut picker = rfd::FileDialog::new();
        if video::SUPPORTED {
            let all: Vec<&str> = background::EXTENSIONS
                .iter()
                .chain(&background::VIDEO_EXTENSIONS)
                .copied()
                .collect();
            picker = picker
                .set_title("Tambah gambar atau video latar")
                .add_filter("Gambar atau video", &all)
                .add_filter("Gambar JPG atau PNG", &background::EXTENSIONS)
                .add_filter(
                    "Video MP4, M4V, MOV, WMV, MPG, atau AVI",
                    &background::VIDEO_EXTENSIONS,
                );
        } else {
            picker = picker
                .set_title("Tambah gambar latar")
                .add_filter("Gambar JPG atau PNG", &background::EXTENSIONS);
        }
        let folder = easyworship::image_locations()
            .into_iter()
            .chain(
                easyworship::video_locations()
                    .into_iter()
                    .filter(|_| video::SUPPORTED),
            )
            .next();
        if let Some(dir) = folder {
            picker = picker.set_directory(dir);
        }
        self.pick_files_then(picker, |app, paths| app.add_background_files(paths));
    }

    /// Menambahkan gambar dan video di thread lain, karena memperkecil foto
    /// besar atau membuka video bisa butuh sepersekian detik per berkas di
    /// komputer yang lemah. Kemajuan tampil di bilah status.
    fn add_background_files(self: &Rc<Self>, paths: Vec<PathBuf>) {
        if paths.is_empty() || self.adding.borrow().is_some() || self.ew_task.borrow().is_some() {
            return;
        }
        let dir = self.profile_dir();
        let (send, results) = mpsc::channel();
        let total = paths.len();
        std::thread::spawn(move || {
            for path in paths {
                if send.send(add_background_file(&dir, &path)).is_err() {
                    return;
                }
            }
        });
        let profile = self.state.borrow().store.id().to_owned();
        *self.adding.borrow_mut() = Some(Adding {
            results,
            profile,
            target: self.bg_target.get(),
            total,
            added: Vec::new(),
            existing: Vec::new(),
            failed: Vec::new(),
        });
        self.status(&format!("Menambahkan latar… 0 dari {total}"), true);
        let weak = Rc::downgrade(self);
        self.adding_timer
            .start(TimerMode::Repeated, Duration::from_millis(120), move || {
                if let Some(app) = weak.upgrade() {
                    app.adding_tick();
                }
            });
    }

    fn adding_tick(&self) {
        let finished = {
            let mut adding = self.adding.borrow_mut();
            let Some(adding) = adding.as_mut() else {
                self.adding_timer.stop();
                return;
            };
            let mut disconnected = false;
            loop {
                match adding.results.try_recv() {
                    Ok(Ok(Added::New(name))) => adding.added.push(name),
                    Ok(Ok(Added::Existing(name))) => adding.existing.push(name),
                    Ok(Err(e)) => adding.failed.push(e),
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
            disconnected || adding.done() >= adding.total
        };
        if !finished {
            if let Some(adding) = self.adding.borrow().as_ref() {
                self.ui.set_status(
                    format!("Menambahkan latar… {} dari {}", adding.done(), adding.total).into(),
                );
            }
            return;
        }
        self.adding_timer.stop();
        let Some(adding) = self.adding.borrow_mut().take() else {
            return;
        };
        // Latar baru diunggah ke akun sedikit demi sedikit.
        if !adding.added.is_empty() {
            self.transfer_now();
        }
        // Satu gambar yang dipilih langsung dipakai sebagai latar, untuk
        // materi atau latar umum sesuai galeri tempat menambahkannya. Bila
        // profil sudah berganti, gambarnya ada di profil lama.
        let same_profile = self.state.borrow().store.id() == adding.profile;
        if adding.total == 1
            && same_profile
            && let Some(name) = adding.added.first().or(adding.existing.first())
        {
            self.use_background(adding.target, Some(name.clone()));
        }
        // Latar baru tampil walaupun namanya tidak cocok dengan kotak cari.
        self.ui.set_bg_filter(SharedString::new());
        self.refresh_background_tiles();
        let mut parts = Vec::new();
        if !adding.added.is_empty() {
            parts.push(format!("{} latar ditambahkan", count(adding.added.len())));
        }
        if !adding.existing.is_empty() {
            parts.push(format!("{} sudah ada", count(adding.existing.len())));
        }
        if !adding.failed.is_empty() {
            parts.push(format!("{} gagal", count(adding.failed.len())));
        }
        self.status(&format!("{}.", parts.join(", ")), adding.failed.is_empty());
        if !adding.failed.is_empty() {
            let mut text = adding
                .failed
                .iter()
                .take(5)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n");
            if adding.failed.len() > 5 {
                text.push_str(&format!("\n… dan {} lainnya.", adding.failed.len() - 5));
            }
            dialog(
                Some(self.ui.window()),
                MessageLevel::Warning,
                "Sebagian latar tidak bisa ditambahkan",
                &text,
                MessageButtons::Ok,
            );
        }
    }

    fn remove_background(&self, name: &str) {
        let (general, items) = {
            let st = self.state.borrow();
            (
                st.library.background_image.as_deref() == Some(name),
                st.library.background_users(name),
            )
        };
        let (what, which) = if background::is_video(name) {
            ("video", "Video")
        } else {
            ("gambar", "Gambar")
        };
        let mut text = format!(
            "Hapus \"{}\" dari latar profil ini?\n\nBerkas {what} asli di komputer tidak ikut terhapus.",
            background_label(name)
        );
        if general {
            text.push_str(&format!(
                "\n{which} ini latar umum; latar umum kembali ke warna."
            ));
        }
        if items > 0 {
            text.push_str(&format!(
                "\n{which} ini latar {} materi; materi itu kembali memakai latar umum.",
                count(items)
            ));
        }
        let answer = dialog(
            Some(self.ui.window()),
            MessageLevel::Warning,
            "Hapus latar",
            &text,
            MessageButtons::YesNo,
        );
        if answer == MessageDialogResult::Yes {
            self.remove_background_now(name);
        }
    }

    fn remove_background_now(&self, name: &str) {
        // Windows tidak bisa menghapus video yang sedang diputar.
        let dir = self.profile_dir();
        if background::is_video(name)
            && self.video.borrow().as_ref().map(|(path, _)| path)
                == background::video_path(&dir, name).ok().as_ref()
        {
            self.stop_video_now();
        }
        if let Err(e) = background::remove(&dir, name) {
            self.status(&e, false);
            return;
        }
        // Ikut terhapus di komputer lain lewat akun.
        let forgotten = self.state.borrow().store.forget_background(name);
        if let Err(e) = forgotten {
            self.status(&e, false);
        }
        self.bg_thumbs.borrow_mut().remove(name);
        self.pictures.borrow_mut().remove(name);
        self.posters.borrow_mut().forget(name);
        let changed = {
            let mut st = self.state.borrow_mut();
            let general = st.library.background_image.as_deref() == Some(name);
            if general {
                st.library.background_image = None;
            }
            st.library.forget_item_background(name) > 0 || general
        };
        if changed {
            self.persist();
            self.apply_background();
        }
        self.refresh_background_tiles();
        self.status(&format!("Latar {} dihapus.", background_label(name)), true);
        self.sync_now();
    }

    /// Memilih materi pertama di susunan, atau di pustaka bila susunan kosong.
    fn select_first(&self) {
        let first = {
            let st = self.state.borrow();
            st.library
                .order()
                .first()
                .map(|id| (*id, Some(0)))
                .or_else(|| st.library.items.first().map(|i| (i.id, None)))
        };
        match first {
            Some((id, service)) => self.select(id, service),
            None => {
                self.load_editor();
                self.refresh_current();
            }
        }
    }

    // ----- Profil -----

    /// Nama dan lingkaran profil di bilah atas.
    fn refresh_profile_label(&self) {
        let (id, name) = {
            let st = self.state.borrow();
            (st.store.id().to_owned(), st.store.name().to_owned())
        };
        self.ui.set_profile_initial(profile_initial(&name).into());
        self.ui.set_profile_tone(profile_tone(&id));
        self.ui.set_profile_name(name.into());
    }

    /// Kartu di layar pilih profil. Mengembalikan jumlah profil.
    fn refresh_profiles(&self) -> usize {
        let list = match profiles(&self.data_dir) {
            Ok(list) => list,
            Err(e) => {
                self.ui.set_profile_form_error(e.into());
                return 0;
            }
        };
        let st = self.state.borrow();
        let cards: Vec<ProfileCard> = list
            .iter()
            .map(|p| {
                let current = p.id == st.store.id();
                // Profil yang terbuka dihitung dari memori, yang mungkin lebih baru.
                let count = if current {
                    st.library.items.len()
                } else {
                    p.items
                };
                ProfileCard {
                    id: p.id.as_str().into(),
                    name: p.name.as_str().into(),
                    initial: profile_initial(&p.name).into(),
                    detail: if current {
                        format!("Sedang dibuka · {count} materi")
                    } else {
                        format!("{count} materi")
                    }
                    .into(),
                    tone: profile_tone(&p.id),
                    current,
                }
            })
            .collect();
        drop(st);
        let count = cards.len();
        self.profile_cards.set_vec(cards);
        count
    }

    fn show_profiles(&self) {
        self.refresh_profiles();
        self.ui.set_profile_form(0);
        self.ui.set_profile_form_error(SharedString::new());
        self.ui.set_picking_profile(true);
    }

    fn close_profiles(&self) {
        self.ui.set_profile_form(0);
        self.ui.set_picking_profile(false);
    }

    /// `true` bila boleh berganti profil: tidak ada yang tayang, atau operator
    /// setuju tayangan dihentikan. Uji alur otomatis tidak ditanya.
    fn may_stop_live(&self) -> bool {
        if self.state.borrow().live.is_none() || self.smoke.borrow().is_some() {
            return true;
        }
        dialog(
            Some(self.ui.window()),
            MessageLevel::Warning,
            "Ganti profil",
            "Slide yang sedang tayang akan dihentikan dan layar proyektor menjadi kosong.\n\n\
             Lanjutkan?",
            MessageButtons::YesNo,
        ) == MessageDialogResult::Yes
    }

    fn choose_profile(&self, id: &str) {
        if id == self.state.borrow().store.id() {
            self.close_profiles();
            return;
        }
        if !self.may_stop_live() || !self.commit_editor() {
            return;
        }
        match Store::open_profile(&self.data_dir, id) {
            Ok(opened) => self.use_profile(opened),
            Err(e) => {
                dialog(
                    Some(self.ui.window()),
                    MessageLevel::Error,
                    "Profil tidak bisa dibuka",
                    &e,
                    MessageButtons::Ok,
                );
            }
        }
    }

    /// Formulir profil baru (1) atau ganti nama (2).
    fn submit_profile_form(&self) {
        let name = self.ui.get_profile_form_name();
        let result = match self.ui.get_profile_form() {
            1 => {
                if !self.may_stop_live() || !self.commit_editor() {
                    return;
                }
                let created = {
                    let st = self.state.borrow();
                    Store::create_profile(&self.data_dir, &name, &st.library)
                };
                let image = self.state.borrow().library.background_image.clone();
                let from = self.profile_dir();
                created.map(|mut opened| {
                    if let Some(image) = image
                        && let Some(to) = opened.store.path().parent()
                    {
                        // Gagal menyalin tidak menggagalkan profil baru; latarnya
                        // cukup kembali ke warna.
                        opened.library.background_image = background::copy(&from, to, &image).ok();
                    }
                    self.use_profile(opened)
                })
            }
            2 => {
                let target = self.ui.get_profile_form_target();
                let renamed = {
                    let mut st = self.state.borrow_mut();
                    if target.as_str() == st.store.id() {
                        st.store.rename(&name)
                    } else {
                        rename_profile(&self.data_dir, &target, &name)
                    }
                };
                renamed.map(|()| {
                    self.refresh_profile_label();
                    self.refresh_profiles();
                    self.ui.set_profile_form(0);
                    self.sync_now();
                })
            }
            _ => Ok(()),
        };
        match result {
            Ok(()) => self.ui.set_profile_form_error(SharedString::new()),
            Err(e) => self.ui.set_profile_form_error(e.into()),
        }
    }

    fn delete_profile(&self, id: &str) {
        if id == self.state.borrow().store.id() {
            self.ui.set_profile_form_error(
                "Profil yang sedang dibuka tidak bisa dihapus. Buka profil lain dulu.".into(),
            );
            return;
        }
        let name = (0..self.profile_cards.row_count())
            .filter_map(|row| self.profile_cards.row_data(row))
            .find(|card| card.id.as_str() == id)
            .map(|card| card.name.to_string())
            .unwrap_or_default();
        let answer = dialog(
            Some(self.ui.window()),
            MessageLevel::Warning,
            "Hapus profil",
            &format!(
                "Hapus profil \"{name}\"?\n\n\
                 Lirik, ayat, dan susunan ibadah di profil ini tidak akan tampil lagi di \
                 Lentera. Berkasnya dipindahkan ke folder {DELETED_PROFILES_DIR} di folder \
                 data, jadi masih bisa dipulihkan secara manual."
            ),
            MessageButtons::YesNo,
        );
        if answer == MessageDialogResult::Yes {
            self.remove_profile_now(id);
        }
    }

    fn remove_profile_now(&self, id: &str) {
        match remove_profile(&self.data_dir, id) {
            Ok(()) => {
                self.refresh_profiles();
                self.status("Profil dihapus.", true);
                self.sync_profile_removed(id);
            }
            Err(e) => {
                dialog(
                    Some(self.ui.window()),
                    MessageLevel::Error,
                    "Profil tidak bisa dihapus",
                    &e,
                    MessageButtons::Ok,
                );
            }
        }
    }

    /// Mengganti profil yang terbuka. Pilihan monitor ikut perangkat, bukan
    /// profil, supaya layar proyektor tidak berpindah saat berganti profil.
    fn use_profile(&self, opened: Opened) {
        self.save_timer.stop();
        let background = {
            let mut st = self.state.borrow_mut();
            let monitor = st.library.monitor;
            st.store = opened.store;
            st.library = opened.library;
            st.library.monitor = monitor;
            st.selected = None;
            st.selected_service = None;
            st.page = 0;
            st.live = None;
            st.live_service = None;
            st.blackout = false;
            st.dirty = false;
            st.editing = false;
            st.filtered.clear();
            st.library.background as i32
        };
        self.ui.set_editing(false);
        self.ui.set_editor_dirty(false);
        self.ui.set_query(SharedString::new());
        self.ui.set_bg_index(background);
        self.output.set_bg_index(background);
        // Gambar latar ada di folder profil, dan id materi hanya berlaku di
        // profil itu.
        self.pictures.borrow_mut().clear();
        self.bg_thumbs.borrow_mut().clear();
        self.posters.borrow_mut().failed.clear();
        self.bg_target.set(None);
        self.apply_background();
        self.persist();
        self.refresh_library();
        self.refresh_service();
        self.refresh_live();
        self.select_first();
        self.refresh_profile_label();
        self.close_profiles();
        let name = self.state.borrow().store.name().to_owned();
        self.status(&format!("Profil {name} dibuka."), true);
        self.sync_now();
        self.make_posters();
    }

    // ----- Pembaruan dan penutupan -----

    fn check_updates(&self, source: Option<String>) {
        let ui = self.ui.as_weak();
        update::check_in_background(source, move |version| {
            let _ = ui.upgrade_in_event_loop(move |ui| {
                ui.set_status(
                    format!(
                        "Lentera {version} sudah diunduh dan akan dipasang saat Lentera ditutup."
                    )
                    .into(),
                );
                ui.set_status_ok(false);
                ui.set_update_version(version.into());
            });
        });
    }

    fn update_now(&self) {
        let version = self.ui.get_update_version();
        let answer = dialog(
            Some(self.ui.window()),
            MessageLevel::Info,
            "Perbarui Lentera",
            &format!(
                "Lentera akan ditutup, diperbarui ke {version}, lalu dibuka kembali.\n\
                 Layar proyektor ikut tertutup sebentar. Data tersimpan otomatis.\n\n\
                 Perbarui sekarang?"
            ),
            MessageButtons::YesNo,
        );
        if answer == MessageDialogResult::Yes {
            update::request_restart();
            self.close();
        }
    }

    fn close(&self) {
        self.commit_editor();
        let _ = self.output.hide();
        let _ = self.ui.hide();
        let _ = slint::quit_event_loop();
    }

    // ----- Uji alur otomatis (--ui-smoke-test) -----

    fn start_smoke(self: &Rc<Self>, report: PathBuf) {
        *self.smoke.borrow_mut() = Some(Smoke {
            step: 0,
            waits: 0,
            checks: Vec::new(),
            hold_until: None,
            linked: false,
            queued: None,
            report,
        });
        let weak = Rc::downgrade(self);
        self.smoke_timer
            .start(TimerMode::Repeated, Duration::from_millis(450), move || {
                if let Some(app) = weak.upgrade() {
                    app.smoke_tick();
                }
            });
    }

    /// Melompati langkah uji sampai `last`, misalnya uji video tanpa video uji.
    fn skip_smoke_steps(&self, last: u32) {
        if let Some(smoke) = self.smoke.borrow_mut().as_mut() {
            smoke.step = last + 1;
        }
    }

    fn check(&self, name: &str, ok: bool) {
        if let Some(smoke) = self.smoke.borrow_mut().as_mut() {
            smoke.waits = 0;
            smoke.checks.push((name.into(), ok));
        }
    }

    /// Mengulang langkah uji ini pada detak berikutnya. Dipakai untuk keadaan
    /// jendela yang berubah tidak seketika, misalnya animasi layar penuh macOS.
    /// `false` bila batas tunggu sudah habis.
    fn retry(&self) -> bool {
        self.retry_up_to(SMOKE_MAX_WAITS)
    }

    /// Seperti `retry`, dengan batas tunggu sendiri dalam detak 450 ms.
    fn retry_up_to(&self, waits: u32) -> bool {
        match self.smoke.borrow_mut().as_mut() {
            Some(smoke) if smoke.waits < waits => {
                smoke.waits += 1;
                smoke.step -= 1;
                true
            }
            _ => false,
        }
    }

    /// Latar umum yang sedang dipilih, atau nama kosong.
    fn smoke_general_background(&self) -> String {
        self.state
            .borrow()
            .library
            .background_image
            .clone()
            .unwrap_or_default()
    }

    /// Kotak latar `name` di galeri.
    fn background_tile(&self, name: &str) -> Option<BackgroundTile> {
        self.background_tiles.iter().find(|tile| tile.name == name)
    }

    /// Tab Alkitab tanpa referensi: tidak ada ayat, daftar kitab lengkap.
    fn books_listed(&self) -> bool {
        self.ui.get_bible_label().is_empty()
            && self.verse_rows.row_count() == 0
            && self.ui.get_bible_books_old().row_count() == 39
            && self.ui.get_bible_books_new().row_count() == 27
    }

    fn live_at(&self, item: u64, page: usize) -> bool {
        self.state
            .borrow()
            .live
            .as_ref()
            .is_some_and(|s| s.item == item && s.page == page)
    }

    fn output_fullscreen(&self) -> Option<bool> {
        self.output
            .window()
            .with_winit_window(|w| w.fullscreen().is_some())
    }

    fn smoke_tick(self: &Rc<Self>) {
        let step = match self.smoke.borrow_mut().as_mut() {
            Some(smoke) => {
                smoke.step += 1;
                smoke.step - 1
            }
            None => return,
        };
        match step {
            0 => {
                self.select_service(0);
                self.go_live();
                self.check("first_slide", self.live_at(1, 0));
            }
            1 => {
                self.navigate(true);
                self.check("next_slide", self.live_at(1, 1));
            }
            2 => {
                self.navigate(true);
                self.check("next_service_item", self.live_at(2, 0));
            }
            3 => {
                self.navigate(false);
                self.check("previous_service_item", self.live_at(1, 1));
                self.snapshot("ui-smoke-tayang.png", self.ui.window());
            }
            4 => {
                self.toggle_blackout();
                self.check(
                    "blackout",
                    self.state.borrow().blackout && self.output.get_dark(),
                );
            }
            5 => {
                self.toggle_blackout();
                if !self.state.borrow().fullscreen {
                    self.toggle_fullscreen();
                }
            }
            6 => {
                let ok = self.state.borrow().fullscreen && self.output_fullscreen() == Some(true);
                if !ok && self.retry() {
                    return;
                }
                self.check("fullscreen", ok);
                self.toggle_fullscreen();
            }
            7 => {
                let ok = !self.state.borrow().fullscreen && self.output_fullscreen() == Some(false);
                if !ok && self.retry() {
                    return;
                }
                self.check("windowed", ok);
                self.ui.set_query("BERSYUKUR".into());
                self.refresh_library();
                self.check("search", self.state.borrow().filtered == vec![1]);
                self.ui.set_query(SharedString::new());
                self.refresh_library();
                self.select_library(1);
                self.edit_current();
                self.ui.set_editor_title("Judul uji ✓".into());
                self.editor_edited();
                let saved = self.commit_editor();
                let title = self
                    .state
                    .borrow()
                    .store
                    .load()
                    .ok()
                    .and_then(|l| l.item(1).map(|i| i.title.clone()));
                self.check(
                    "unicode_edit_saved",
                    saved && title.as_deref() == Some("Judul uji ✓"),
                );
            }
            8 => {
                self.ui.set_editor_body("Satu\n\nDua\n\nTiga".into());
                self.editor_edited();
                self.check("editor_slides", self.editor_tiles.row_count() == 3);
                self.snapshot("ui-smoke-edit.png", self.ui.window());
            }
            9 => {
                self.close_editor();
                self.check(
                    "editor_closed",
                    !self.ui.get_editing() && self.slide_tiles.row_count() == 3,
                );
                self.snapshot("ui-smoke-output.png", self.output.window());
            }
            10 => {
                // Alkitab: tab kosong, lalu impor berkas TSV buatan (bukan
                // teks Alkitab).
                self.ui.set_left_tab(1);
                self.left_tab_changed(1);
                self.check(
                    "bible_empty",
                    self.bible.borrow().db.is_some()
                        && self.ui.get_bible_translations().row_count() == 0,
                );
                self.check("bible_view", self.ui.get_bible_view());
                self.snapshot("ui-smoke-alkitab-kosong.png", self.ui.window());
                let path = self.data_dir.join("alkitab-uji.tsv");
                let mut tsv = String::from("kitab\tpasal\tayat\tteks\n");
                // Satu ayat per kitab, supaya daftar kitab lengkap.
                for book in 1..=66 {
                    tsv.push_str(&format!("{book}\t1\t1\tTeks uji kitab {book} pasal 1.\n"));
                }
                for verse in 1..=36 {
                    tsv.push_str(&format!(
                        "43\t3\t{verse}\tTeks uji Yohanes 3:{verse}. {}\n",
                        "Kalimat pengisi untuk menguji panjang ayat. ".repeat(verse % 4 + 1)
                    ));
                }
                let read = std::fs::write(&path, tsv)
                    .map_err(|e| e.to_string())
                    .and_then(|()| {
                        self.open_bible();
                        self.bible_read_file(&path)
                    });
                self.check(
                    "bible_file_read",
                    read.is_ok()
                        && self.ui.get_bible_importing()
                        && self.ui.get_bible_import_code() == "AU",
                );
                self.snapshot("ui-smoke-alkitab-impor.png", self.ui.window());
                self.ui.set_bible_import_code("UJI".into());
                self.ui.set_bible_import_name("Terjemahan Uji".into());
                self.bible_import_save();
                self.check(
                    "bible_imported",
                    !self.ui.get_bible_importing()
                        && self.bible.borrow().translations.len() == 1
                        && self.ui.get_left_tab() == 1,
                );
                // Belum ada referensi: daftar kitab mengisi tempat daftar ayat.
                self.check("bible_books_listed", self.books_listed());
                self.snapshot("ui-smoke-alkitab-kitab.png", self.ui.window());
                // Klik Yohanes, lewat callback tampilan: pasal pertamanya
                // tampil, referensi siap dilanjutkan.
                self.ui.invoke_bible_book_clicked(43);
                self.check(
                    "bible_book_clicked",
                    self.ui.get_bible_ref() == "Yoh "
                        && self.ui.get_bible_label() == "Yohanes"
                        && self.ui.get_bible_chapter_title() == "Yohanes 1"
                        && self.ui.get_bible_next_chapter() == 2
                        && self.verse_rows.row_count() == 1
                        && !self.ui.get_bible_has_passage(),
                );
                // Klik kedua dari klik ganda jatuh di ayat yang baru tampil:
                // ayat itu tidak terpilih.
                let picked = self.bible_verse_clicked(0, false);
                self.check(
                    "bible_book_double_click",
                    !picked && self.ui.get_bible_ref() == "Yoh ",
                );
            }
            11 => {
                // Kotak referensi mengambil fokusnya di luar detak uji.
                let focused = !self.ui.get_bible_focus_end();
                if !focused && self.retry() {
                    return;
                }
                self.check("bible_book_focus", focused);
                self.snapshot("ui-smoke-alkitab-pasal.png", self.ui.window());
                // Kotak dikosongkan: daftar kitab tampil lagi.
                self.ui.set_bible_ref(SharedString::new());
                self.bible_lookup(true);
                self.check("bible_books_again", self.books_listed());
                // Referensi diketik di kotak cari, lalu Enter.
                self.ui.set_query("yoh 3:16-18".into());
                self.search_changed();
                let hinted = self.ui.get_query_reference() == "Yohanes 3:16-18"
                    && self.ui.get_left_tab() == 0
                    && !self.ui.get_bible_view();
                self.search_accepted();
                self.check(
                    "search_opens_bible",
                    hinted
                        && self.ui.get_query().is_empty()
                        && self.ui.get_left_tab() == 1
                        && self.ui.get_bible_view()
                        && self.ui.get_bible_ref() == "yoh 3:16-18",
                );
                let selected = self.state.borrow().selected;
                self.check(
                    "bible_lookup",
                    self.ui.get_bible_has_passage()
                        && self.ui.get_bible_label() == "Yohanes 3:16-18"
                        && selected.is_some_and(Library::is_scratch)
                        && self.slide_tiles.row_count() > 0
                        && self.verse_rows.row_count() == 36,
                );
                self.snapshot("ui-smoke-alkitab.png", self.ui.window());
            }
            12 => {
                // Shift+klik ayat 20: rentang dari ayat 16.
                self.bible_verse_clicked(19, true);
                self.check(
                    "bible_shift_click",
                    self.ui.get_bible_ref() == "Yoh 3:16-20"
                        && (0..self.verse_rows.row_count())
                            .filter_map(|row| self.verse_rows.row_data(row))
                            .filter(|row| row.picked)
                            .count()
                            == 5,
                );
                self.bible_go_live();
                let live = self.state.borrow().live.as_ref().map(|s| s.item);
                self.check("bible_live", live.is_some_and(Library::is_scratch));
                // Referensi ayat di bawah teks di layar proyektor.
                let projected = self.output.get_tile();
                self.check(
                    "projector_caption",
                    projected.verse
                        && projected.caption.starts_with("Yohanes 3:16")
                        && projected.caption.ends_with(" (UJI)"),
                );
                self.check(
                    "bible_history",
                    self.ui.get_bible_history().row_count() == 1
                        && self
                            .ui
                            .get_bible_history()
                            .row_data(0)
                            .is_some_and(|row| row.label == "Yohanes 3:16-20"),
                );
                let before = self.state.borrow().library.order().len();
                self.bible_add_to_service();
                let saved = self.state.borrow().store.load().ok().is_some_and(|l| {
                    l.order().len() == before + 1
                        && l.items.iter().any(|i| i.title == "Yohanes 3:16-20 (UJI)")
                });
                let st = self.state.borrow();
                let live_saved = st.live.as_ref().is_some_and(|s| {
                    !Library::is_scratch(s.item) && st.library.item(s.item).is_some()
                });
                drop(st);
                self.check("bible_saved_to_service", saved && live_saved);
                self.snapshot("ui-smoke-alkitab-tayang.png", self.output.window());
            }
            13 => {
                self.show_profiles();
                let first = self.profile_cards.row_data(0);
                self.check(
                    "profiles_listed",
                    self.profile_cards.row_count() == 1
                        && first.is_some_and(|c| c.current && c.name == DEFAULT_PROFILE_NAME),
                );
                // Membuat profil saat ada yang tayang: tayangan berhenti,
                // monitor proyektor tetap.
                let monitor = self.state.borrow().library.monitor;
                self.ui.set_profile_form(1);
                self.ui.set_profile_form_name("  Komisi Pemuda ✓ ".into());
                self.submit_profile_form();
                let st = self.state.borrow();
                let ok = st.store.name() == "Komisi Pemuda ✓"
                    && st.library.items.is_empty()
                    && st.live.is_none()
                    && st.library.monitor == monitor;
                drop(st);
                self.check(
                    "profile_created",
                    ok && !self.ui.get_picking_profile()
                        && self.library_rows.row_count() == 0
                        && self.ui.get_profile_name() == "Komisi Pemuda ✓",
                );
            }
            14 => {
                self.show_profiles();
                self.check("profile_cards", self.profile_cards.row_count() == 2);
                self.snapshot("ui-smoke-profil.png", self.ui.window());
            }
            15 => {
                let id_of = |name: &str| {
                    profiles(&self.data_dir)
                        .ok()
                        .and_then(|list| list.into_iter().find(|p| p.name == name))
                        .map(|p| p.id)
                        .unwrap_or_default()
                };
                let first = id_of(DEFAULT_PROFILE_NAME);
                self.ui.set_profile_form(2);
                self.ui.set_profile_form_target(first.as_str().into());
                self.ui.set_profile_form_name("Ibadah Umum".into());
                self.submit_profile_form();
                self.check("profile_renamed", id_of("Ibadah Umum") == first);
                self.choose_profile(&first);
                let title = self.state.borrow().library.item(1).map(|i| i.title.clone());
                self.check(
                    "profile_switched",
                    self.state.borrow().store.id() == first
                        && title.as_deref() == Some("Judul uji ✓")
                        && !self.ui.get_picking_profile(),
                );
            }
            16 => {
                let other = profiles(&self.data_dir)
                    .ok()
                    .and_then(|list| list.into_iter().find(|p| p.name == "Komisi Pemuda ✓"))
                    .map(|p| p.id)
                    .unwrap_or_default();
                self.remove_profile_now(&other);
                self.check(
                    "profile_removed",
                    profiles(&self.data_dir).is_ok_and(|list| list.len() == 1),
                );
                // Ukuran jendela terkecil yang didukung.
                self.ui
                    .window()
                    .set_size(slint::LogicalSize::new(1024.0, 640.0));
            }
            17 => {
                self.snapshot("ui-smoke-sempit.png", self.ui.window());
                // Impor banyak lagu (jalur yang sama dengan impor
                // EasyWorship): yang sudah ada dilewati, judul kembar diberi
                // nomor, lalu tersimpan.
                let title = "Lagu Impor Uji";
                let songs = [
                    (title, "Baris satu\n\nBaris dua"),
                    (title, "Lirik versi lain"),
                    ("LAGU IMPOR UJI", "baris satu, baris dua"),
                ]
                .map(|(t, c)| (t.to_owned(), c.to_owned()));
                let plan = self.state.borrow().library.plan_song_import(songs);
                let counted = (plan.songs.len(), plan.existing, plan.renamed) == (2, 1, 1);
                let added = self.add_imported_songs(plan);
                let saved = self
                    .state
                    .borrow()
                    .store
                    .load()
                    .ok()
                    .is_some_and(|l| l.items.iter().any(|i| i.title == "Lagu Impor Uji (2)"));
                let selected = self.state.borrow().selected;
                let first_selected = selected
                    .and_then(|id| {
                        self.state
                            .borrow()
                            .library
                            .item(id)
                            .map(|i| i.title.clone())
                    })
                    .is_some_and(|t| t == title);
                self.check(
                    "songs_imported",
                    counted && added == 2 && saved && first_selected,
                );
                self.ui.invoke_show_import_menu();
            }
            18 => {
                self.snapshot("ui-smoke-impor.png", self.ui.window());
                self.ui.invoke_close_import_menu();
                self.ui.invoke_show_about();
            }
            19 => {
                self.snapshot("ui-smoke-tentang.png", self.ui.window());
                self.ui.invoke_close_about();
                // Gambar latar: dibuat di folder data uji, lalu ditambahkan
                // lewat jalur yang sama dengan tombol Tambah gambar.
                let source = self.data_dir.join("Latar uji.png");
                let made = image::RgbImage::from_fn(1600, 900, |x, y| {
                    image::Rgb([(x / 7) as u8, (y / 4) as u8, 200 - (x / 9) as u8])
                })
                .save(&source);
                self.check("background_source", made.is_ok());
                self.add_background_files(vec![source]);
            }
            20 => {
                if self.adding.borrow().is_some() && self.retry() {
                    return;
                }
                let name = "Latar uji.jpg";
                let saved = self
                    .state
                    .borrow()
                    .store
                    .load()
                    .is_ok_and(|l| l.background_image.as_deref() == Some(name));
                let listed = background::list(&self.profile_dir()) == [name];
                self.check(
                    "background_added",
                    saved
                        && listed
                        && self.ui.get_has_bg_picture()
                        && self.output.get_has_picture(),
                );
                self.show_backgrounds(None);
            }
            21 => {
                self.snapshot("ui-smoke-latar.png", self.ui.window());
                self.check(
                    "background_listed",
                    self.background_tiles.row_count() == 1
                        && self.background_tiles.row_data(0).is_some_and(|t| t.on),
                );
                self.ui.invoke_close_backgrounds();
            }
            22 => {
                self.snapshot("ui-smoke-latar-slide.png", self.ui.window());
                self.snapshot("ui-smoke-latar-proyektor.png", self.output.window());
                // Latar materi: latar umum warna, materi terpilih memakai gambar
                // sendiri, lalu materi itu ditayangkan.
                self.background_changed(1);
                self.show_item_backgrounds();
                self.pick_background("Latar uji.jpg");
                let selected = self.state.borrow().selected;
                let own = |l: &Library| {
                    selected
                        .and_then(|id| l.item(id))
                        .and_then(|i| i.background.clone())
                };
                let name = Some("Latar uji.jpg".to_owned());
                let saved = self
                    .state
                    .borrow()
                    .store
                    .load()
                    .is_ok_and(|l| own(&l) == name && l.background_image.is_none());
                let picked = own(&self.state.borrow().library) == name;
                let gallery = self.ui.get_bg_for_item()
                    && self.background_tiles.row_data(0).is_some_and(|t| t.on);
                self.go_live();
                self.check(
                    "item_background",
                    saved
                        && picked
                        && gallery
                        && self.ui.get_current_background() == "Latar uji"
                        && self.ui.get_has_view_picture()
                        && !self.ui.get_has_bg_picture()
                        && self.ui.get_has_live_picture()
                        && self.output.get_has_picture(),
                );
            }
            23 => {
                self.snapshot("ui-smoke-latar-materi-galeri.png", self.ui.window());
                self.ui.invoke_close_backgrounds();
            }
            24 => {
                self.snapshot("ui-smoke-latar-materi.png", self.ui.window());
                self.snapshot("ui-smoke-latar-materi-proyektor.png", self.output.window());
                // Kembali ke latar umum (warna), lalu pasang lagi untuk uji hapus.
                self.use_general_background();
                self.check(
                    "item_background_general",
                    !self.ui.get_has_view_picture()
                        && !self.ui.get_has_live_picture()
                        && !self.output.get_has_picture()
                        && !self.selected_has_own_background(),
                );
                let name = "Latar uji.jpg";
                let selected = self.state.borrow().selected;
                self.use_background(selected, Some(name.to_owned()));
                self.use_background(None, Some(name.to_owned()));
                let both = self.selected_has_own_background() && self.ui.get_has_bg_picture();
                // Menghapus gambar melepasnya dari latar umum dan dari materi.
                self.remove_background_now(name);
                let library = self.state.borrow().library.clone();
                self.check(
                    "background_removed",
                    both && background::list(&self.profile_dir()).is_empty()
                        && !self.output.get_has_picture()
                        && !self.ui.get_has_view_picture()
                        && library.background_image.is_none()
                        && library.background_users(name) == 0
                        && self.pictures.borrow().is_empty(),
                );
            }
            // Video latar, hanya bila LENTERA_SMOKE_VIDEO menunjuk ke video uji.
            // Repositori tidak menyimpan video, dan tidak setiap Windows (misalnya
            // Windows Server di CI) punya Media Foundation.
            25 => {
                let Some(source) = smoke_video() else {
                    self.skip_smoke_steps(33);
                    return;
                };
                if !self.state.borrow().output_visible {
                    self.show_output();
                }
                self.bg_target.set(None);
                self.add_background_files(vec![source]);
            }
            26 => {
                if self.adding.borrow().is_some() && self.retry() {
                    return;
                }
                let general = self.state.borrow().library.background_image.clone();
                let name = general.clone().unwrap_or_default();
                let dir = self.profile_dir();
                self.show_backgrounds(None);
                self.check(
                    "video_added",
                    background::is_video(&name)
                        && background::list(&dir) == [name.clone()]
                        && background::has_poster(&dir, &name)
                        && self.ui.get_has_bg_picture()
                        && self
                            .background_tiles
                            .row_data(0)
                            .is_some_and(|t| t.video && t.on),
                );
                self.video_frames.store(0, Ordering::SeqCst);
            }
            27 => {
                // Proyektor terbuka: video berputar dan frame-nya tampil.
                let frames = self.video_frames.load(Ordering::SeqCst);
                if frames < 15 && self.retry() {
                    return;
                }
                self.snapshot("ui-smoke-video-galeri.png", self.ui.window());
                self.ui.invoke_close_backgrounds();
                self.check(
                    "video_playing",
                    self.video.borrow().is_some()
                        && frames >= 15
                        && self.output.get_has_picture()
                        && self.ui.get_live_caption().contains("latar video"),
                );
                // Slide berganti tanpa memulai video dari awal.
                let serial = self.video_serial.load(Ordering::SeqCst);
                self.navigate(true);
                self.check(
                    "video_keeps_playing",
                    self.video_serial.load(Ordering::SeqCst) == serial
                        && self.video.borrow().is_some(),
                );
            }
            28 => {
                // LENTERA_SMOKE_HOLD=<detik>: video diputar lebih lama di sini,
                // untuk mengukur RAM dan CPU dari luar.
                if let Some(hold) = std::env::var("LENTERA_SMOKE_HOLD")
                    .ok()
                    .and_then(|s| s.parse::<u64>().ok())
                {
                    let mut smoke = self.smoke.borrow_mut();
                    if let Some(smoke) = smoke.as_mut() {
                        let until = *smoke
                            .hold_until
                            .get_or_insert_with(|| Instant::now() + Duration::from_secs(hold));
                        if Instant::now() < until {
                            smoke.step -= 1;
                            return;
                        }
                    }
                }
                self.snapshot("ui-smoke-video-proyektor.png", self.output.window());
                // Gelapkan menghentikan video; memulihkan memutarnya lagi.
                self.toggle_blackout();
                let stopped = self.video.borrow().is_none();
                self.toggle_blackout();
                self.check("video_blackout", stopped && self.video.borrow().is_some());
                self.show_backgrounds(None);
            }
            // Komputer kedua: video dari akun datang tanpa gambar diam dan
            // gambar kecil, karena keduanya tidak ikut disinkron. Dulu gambar
            // diamnya tidak pernah dibuat (thread tampilan memakai COM
            // satu-thread), dan latar umum yang memakai video itu terlepas.
            29 => {
                let name = self.smoke_general_background();
                let folder = background::folder(&self.profile_dir());
                let _ = std::fs::remove_dir_all(folder.join("posters"));
                let _ = std::fs::remove_dir_all(folder.join("thumbs"));
                let cleared = !folder.join("posters").exists();
                // Jalur yang sama dengan latar yang selesai diunduh.
                self.background_arrived(&name);
                self.check(
                    "video_from_account_kept",
                    cleared
                        && background::is_video(&name)
                        && self.smoke_general_background() == name
                        && self.posters.borrow().busy
                        && !self.ui.get_has_bg_picture()
                        && self
                            .background_tile(&name)
                            .is_some_and(|t| t.on && t.preparing && !t.failed),
                );
                self.snapshot("ui-smoke-video-akun-menyiapkan.png", self.ui.window());
            }
            30 => {
                let name = self.smoke_general_background();
                let dir = self.profile_dir();
                let waiting = self.posters.borrow().busy || !background::has_poster(&dir, &name);
                if waiting && self.retry() {
                    return;
                }
                let saved = self
                    .state
                    .borrow()
                    .store
                    .load()
                    .is_ok_and(|l| l.background_image.as_deref() == Some(name.as_str()));
                self.check(
                    "video_from_account_poster",
                    background::has_poster(&dir, &name)
                        && saved
                        && self.ui.get_has_bg_picture()
                        && self
                            .background_tile(&name)
                            .is_some_and(|t| t.on && !t.preparing && t.picture.size().width > 0),
                );
                self.snapshot("ui-smoke-video-akun.png", self.ui.window());
                // Video lain yang datang selagi video diputar di proyektor
                // menunggu, supaya pemutarannya tidak tersendat.
                let second = smoke_second_video(&name);
                let folder = background::folder(&dir);
                let copied = std::fs::copy(folder.join(&name), folder.join(&second)).is_ok();
                self.background_arrived(&second);
                self.check(
                    "video_poster_waits_for_projector",
                    copied
                        && self.video.borrow().is_some()
                        && !self.posters.borrow().busy
                        && !background::has_poster(&dir, &second)
                        && self
                            .background_tile(&second)
                            .is_some_and(|t| t.video && t.preparing),
                );
                // Gelapkan menghentikan video; gambar diam yang menunggu dibuat
                // pada pemeriksaan ulang berikutnya (POSTER_PAUSE).
                self.toggle_blackout();
            }
            31 => {
                let second = smoke_second_video(&self.smoke_general_background());
                let dir = self.profile_dir();
                let waiting = self.posters.borrow().busy || !background::has_poster(&dir, &second);
                if waiting && self.retry_up_to(30) {
                    return;
                }
                self.check(
                    "video_poster_after_projector",
                    background::has_poster(&dir, &second)
                        && self
                            .background_tile(&second)
                            .is_some_and(|t| !t.preparing && t.picture.size().width > 0),
                );
                // Video yang tidak bisa dibuka di komputer ini; di sini berkas
                // yang bukan video.
                let _ = std::fs::write(background::folder(&dir).join(SMOKE_BROKEN_VIDEO), "x");
                self.background_arrived(SMOKE_BROKEN_VIDEO);
            }
            32 => {
                if self.posters.borrow().busy && self.retry() {
                    return;
                }
                let name = self.smoke_general_background();
                let dir = self.profile_dir();
                // Dicoba sekali, lalu tidak lagi; latar lain tidak terganggu.
                self.make_posters();
                self.check(
                    "video_poster_failure",
                    background::folder(&dir).join(SMOKE_BROKEN_VIDEO).is_file()
                        && !self.posters.borrow().busy
                        && self.poster_failure(&dir, SMOKE_BROKEN_VIDEO).is_some()
                        && self.background_tile(SMOKE_BROKEN_VIDEO).is_some_and(|t| {
                            t.failed && !t.preparing && t.picture.size().width == 0
                        })
                        && background::has_poster(&dir, &name)
                        && self
                            .background_tile(&name)
                            .is_some_and(|t| t.on && !t.failed),
                );
                self.snapshot("ui-smoke-video-rusak.png", self.ui.window());
                self.ui.invoke_close_backgrounds();
                // Video pertama diputar lagi.
                self.toggle_blackout();
                // Profil yang tersambung ke akun: materi yang tayang memakai
                // video yang tidak bisa dibuka di sini. Pilihannya tetap,
                // alasannya disebut, dan video latar umum terus berputar.
                if let Some(smoke) = self.smoke.borrow_mut().as_mut() {
                    smoke.linked = true;
                }
                let live = self.state.borrow().live.as_ref().map(|slide| slide.item);
                if let Some(id) = live {
                    let serial = self.video_serial.load(Ordering::SeqCst);
                    let playing = |app: &Self| {
                        let caption = app.ui.get_live_caption();
                        app.video.borrow().is_some()
                            && app.video_serial.load(Ordering::SeqCst) == serial
                            && caption.contains("latar video")
                            && !caption.contains(background_label(SMOKE_BROKEN_VIDEO))
                    };
                    let told = |app: &Self| app.ui.get_status().contains(NOT_SHOWN_HERE);
                    let broken = Some(SMOKE_BROKEN_VIDEO.to_owned());
                    self.use_background(Some(id), broken.clone());
                    let kept = self.state.borrow().library.item(id).map(|i| &i.background)
                        == Some(&broken);
                    self.check("video_hidden_kept", kept && told(self) && playing(self));
                    // Ubinnya diklik lagi, lalu materinya dipilih: alasannya
                    // disebut lagi.
                    self.ui.set_status(SharedString::new());
                    self.use_background(Some(id), broken.clone());
                    let again = told(self);
                    self.ui.set_status(SharedString::new());
                    self.select_library(ui_id(id));
                    self.check("video_hidden_reason_again", again && told(self));
                    self.ui.set_status(SharedString::new());
                    self.go_live();
                    self.check("video_hidden_live", told(self) && playing(self));
                    // Latar materi yang masih diunduh (berkasnya belum ada):
                    // video latar umum berhenti supaya unduhannya tidak
                    // menunggu, dan layar memakai gambar diamnya.
                    let stopped = |app: &Self, hidden: &str| {
                        let caption = app.ui.get_live_caption();
                        app.video.borrow().is_none()
                            && app.output.get_has_picture()
                            && caption.contains("latar video")
                            && !caption.contains(background_label(hidden))
                    };
                    let coming = Some(SMOKE_COMING.to_owned());
                    self.use_background(Some(id), coming.clone());
                    let kept = self.state.borrow().library.item(id).map(|i| &i.background)
                        == Some(&coming);
                    self.check(
                        "video_waits_for_download",
                        kept && stopped(self, SMOKE_COMING),
                    );
                    let queue = |app: &Self, name: Option<&str>| {
                        if let Some(smoke) = app.smoke.borrow_mut().as_mut() {
                            smoke.queued = name.map(str::to_owned);
                        }
                    };
                    // Versi baru video yang tidak bisa dibuka di sini menunggu
                    // diunduh, selagi berkas lamanya masih ada: video latar
                    // umum juga berhenti.
                    queue(self, Some(SMOKE_BROKEN_VIDEO));
                    self.use_background(Some(id), broken.clone());
                    self.check(
                        "video_waits_for_new_version",
                        stopped(self, SMOKE_BROKEN_VIDEO),
                    );
                    queue(self, None);
                    // Materi kembali memakai latar umum.
                    self.use_background(Some(id), None);
                    // Latar umum yang tidak tampil di sini: keterangan tayang
                    // menyebut warna yang tampil.
                    self.use_background(None, broken.clone());
                    let general = self.state.borrow().library.background_image == broken;
                    let caption = self.ui.get_live_caption();
                    self.check(
                        "video_hidden_general_caption",
                        general
                            && self.video.borrow().is_none()
                            && !self.output.get_has_picture()
                            && !caption.is_empty()
                            && !caption.contains("latar video"),
                    );
                    // Latar umum kembali ke video pertama, yang diputar lagi.
                    self.use_background(None, Some(name.clone()));
                } else {
                    self.check("video_hidden_kept", false);
                }
                if let Some(smoke) = self.smoke.borrow_mut().as_mut() {
                    smoke.linked = false;
                }
                // Kedua video tambahan dihapus lagi untuk uji hapus di bawah.
                self.remove_background_now(SMOKE_BROKEN_VIDEO);
                self.remove_background_now(&smoke_second_video(&name));
            }
            33 => {
                // Video yang sedang diputar bisa dihapus: pemutarnya dihentikan
                // dulu supaya Windows melepas berkasnya.
                let name = self.smoke_general_background();
                let dir = self.profile_dir();
                self.remove_background_now(&name);
                self.check(
                    "video_removed",
                    background::list(&dir).is_empty()
                        && !background::folder(&dir).join(&name).exists()
                        && self.video.borrow().is_none()
                        && !self.output.get_has_picture(),
                );
            }
            34 => {
                // Susunan tersimpan: duplikat Susunan utama, lalu ubah salinannya.
                // Slide yang tayang tidak berubah.
                let (main_before, live_before) = {
                    let st = self.state.borrow();
                    (st.library.service.clone(), st.live.clone())
                };
                self.service_form_open(2);
                let suggested = self.ui.get_service_form() == 2
                    && self.ui.get_service_form_name() == "Susunan utama (2)";
                self.ui.set_service_form_name("  Ibadah Natal ✓ ".into());
                self.service_form_submit();
                let copied = {
                    let st = self.state.borrow();
                    st.library.active_name() == "Ibadah Natal ✓"
                        && st.library.order() == main_before.as_slice()
                        && st.live == live_before
                };
                self.check(
                    "service_duplicated",
                    suggested
                        && copied
                        && self.ui.get_service_form() == 0
                        && self.ui.get_service_name() == "Ibadah Natal ✓"
                        && self.service_choices.row_count() == 2,
                );
                self.remove_service(0);
                let saved = self.state.borrow().store.load().ok().is_some_and(|l| {
                    l.services.len() == 1
                        && l.active.is_some()
                        && l.service == main_before
                        && l.order().len() + 1 == main_before.len()
                });
                self.check(
                    "service_copy_saved",
                    saved && self.service_rows.row_count() + 1 == main_before.len(),
                );
                self.ui.invoke_show_service_menu();
            }
            35 => {
                self.snapshot("ui-smoke-susunan-menu.png", self.ui.window());
                self.ui.invoke_close_service_menu();
                // Nama kembar ditolak, tanpa membedakan huruf besar/kecil.
                self.service_form_open(1);
                self.ui.set_service_form_name("IBADAH NATAL ✓".into());
                self.service_form_submit();
                self.check(
                    "service_name_taken",
                    self.ui.get_service_form() == 1 && !self.ui.get_service_form_error().is_empty(),
                );
            }
            36 => {
                self.snapshot("ui-smoke-susunan-nama.png", self.ui.window());
                self.ui.set_service_form_name("Kosong".into());
                self.service_form_submit();
                self.check(
                    "service_created",
                    self.ui.get_service_form() == 0
                        && self.service_rows.row_count() == 0
                        && self.ui.get_service_name() == "Kosong"
                        && self.service_choices.row_count() == 3,
                );
                self.use_service(0);
                let main_len = self.state.borrow().library.service.len();
                self.check(
                    "service_main_again",
                    self.ui.get_service_main()
                        && self.ui.get_service_name() == MAIN_SERVICE_NAME
                        && self.service_rows.row_count() == main_len,
                );
                // Ganti nama, lalu hapus.
                let natal = self
                    .state
                    .borrow()
                    .library
                    .services
                    .iter()
                    .find(|s| s.name == "Ibadah Natal ✓")
                    .map(|s| s.id)
                    .unwrap_or(0);
                self.use_service(ui_id(natal));
                self.service_form_open(3);
                self.ui.set_service_form_name("Natal".into());
                self.service_form_submit();
                let renamed = self.ui.get_service_name() == "Natal";
                self.remove_saved_service(natal, "Natal");
                let saved = self
                    .state
                    .borrow()
                    .store
                    .load()
                    .is_ok_and(|l| l.services.len() == 1 && l.active.is_none());
                self.check(
                    "service_removed",
                    renamed
                        && saved
                        && self.ui.get_service_main()
                        && self.service_choices.row_count() == 2,
                );
            }
            _ => {
                self.smoke_timer.stop();
                self.write_smoke_report();
                self.close();
            }
        }
    }

    fn write_smoke_report(&self) {
        let Some(smoke) = self.smoke.borrow_mut().take() else {
            return;
        };
        let (output_visible, data_saved) = {
            let st = self.state.borrow();
            (st.output_visible, st.store.path().exists())
        };
        let failed: Vec<&str> = smoke
            .checks
            .iter()
            .filter(|(_, ok)| !ok)
            .map(|(name, _)| name.as_str())
            .collect();
        let report = serde_json::json!({
            "ok": failed.is_empty(),
            "failed": failed,
            "checks": smoke.checks,
            "version": VERSION,
            "ui": "slint",
            "output_window": output_visible,
            "monitors": self.monitors.borrow().len(),
            "data_saved": data_saved,
        });
        let _ = std::fs::write(
            &smoke.report,
            serde_json::to_vec_pretty(&report).unwrap_or_default(),
        );
    }

    #[cfg(feature = "snapshot")]
    fn snapshot(&self, name: &str, window: &slint::Window) {
        let dir = self
            .smoke
            .borrow()
            .as_ref()
            .and_then(|s| s.report.parent().map(|p| p.to_path_buf()));
        let (Some(dir), Ok(buffer)) = (dir, window.take_snapshot()) else {
            return;
        };
        let Ok(file) = std::fs::File::create(dir.join(name)) else {
            return;
        };
        let mut encoder = png::Encoder::new(
            std::io::BufWriter::new(file),
            buffer.width(),
            buffer.height(),
        );
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        if let Ok(mut writer) = encoder.write_header() {
            let _ = writer.write_image_data(buffer.as_bytes());
        }
    }

    #[cfg(not(feature = "snapshot"))]
    fn snapshot(&self, _name: &str, _window: &slint::Window) {}
}

/// Nomor grup ikon di resource lentera.exe (ditulis oleh build.rs).
#[cfg(windows)]
const APP_ICON: u16 = 1;

/// Memasang ikon title bar (16 px) dan taskbar (32 px) dari resource
/// lentera.exe sesuai skala layar jendela, supaya Windows memakai gambar kecil
/// yang memang digambar untuk ukuran itu, bukan ikon besar yang diperkecil.
#[cfg(windows)]
fn window_icons(window: &slint::Window) {
    use winit::platform::windows::{IconExtWindows, WindowExtWindows};
    use winit::window::Icon;
    window.with_winit_window(|w| {
        let size = |logical: f64| {
            let px = (logical * w.scale_factor()).round() as u32;
            Some(PhysicalSize::new(px, px))
        };
        if let Ok(icon) = Icon::from_resource(APP_ICON, size(16.0)) {
            w.set_window_icon(Some(icon));
        }
        if let Ok(icon) = Icon::from_resource(APP_ICON, size(32.0)) {
            w.set_taskbar_icon(Some(icon));
        }
    });
}

/// Di macOS ikon aplikasi berasal dari paket .app, bukan dari jendela.
#[cfg(not(windows))]
fn window_icons(_window: &slint::Window) {}

/// Bekal membuka jendela operator, disiapkan sebelum layar masuk.
struct Launch {
    dir: PathBuf,
    lock: DataLock,
    smoke: bool,
    update_source: Option<String>,
}

fn run(args: &Args) -> Result<(), String> {
    if args.smoke && args.data_dir.is_none() {
        return Err("Pengujian UI wajib memakai --data-dir terpisah.".into());
    }
    let dir = args.data_dir.clone().unwrap_or_else(default_data_dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Folder data tidak bisa dibuat: {e}"))?;
    let lock = DataLock::acquire(&dir.join(LOCK_FILE))?;

    let backend = slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into());
    // Ikon jendela sejak dibuat (operator, proyektor, dan layar masuk).
    // Ukuran pastinya dipasang lagi oleh `window_icons` setelah skala layar
    // diketahui.
    #[cfg(windows)]
    let backend = backend.with_winit_window_attributes_hook(|attributes| {
        use winit::platform::windows::{IconExtWindows, WindowAttributesExtWindows};
        let icon = || winit::window::Icon::from_resource(APP_ICON, None).ok();
        attributes
            .with_window_icon(icon())
            .with_taskbar_icon(icon())
    });
    backend
        .select()
        .map_err(|e| format!("Tampilan tidak bisa dimulai: {e}"))?;

    let launch = Launch {
        dir: dir.clone(),
        lock,
        smoke: args.smoke,
        update_source: args.update_source.clone(),
    };
    // Jendela operator; dibuat sekarang, atau setelah masuk ke akun.
    let app: Rc<RefCell<Option<Rc<App>>>> = Rc::default();
    let mut login = None;
    match akun::server(args.server.as_deref(), args.smoke) {
        None => *app.borrow_mut() = Some(open_app(launch)?),
        Some(server) => match akun::saved_account(&server, &dir) {
            Some(account) => {
                let opened = open_app(launch)?;
                opened.start_sync(account);
                *app.borrow_mut() = Some(opened);
            }
            None => login = Some(akun::sign_in_first(server, launch, app.clone())?),
        },
    }

    slint::run_event_loop().map_err(|e| e.to_string())?;
    drop(login);
    // Melepas kunci folder data sebelum pembaruan dipasang.
    drop(app);
    Ok(())
}

/// Membuka profil terakhir dan menampilkan jendela operator.
fn open_app(launch: Launch) -> Result<Rc<App>, String> {
    let Launch {
        dir,
        lock,
        smoke,
        update_source,
    } = launch;
    // Profil pertama; dibuat (dan `library.json` lama dipindahkan) bila belum ada.
    let Opened {
        store,
        library,
        fresh: is_new,
    } = Store::open(&dir)?;

    let app = App::new(library, store, lock, dir.clone())?;
    app.connect();
    app.refresh_library();
    app.refresh_service();
    app.refresh_live();
    app.select_first();
    app.refresh_profile_label();
    app.persist();
    // Video yang belum punya gambar diam, misalnya yang sudah diunduh dari
    // akun oleh versi lama.
    app.make_posters();
    // Lebih dari satu profil: tanyakan dulu siapa yang memakai. Profil yang
    // terakhir dibuka sudah terbuka di belakangnya.
    if !smoke && app.refresh_profiles() > 1 {
        app.show_profiles();
    }
    app.ui.show().map_err(|e| e.to_string())?;

    let weak = Rc::downgrade(&app);
    let smoke = smoke.then(|| dir.join("ui-smoke-result.json"));
    Timer::single_shot(Duration::from_millis(300), move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        window_icons(app.ui.window());
        app.refresh_monitors();
        if is_new && app.monitors.borrow().len() > 1 {
            app.state.borrow_mut().library.monitor = 1;
            app.ui.set_monitor_index(1);
            app.persist();
        }
        match smoke {
            Some(report) => app.start_smoke(report),
            None => app.check_updates(update_source),
        }
    });
    Ok(app)
}

fn main() {
    update::startup();
    let args = parse_args();
    if let Err(error) = run(&args) {
        dialog(
            None,
            MessageLevel::Error,
            "Lentera tidak bisa dibuka",
            &error,
            MessageButtons::Ok,
        );
        std::process::exit(1);
    }
    update::apply_after_exit(&args.raw);
}

#[cfg(test)]
mod tests {
    use super::{Posters, changed_rows, file_stamp};

    #[test]
    fn poster_failure_lasts_while_the_file_stays_the_same() {
        let folder =
            std::env::temp_dir().join(format!("lentera-uji-gambar-diam-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("Video.mp4");
        std::fs::write(&file, "x").unwrap();
        let mut posters = Posters::default();
        posters.fail("Video.mp4", file_stamp(&file), "Rusak.".to_owned());
        assert_eq!(posters.failure(&folder, "Video.mp4"), Some("Rusak."));
        assert!(posters.tried_lately("video.mp4"));
        assert_eq!(posters.failure(&folder, "Lain.mp4"), None);
        assert!(!posters.tried_lately("Lain.mp4"));
        // Ditimpa dengan isi lain, misalnya lewat Explorer: kegagalannya tidak
        // berlaku lagi, tetapi tetap tercatat sampai dicoba lagi.
        std::fs::write(&file, "xy").unwrap();
        assert_eq!(posters.failure(&folder, "Video.mp4"), None);
        assert!(posters.tried("VIDEO.mp4"));
        posters.fail("Video.mp4", file_stamp(&file), "Rusak lagi.".to_owned());
        assert_eq!(posters.failure(&folder, "Video.mp4"), Some("Rusak lagi."));
        std::fs::remove_file(&file).unwrap();
        assert_eq!(posters.failure(&folder, "Video.mp4"), None);
        posters.forget("video.MP4");
        assert!(!posters.tried("Video.mp4") && !posters.tried_lately("Video.mp4"));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn changed_rows_only_when_the_list_keeps_its_rows() {
        let old = [("a", 1), ("b", 2), ("c", 3)];
        let key = |row: &(&'static str, i32)| row.0;
        assert_eq!(changed_rows(&old, &old, key), Some(vec![]));
        assert_eq!(
            changed_rows(&old, &[("a", 1), ("b", 5), ("c", 3)], key),
            Some(vec![1])
        );
        assert_eq!(
            changed_rows(&old, &[("a", 0), ("b", 2), ("c", 4)], key),
            Some(vec![0, 2])
        );
        // Baris bertambah, berkurang, atau pindah tempat: seluruh model diganti.
        assert_eq!(changed_rows(&old, &old[..2], key), None);
        assert_eq!(
            changed_rows(&old, &[("a", 1), ("b", 2), ("c", 3), ("d", 4)], key),
            None
        );
        assert_eq!(
            changed_rows(&old, &[("a", 1), ("c", 3), ("b", 2)], key),
            None
        );
        assert_eq!(
            changed_rows(&old, &[("a", 1), ("b", 2), ("d", 3)], key),
            None
        );
    }
}
