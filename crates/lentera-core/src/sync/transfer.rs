//! Unggah dan unduh berkas latar galeri, sedikit demi sedikit.
//!
//! Sinkron hanya bertukar catatan galeri. Berkasnya dipindahkan oleh
//! [`Transfers`], satu langkah kecil setiap kali [`Transfers::step`]
//! dipanggil (di thread lain, karena langkahnya memblokir):
//!
//! 1. menghitung SHA-256 berkas latar baru atau yang diganti;
//! 2. mengunggah berkas yang belum ada di server, per potongan 4 MB, supaya
//!    sinkron berikutnya bisa mengirim catatannya;
//! 3. mengunduh latar dari komputer lain, yang kecil lebih dulu, ke
//!    `backgrounds/.unduh/<sha256>.part`, lalu memasangnya setelah isinya
//!    diperiksa.
//!
//! Unggahan dan unduhan yang terputus dilanjutkan dari byte terakhir.

use std::{
    collections::{HashMap, HashSet},
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

use sha2::{Digest, Sha256};

use super::{
    Api, ApiError,
    db::SyncDb,
    gallery::{Job, stat},
};
use crate::background::{self, DOWNLOADS_DIR};

/// Ukuran satu potongan unggahan dan unduhan. Server menerima sampai 8 MB.
pub const CHUNK_BYTES: u64 = 4 << 20;
/// Berapa kali server boleh menolak posisi potongan berturut-turut sebelum
/// unggahan itu ditunda.
const MAX_CONFLICTS: u32 = 5;

/// Hasil satu langkah [`Transfers::step`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Work {
    /// Tidak ada lagi yang perlu dipindahkan sampai [`Transfers::refresh`].
    Idle,
    /// Isi satu latar selesai dihitung.
    Hashed {
        name: String,
    },
    Uploading {
        name: String,
        done: u64,
        total: u64,
    },
    /// Satu berkas selesai diunggah. Sinkronkan supaya catatannya terkirim.
    Uploaded {
        name: String,
    },
    Downloading {
        name: String,
        done: u64,
        total: u64,
    },
    /// Satu latar dari server terpasang di profil ini.
    Installed {
        profile: String,
        name: String,
    },
    /// Galeri profil ini berubah, misalnya latar di sini diberi nama lain.
    /// `library` = materi atau latar umum ikut berubah.
    Changed {
        profile: String,
        library: bool,
    },
    /// Masalah yang perlu diketahui operator. Pemindahan lain jalan terus.
    Problem(String),
    /// Satu latar dilewati sampai putaran berikutnya; masalahnya sudah
    /// dilaporkan sebelumnya.
    Skipped,
}

struct Upload {
    profile: String,
    name: String,
    sha256: String,
    received: u64,
}

enum Failure {
    Api(ApiError),
    Local(String),
}

impl From<String> for Failure {
    fn from(e: String) -> Self {
        Failure::Local(e)
    }
}

/// Antrean pemindahan berkas latar untuk semua profil akun di folder data
/// yang sudah sinkron dengan server yang menyimpan latar.
pub struct Transfers {
    data_dir: PathBuf,
    account: String,
    /// Video ikut diunduh.
    pub videos: bool,
    /// Profil yang dikerjakan lebih dulu, biasanya yang sedang dibuka.
    pub first: Option<String>,
    /// Profil putaran ini; `None` = dihitung lagi di langkah berikutnya.
    profiles: Option<Vec<String>>,
    scanned: HashSet<String>,
    /// Latar yang dilewati sampai [`Transfers::refresh`]: profil → nama
    /// (huruf kecil).
    skip: HashMap<String, HashSet<String>>,
    /// Masalah yang sudah dilaporkan, supaya tidak berulang setiap sinkron.
    reported: HashSet<String>,
    uploads_blocked: bool,
    stopped: bool,
    upload: Option<Upload>,
    conflicts: u32,
}

impl Transfers {
    pub fn new(data_dir: impl Into<PathBuf>, account: impl Into<String>) -> Self {
        Self {
            data_dir: data_dir.into(),
            account: account.into(),
            videos: true,
            first: None,
            profiles: None,
            scanned: HashSet::new(),
            skip: HashMap::new(),
            reported: HashSet::new(),
            uploads_blocked: false,
            stopped: false,
            upload: None,
            conflicts: 0,
        }
    }

    /// Mulai putaran baru: periksa lagi folder latar dan coba lagi latar yang
    /// tadi dilewati. Panggil setelah sinkron atau setelah galeri diubah.
    pub fn refresh(&mut self) {
        self.profiles = None;
        self.scanned.clear();
        self.skip.clear();
        self.uploads_blocked = false;
        self.stopped = false;
        self.upload = None;
        self.conflicts = 0;
    }

    /// Mengerjakan satu langkah kecil: menghitung satu berkas, mengirim atau
    /// mengunduh satu potongan, atau memasang satu latar. Galat jaringan,
    /// sesi berakhir, dan server sibuk dikembalikan sebagai `Err`; langkah
    /// yang sama diulang setelahnya.
    pub fn step(&mut self, api: &dyn Api) -> Result<Work, ApiError> {
        if self.stopped {
            return Ok(Work::Idle);
        }
        let ids = match &self.profiles {
            Some(ids) => ids.clone(),
            None => {
                let ids = self.eligible();
                self.profiles = Some(ids.clone());
                ids
            }
        };
        for id in &ids {
            let db = match SyncDb::open(&self.data_dir, id) {
                Ok(db) => db,
                Err(e) => return Ok(self.drop_profile(id, e)),
            };
            if self.scanned.insert(id.clone()) {
                match db.scan_backgrounds() {
                    Ok(true) => {
                        return Ok(Work::Changed {
                            profile: id.clone(),
                            library: false,
                        });
                    }
                    Ok(false) => {}
                    Err(e) => return Ok(self.drop_profile(id, e)),
                }
            }
            match self.work_on(api, id, &db) {
                Ok(Some(work)) => return Ok(work),
                Ok(None) => {}
                Err(Failure::Api(e)) => return Err(e),
                Err(Failure::Local(e)) => return Ok(self.drop_profile(id, e)),
            }
        }
        for id in &ids {
            if let Ok(db) = SyncDb::open(&self.data_dir, id) {
                clean_downloads(&db);
            }
        }
        Ok(Work::Idle)
    }

    /// Profil yang tersambung ke akun ini dan sudah menyimpan latar di server.
    fn eligible(&self) -> Vec<String> {
        let Ok(list) = crate::profiles(&self.data_dir) else {
            return Vec::new();
        };
        let mut ids: Vec<String> = list
            .into_iter()
            .map(|p| p.id)
            .filter(|id| {
                SyncDb::open(&self.data_dir, id).is_ok_and(|db| {
                    db.info()
                        .is_ok_and(|info| info.account == self.account && info.state.is_empty())
                        && db.backgrounds_ready().unwrap_or(false)
                })
            })
            .collect();
        if let Some(first) = &self.first
            && let Some(at) = ids.iter().position(|id| id == first)
        {
            let first = ids.remove(at);
            ids.insert(0, first);
        }
        ids
    }

    fn drop_profile(&mut self, id: &str, e: String) -> Work {
        if let Some(ids) = &mut self.profiles {
            ids.retain(|other| other != id);
        }
        self.problem(format!("Latar profil {id} tidak bisa disinkron.\n{e}"))
    }

    fn problem(&mut self, message: String) -> Work {
        if self.reported.insert(message.clone()) {
            Work::Problem(message)
        } else {
            Work::Skipped
        }
    }

    fn skip(&mut self, profile: &str, name: &str) {
        self.skip
            .entry(profile.to_owned())
            .or_default()
            .insert(name.to_lowercase());
    }

    fn work_on(&mut self, api: &dyn Api, id: &str, db: &SyncDb) -> Result<Option<Work>, Failure> {
        let skip = self.skip.get(id).cloned().unwrap_or_default();
        if let Some(job) = db.next_hash(&skip)? {
            return self.hash(id, db, job).map(Some);
        }
        if !self.uploads_blocked
            && !db.read_only()?
            && let Some(job) = db.next_upload(&skip)?
        {
            return self.upload(api, id, db, job).map(Some);
        }
        if let Some(job) = db.next_download(&skip, self.videos)? {
            return self.download(api, id, db, job).map(Some);
        }
        Ok(None)
    }

    fn hash(&mut self, id: &str, db: &SyncDb, job: Job) -> Result<Work, Failure> {
        let path = background::folder(&db.profile_dir()).join(&job.name);
        if stat(&path) != Some((job.file_size, job.file_time)) {
            // Berkasnya berubah lagi sejak diperiksa.
            db.scan_backgrounds()?;
            return Ok(Work::Hashed { name: job.name });
        }
        let sha256 = match hash_file(&path) {
            Ok(sha256) => sha256,
            Err(e) => {
                self.skip(id, &job.name);
                return Ok(self.problem(format!("Latar {} tidak bisa dibaca.\n{e}", job.name)));
            }
        };
        if stat(&path) != Some((job.file_size, job.file_time)) {
            return Ok(Work::Hashed { name: job.name });
        }
        let changes = db.set_hash(&job.name, job.file_size, job.file_time, &sha256)?;
        if changes.gallery || changes.library {
            return Ok(Work::Changed {
                profile: id.to_owned(),
                library: changes.library,
            });
        }
        Ok(Work::Hashed { name: job.name })
    }

    fn upload(&mut self, api: &dyn Api, id: &str, db: &SyncDb, job: Job) -> Result<Work, Failure> {
        let kind = if background::is_video(&job.name) {
            "video"
        } else {
            "image"
        };
        let cached = self
            .upload
            .take()
            .filter(|u| u.profile == id && u.name == job.name && u.sha256 == job.sha256);
        let received = match cached {
            Some(upload) => upload.received,
            None => match api.begin_blob(&job.sha256, job.size, kind) {
                Ok(status) if status.complete => {
                    db.set_uploaded(&job.name, &job.sha256)?;
                    return Ok(Work::Uploaded { name: job.name });
                }
                Ok(status) => status.received,
                Err(e) => return self.upload_failed(id, db, &job, e),
            },
        };
        if received >= job.size {
            self.skip(id, &job.name);
            return Ok(Work::Uploading {
                name: job.name,
                done: received,
                total: job.size,
            });
        }
        let path = background::folder(&db.profile_dir()).join(&job.name);
        let chunk = match read_range(&path, received, CHUNK_BYTES.min(job.size - received)) {
            Ok(chunk) => chunk,
            Err(e) => {
                // Berkasnya diganti atau dihapus: dihitung lagi.
                db.scan_backgrounds()?;
                self.skip(id, &job.name);
                return Ok(self.problem(format!("Latar {} tidak bisa dibaca.\n{e}", job.name)));
            }
        };
        match api.put_blob(&job.sha256, received, &chunk) {
            Ok(status) if status.complete => {
                self.conflicts = 0;
                db.set_uploaded(&job.name, &job.sha256)?;
                Ok(Work::Uploaded { name: job.name })
            }
            Ok(status) => {
                self.conflicts = 0;
                self.upload = Some(Upload {
                    profile: id.to_owned(),
                    name: job.name.clone(),
                    sha256: job.sha256,
                    received: status.received,
                });
                Ok(Work::Uploading {
                    name: job.name,
                    done: status.received,
                    total: job.size,
                })
            }
            Err(e) => self.upload_failed(id, db, &job, e),
        }
    }

    fn upload_failed(
        &mut self,
        id: &str,
        db: &SyncDb,
        job: &Job,
        e: ApiError,
    ) -> Result<Work, Failure> {
        self.upload = None;
        match (e.status, e.code.as_str()) {
            (0 | 401 | 429, _) => Err(Failure::Api(e)),
            (501 | 503, _) => {
                // Server ini tidak menyimpan berkas latar.
                self.stopped = true;
                Ok(self.problem(e.message))
            }
            (507, _) | (422, "storage_full") => {
                self.uploads_blocked = true;
                Ok(self.problem(e.message))
            }
            (status, _) if status >= 500 => Err(Failure::Api(e)),
            (409, _) | (404, _) if self.conflicts < MAX_CONFLICTS => {
                // Posisi berbeda (unggahan yang sama dari komputer lain) atau
                // unggahan lama sudah dibuang: mulai lagi dari jawaban server.
                self.conflicts += 1;
                Ok(Work::Uploading {
                    name: job.name.clone(),
                    done: 0,
                    total: job.size,
                })
            }
            (422, _) if e.field.as_deref() == Some("sha256") => {
                // Isinya berubah selama diunggah.
                db.rehash(&job.name)?;
                Ok(Work::Hashed {
                    name: job.name.clone(),
                })
            }
            _ => {
                self.conflicts = 0;
                self.skip(id, &job.name);
                Ok(self.problem(format!(
                    "Latar {} tidak bisa diunggah.\n{}",
                    job.name, e.message
                )))
            }
        }
    }

    fn download(
        &mut self,
        api: &dyn Api,
        id: &str,
        db: &SyncDb,
        job: Job,
    ) -> Result<Work, Failure> {
        let dir = db.profile_dir();
        let downloads = background::folder(&dir).join(DOWNLOADS_DIR);
        let part = downloads.join(format!("{}.part", job.sha256));
        let mut have = fs::metadata(&part).map_or(0, |m| m.len());
        if have > job.size {
            let _ = fs::remove_file(&part);
            have = 0;
        }
        if have < job.size {
            let len = CHUNK_BYTES.min(job.size - have);
            let bytes = match api.get_background(id, &job.sha256, have, len) {
                Ok(bytes) => bytes,
                Err(e) => return self.download_failed(id, &job, &part, e),
            };
            if bytes.is_empty() || bytes.len() as u64 > len {
                let _ = fs::remove_file(&part);
                self.skip(id, &job.name);
                return Ok(self.problem(format!(
                    "Latar {} tidak bisa diunduh: jawaban server tidak sesuai.",
                    job.name
                )));
            }
            let written = fs::create_dir_all(&downloads).and_then(|()| append(&part, have, &bytes));
            if let Err(e) = written {
                self.skip(id, &job.name);
                return Ok(self.problem(format!("Latar {} tidak bisa disimpan.\n{e}", job.name)));
            }
            have += bytes.len() as u64;
            if have < job.size {
                return Ok(Work::Downloading {
                    name: job.name,
                    done: have,
                    total: job.size,
                });
            }
        }
        match hash_file(&part) {
            Ok(sha256) if sha256 == job.sha256 => {}
            _ => {
                let _ = fs::remove_file(&part);
                self.skip(id, &job.name);
                return Ok(self.problem(format!(
                    "Latar {} rusak saat diunduh; dicoba lagi nanti.",
                    job.name
                )));
            }
        }
        match db.install(&job.name, &job.sha256, &part) {
            Ok(true) => Ok(Work::Installed {
                profile: id.to_owned(),
                name: job.name,
            }),
            Ok(false) => Ok(Work::Changed {
                profile: id.to_owned(),
                library: false,
            }),
            Err(e) => {
                // Misalnya video lama sedang diputar: dicoba lagi nanti.
                self.skip(id, &job.name);
                Ok(self.problem(e))
            }
        }
    }

    fn download_failed(
        &mut self,
        id: &str,
        job: &Job,
        part: &Path,
        e: ApiError,
    ) -> Result<Work, Failure> {
        match e.status {
            0 | 401 | 429 => Err(Failure::Api(e)),
            501 | 503 => {
                self.stopped = true;
                Ok(self.problem(e.message))
            }
            416 => {
                // Unduhan lama tidak cocok lagi dengan berkas di server.
                let _ = fs::remove_file(part);
                Ok(Work::Downloading {
                    name: job.name.clone(),
                    done: 0,
                    total: job.size,
                })
            }
            status if status >= 500 => Err(Failure::Api(e)),
            _ => {
                self.skip(id, &job.name);
                Ok(self.problem(format!(
                    "Latar {} tidak bisa diunduh.\n{}",
                    job.name, e.message
                )))
            }
        }
    }
}

/// Membuang unduhan yang tidak ditunggu lagi.
fn clean_downloads(db: &SyncDb) {
    let downloads = background::folder(&db.profile_dir()).join(DOWNLOADS_DIR);
    let Ok(entries) = fs::read_dir(&downloads) else {
        return;
    };
    let Ok(wanted) = db.wanted_downloads() else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let name = entry.file_name().to_string_lossy().into_owned();
        let keep = name
            .strip_suffix(".part")
            .is_some_and(|sha| wanted.contains(sha));
        if !keep {
            let _ = fs::remove_file(entry.path());
        }
    }
    let _ = fs::remove_dir(&downloads);
}

/// SHA-256 isi berkas, dalam huruf heksadesimal kecil.
pub(crate) fn hash_file(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 1 << 20];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex(&hasher.finalize()))
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(DIGITS[usize::from(byte >> 4)] as char);
        text.push(DIGITS[usize::from(byte & 15)] as char);
    }
    text
}

fn read_range(path: &Path, offset: u64, len: u64) -> io::Result<Vec<u8>> {
    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(offset))?;
    let mut chunk = Vec::with_capacity(len as usize);
    file.take(len).read_to_end(&mut chunk)?;
    if (chunk.len() as u64) < len {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "berkas lebih pendek daripada yang dicatat",
        ));
    }
    Ok(chunk)
}

/// Menambahkan `bytes` ke unduhan `part` yang panjangnya `at`.
fn append(part: &Path, at: u64, bytes: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(part)?;
    file.set_len(at)?;
    file.seek(SeekFrom::Start(at))?;
    file.write_all(bytes)?;
    file.sync_data()
}
