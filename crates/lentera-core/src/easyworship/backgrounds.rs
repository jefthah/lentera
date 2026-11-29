//! Latar gambar dan video dari EasyWorship.
//!
//! Yang dibaca:
//!
//! - EasyWorship 2009: galeri latar (`BackGrounds.DB`) dan latar sendiri
//!   lagu (`Songs.DB`, kolom `BK …`). Keduanya mencatat letak berkas asli
//!   dan, untuk gambar, salinan gambarnya di berkas `.MB`.
//! - EasyWorship 6–8: pustaka media (`Media.db`), tema lagu dan ayat, serta
//!   tata letak sendiri lagu (`PresentationLayouts.db`). Gambar dan video
//!   tema dicatat sebagai elemen latar (jenis 0) di slide tema.
//!
//! Gambar slide presentasi (PowerPoint yang diimpor ke EasyWorship) dan audio
//! tidak ikut, begitu juga latar warna dan gradien. Berkas EasyWorship hanya
//! dibaca.
//!
//! Letak berkas yang dicatat EasyWorship sering sudah tidak berlaku, misalnya
//! karena videonya dulu di flashdisk atau database disalin ke komputer lain.
//! Berkas seperti itu dicari menurut namanya di folder yang ditunjuk pengguna
//! ([`SearchIndex`]). Untuk gambar EasyWorship 2009, salinan di database
//! dipakai bila berkas aslinya tidak ketemu.

use super::{Song, open_sqlite, paradox, song};
use crate::import::{base_title, fold};
use crate::{Kind, Library, background};
use rusqlite::{Connection, types::ValueRef};
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// Asal satu latar di EasyWorship.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Origin {
    /// Galeri latar EasyWorship 2009.
    Gallery2009,
    /// Latar sendiri lagu EasyWorship 2009.
    Song2009,
    /// Pustaka media EasyWorship 6–8.
    Media,
    /// Tema lagu atau ayat EasyWorship 6–8.
    Theme,
    /// Tata letak sendiri lagu EasyWorship 6–8.
    Song,
}

/// Salinan gambar di berkas `.MB` EasyWorship 2009.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Embedded {
    pub file: PathBuf,
    pub start: u64,
    pub len: u64,
}

impl Embedded {
    /// Membaca isi gambarnya saja, tanpa membaca seluruh berkas `.MB`.
    pub fn read(&self) -> Result<Vec<u8>, String> {
        if self.len > background::MAX_SOURCE_BYTES {
            return Err(format!(
                "gambar di database lebih besar dari {} MB.",
                background::MAX_SOURCE_BYTES / 1024 / 1024
            ));
        }
        let shown = self.file.display();
        let mut file = fs::File::open(&self.file).map_err(|e| format!("{shown}: {e}"))?;
        file.seek(SeekFrom::Start(self.start))
            .map_err(|e| format!("{shown}: {e}"))?;
        let mut bytes = vec![0u8; self.len as usize];
        file.read_exact(&mut bytes)
            .map_err(|e| format!("{shown}: {e}"))?;
        Ok(bytes)
    }
}

/// Satu rujukan ke berkas latar di database EasyWorship.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reference {
    pub origin: Origin,
    pub video: bool,
    /// Letak berkas yang dicatat EasyWorship, misalnya `D:\Latar\Salib.wmv`.
    pub path: String,
    /// Ukuran berkas menurut EasyWorship, bila dicatat.
    pub size: Option<u64>,
    /// Salinan gambar di database (hanya EasyWorship 2009).
    pub embedded: Option<Embedded>,
    /// Lagu yang memakai latar ini, dengan judul dan lirik seperti hasil
    /// impor lagu EasyWorship.
    pub song: Option<Song>,
}

impl Reference {
    /// Nama berkasnya saja. Letak dari Windows dipisah di `\`, juga di macOS.
    pub fn file_name(&self) -> &str {
        file_name(&self.path)
    }

    fn stem(&self) -> &str {
        let name = self.file_name();
        match name.rsplit_once('.') {
            Some((stem, _)) if !stem.is_empty() => stem,
            _ => name,
        }
    }

    fn extension(&self) -> String {
        let name = self.file_name();
        name.rsplit_once('.')
            .map(|(_, ext)| ext.to_ascii_lowercase())
            .unwrap_or_default()
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// Ekstensi video lain yang dikenali supaya penolakannya jelas.
const OTHER_VIDEOS: [&str; 8] = ["mkv", "flv", "webm", "vob", "ts", "m2ts", "3gp", "divx"];

/// Apakah berkas latar ini video. EasyWorship kadang mencatat gambar sebagai
/// video, jadi ekstensinya didahulukan; `recorded` dipakai bila ekstensinya
/// tidak dikenal.
fn is_video_path(path: &str, recorded: bool) -> bool {
    let ext = file_name(path)
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .unwrap_or_default();
    if background::EXTENSIONS.contains(&ext.as_str()) {
        false
    } else if background::VIDEO_EXTENSIONS.contains(&ext.as_str())
        || OTHER_VIDEOS.contains(&ext.as_str())
    {
        true
    } else {
        recorded
    }
}

/// Isi database EasyWorship yang ditemukan di satu folder.
#[derive(Clone, Debug, Default)]
pub struct Scan {
    /// Database yang terbaca.
    pub databases: Vec<PathBuf>,
    /// Folder `Resources` EasyWorship 6–8 di dekat database, bila ada. Berkas
    /// yang dipindah di dalamnya dicari di sana.
    pub resources: Vec<PathBuf>,
    pub references: Vec<Reference>,
    /// Latar berupa warna, gradien, atau tekstur, yang tidak dibawa.
    pub plain: usize,
    /// Lagu berlatar sendiri yang liriknya kosong, jadi tidak bisa dicocokkan.
    pub empty_songs: usize,
    /// Database yang ada tetapi tidak bisa dibaca.
    pub problems: Vec<String>,
}

const DATABASES: [&str; 4] = [
    "backgrounds.db",
    "songs.db",
    "media.db",
    "presentationlayouts.db",
];
/// Batas pencarian database: folder yang dibuka dan kedalamannya.
const SCAN_MAX_DIRS: usize = 20_000;
const SCAN_MAX_DEPTH: usize = 6;

/// Mencari dan membaca database latar EasyWorship di `folder` dan
/// subfoldernya, misalnya `C:\Users\Public\Documents\Softouch\EasyWorship`
/// atau salinan folder `Databases\Data`.
pub fn scan_backgrounds(folder: &Path) -> Result<Scan, String> {
    let dirs = database_dirs(folder);
    let mut scan = Scan::default();
    for (dir, files) in &dirs {
        scan_dir(dir, files, &mut scan);
    }
    if scan.databases.is_empty() {
        return Err(if scan.problems.is_empty() {
            "Folder ini tidak berisi database EasyWorship. Pilih folder EasyWorship, \
             misalnya Dokumen Publik\\Softouch\\EasyWorship, atau salinan folder \
             Databases\\Data."
                .into()
        } else {
            scan.problems.join("\n")
        });
    }
    Ok(scan)
}

/// Folder di bawah `root` yang berisi database EasyWorship, beserta berkas
/// database di dalamnya (nama huruf kecil → letak).
fn database_dirs(root: &Path) -> Vec<(PathBuf, HashMap<String, PathBuf>)> {
    let mut found = Vec::new();
    let mut queue = VecDeque::from([(root.to_path_buf(), 0)]);
    let mut opened = 0;
    while let Some((dir, depth)) = queue.pop_front() {
        opened += 1;
        if opened > SCAN_MAX_DIRS {
            break;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        let mut files = HashMap::new();
        let mut subdirs = Vec::new();
        for entry in entries.filter_map(Result::ok) {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if kind.is_dir() {
                if depth < SCAN_MAX_DEPTH && !name.starts_with('$') && !name.starts_with('.') {
                    subdirs.push(entry.path());
                }
            } else if DATABASES.contains(&name.as_str())
                || matches!(
                    name.as_str(),
                    "backgrounds.mb" | "songs.mb" | "songwords.db"
                )
            {
                files.insert(name, entry.path());
            }
        }
        if DATABASES.iter().any(|name| files.contains_key(*name)) {
            found.push((dir, files));
        }
        subdirs.sort();
        queue.extend(subdirs.into_iter().map(|d| (d, depth + 1)));
    }
    found
}

fn scan_dir(dir: &Path, files: &HashMap<String, PathBuf>, scan: &mut Scan) {
    let resources = resources_dir(dir);
    if let Some(r) = &resources
        && !scan.resources.contains(r)
    {
        scan.resources.push(r.clone());
    }
    let note = |scan: &mut Scan, path: &Path, result: Result<(), String>| match result {
        Ok(()) => scan.databases.push(path.to_owned()),
        Err(e) => scan.problems.push(format!("{}: {e}", path.display())),
    };
    if let Some(db) = files.get("backgrounds.db") {
        let result = gallery_2009(db, files.get("backgrounds.mb"), scan);
        note(scan, db, result);
    }
    if let Some(db) = files.get("songs.db") {
        let result = if is_sqlite(db) {
            match files.get("presentationlayouts.db") {
                Some(layouts) => songs_ew6(db, files.get("songwords.db"), layouts, scan),
                // Tanpa tata letak tidak ada latar lagu; database lagunya
                // tidak perlu disebut.
                None => Err(String::new()),
            }
        } else {
            songs_2009(db, files.get("songs.mb"), scan)
        };
        match result {
            Err(e) if e.is_empty() => {}
            result => note(scan, db, result),
        }
    }
    if let Some(db) = files.get("media.db") {
        let result = media(db, resources.as_deref(), scan);
        note(scan, db, result);
    }
    if let Some(db) = files.get("presentationlayouts.db") {
        let result = themes(db, resources.as_deref(), scan);
        note(scan, db, result);
    }
}

/// Folder `Resources` EasyWorship 6–8 untuk folder database `data`
/// (`…\Default\v6.1\Databases\Data` → `…\Default\Resources`).
fn resources_dir(data: &Path) -> Option<PathBuf> {
    data.ancestors()
        .skip(1)
        .take(4)
        .map(|dir| dir.join("Resources"))
        .find(|dir| dir.is_dir())
}

fn is_sqlite(path: &Path) -> bool {
    let mut head = [0u8; 16];
    fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut head))
        .is_ok_and(|()| head.starts_with(b"SQLite format 3"))
}

/// Jenis latar EasyWorship 2009: `Some(false)` gambar, `Some(true)` video,
/// `None` warna, gradien, tekstur, dan lainnya.
fn kind_2009(value: Option<i64>) -> Option<bool> {
    match value {
        Some(3) => Some(false),
        Some(4) => Some(true),
        _ => None,
    }
}

/// Membaca tabel Paradox dan berkas `.MB`-nya. Isi `.MB` hanya dipakai
/// selama tabel dibaca; blob dicatat letaknya saja.
fn read_paradox(db: &Path, mb: Option<&PathBuf>) -> Result<paradox::Table, String> {
    let bytes = fs::read(db).map_err(|e| e.to_string())?;
    let memo = match mb {
        Some(mb) => Some(fs::read(mb).map_err(|e| e.to_string())?),
        None => None,
    };
    paradox::read(&bytes, memo.as_deref())
}

fn embedded(mb: Option<&PathBuf>, range: Option<std::ops::Range<usize>>) -> Option<Embedded> {
    let (file, range) = (mb?, range?);
    Some(Embedded {
        file: file.clone(),
        start: range.start as u64,
        len: (range.end - range.start) as u64,
    })
}

fn gallery_2009(db: &Path, mb: Option<&PathBuf>, scan: &mut Scan) -> Result<(), String> {
    let table = read_paradox(db, mb)?;
    let (Some(kind), Some(name)) = (table.column("BK Type"), table.column("BK Bitmap Name")) else {
        return Err("bukan galeri latar EasyWorship 2009.".into());
    };
    let bitmap = table.column("BK Bitmap");
    for row in &table.rows {
        let path = row[name].text().trim();
        match kind_2009(row[kind].int()) {
            Some(video) if !path.is_empty() => scan.references.push(Reference {
                origin: Origin::Gallery2009,
                video: is_video_path(path, video),
                path: path.to_owned(),
                size: None,
                embedded: embedded(mb, bitmap.and_then(|c| row[c].blob())),
                song: None,
            }),
            _ => scan.plain += 1,
        }
    }
    Ok(())
}

fn songs_2009(db: &Path, mb: Option<&PathBuf>, scan: &mut Scan) -> Result<(), String> {
    if mb.is_none() {
        return Err("Songs.MB (lirik) tidak ada di folder yang sama.".into());
    }
    let table = read_paradox(db, mb)?;
    let column = |name| table.column(name);
    let (Some(title), Some(words)) = (column("Title"), column("Words")) else {
        return Err("bukan database lagu EasyWorship 2009.".into());
    };
    let (Some(default), Some(kind), Some(name)) = (
        column("Default Background"),
        column("BK Type"),
        column("BK Bitmap Name"),
    ) else {
        // Database lagu tanpa kolom latar: tidak ada latar lagu.
        return Ok(());
    };
    let bitmap = column("BK Bitmap");
    for row in &table.rows {
        if row[default].bool() != Some(false) {
            continue;
        }
        let path = row[name].text().trim();
        let Some(video) = kind_2009(row[kind].int()).filter(|_| !path.is_empty()) else {
            scan.plain += 1;
            continue;
        };
        let Some(song) = song(row[title].text(), row[words].text()) else {
            scan.empty_songs += 1;
            continue;
        };
        scan.references.push(Reference {
            origin: Origin::Song2009,
            video: is_video_path(path, video),
            path: path.to_owned(),
            size: None,
            embedded: embedded(mb, bitmap.and_then(|c| row[c].blob())),
            song: Some(song),
        });
    }
    Ok(())
}

/// Teks satu kolom SQLite; EasyWorship kadang menyimpan teks sebagai blob.
fn text(row: &rusqlite::Row, i: usize) -> rusqlite::Result<String> {
    Ok(match row.get_ref(i)? {
        ValueRef::Text(b) | ValueRef::Blob(b) => String::from_utf8_lossy(b).into_owned(),
        _ => String::new(),
    })
}

/// Letak berkas EasyWorship 6–8: `path` berupa folder biasa atau kode
/// seperti `<videos>` untuk `Resources\Videos`.
fn media_path(resources: Option<&Path>, folder: &str, file: &str) -> String {
    if let Some(token) = folder.strip_prefix('<').and_then(|f| f.strip_suffix('>')) {
        let sub = match token.to_ascii_lowercase().as_str() {
            "videos" => "Videos".to_owned(),
            "images" => "Images".to_owned(),
            other => other.to_owned(),
        };
        return match resources {
            Some(dir) => dir.join(sub).join(file).to_string_lossy().into_owned(),
            None => format!("Resources\\{sub}\\{file}"),
        };
    }
    let folder = folder.trim_end_matches(['\\', '/']);
    if folder.is_empty() {
        file.to_owned()
    } else if folder.contains('/') && !folder.contains('\\') {
        format!("{folder}/{file}")
    } else {
        format!("{folder}\\{file}")
    }
}

fn media(db: &Path, resources: Option<&Path>, scan: &mut Scan) -> Result<(), String> {
    let conn = open_sqlite(db)?;
    let mut statement = conn
        .prepare(
            "SELECT media_type, path, filename, filesize FROM media \
             WHERE media_type IN (1, 2) ORDER BY rowid",
        )
        .map_err(|_| "bukan pustaka media EasyWorship.".to_owned())?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, Option<i64>>(0)?,
                text(row, 1)?,
                text(row, 2)?,
                row.get::<_, Option<i64>>(3).unwrap_or(None),
            ))
        })
        .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
        .map_err(|_| "bukan pustaka media EasyWorship.".to_owned())?;
    for (kind, folder, file, size) in rows {
        if file.trim().is_empty() {
            continue;
        }
        let path = media_path(resources, &folder, file.trim());
        scan.references.push(Reference {
            origin: Origin::Media,
            video: is_video_path(&path, kind == Some(1)),
            path,
            size: size.and_then(|s| u64::try_from(s).ok()).filter(|&s| s > 0),
            embedded: None,
            song: None,
        });
    }
    Ok(())
}

/// Gambar atau video latar setiap presentasi di `PresentationLayouts.db`:
/// sumber elemen latar (jenis 0) pertama di slide-slidenya.
struct Layouts {
    backgrounds: HashMap<i64, (bool, String)>,
    themes: Vec<i64>,
}

fn layouts(conn: &Connection, resources: Option<&Path>) -> Result<Layouts, String> {
    let bad = |_| "bukan database tata letak EasyWorship.".to_owned();
    let mut files: HashMap<i64, String> = HashMap::new();
    let mut statement = conn
        .prepare("SELECT rowid, filename FROM file")
        .map_err(bad)?;
    for row in statement
        .query_map([], |row| Ok((row.get::<_, i64>(0)?, text(row, 1)?)))
        .map_err(bad)?
    {
        let (id, name) = row.map_err(bad)?;
        files.insert(id, name);
    }
    // Sumber gambar dan video: berkas yang disimpan EasyWorship sendiri
    // (`Resources\SharedMedia`) atau letak berkas aslinya.
    let mut sources: HashMap<i64, (bool, String)> = HashMap::new();
    for (table, video) in [("resource_image", false), ("resource_video", true)] {
        let sql = format!("SELECT resource_id, file_id, original_filename FROM {table}");
        let mut statement = conn.prepare(&sql).map_err(bad)?;
        for row in statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, Option<i64>>(0)?,
                    row.get::<_, Option<i64>>(1)?,
                    text(row, 2)?,
                ))
            })
            .map_err(bad)?
        {
            let (Some(id), file, original) = row.map_err(bad)? else {
                continue;
            };
            let path = match file.and_then(|f| files.get(&f)) {
                Some(name) if !name.trim().is_empty() => match resources {
                    Some(dir) => dir
                        .join("SharedMedia")
                        .join(name.trim())
                        .to_string_lossy()
                        .into_owned(),
                    None => format!("Resources\\SharedMedia\\{}", name.trim()),
                },
                _ => original.trim().to_owned(),
            };
            if !path.is_empty() {
                sources.insert(id, (is_video_path(&path, video), path));
            }
        }
    }
    let mut backgrounds = HashMap::new();
    let mut statement = conn
        .prepare(
            "SELECT s.presentation_id, e.foreground_resource_id \
             FROM slide s JOIN element e ON e.slide_id = s.rowid \
             WHERE e.element_type = 0 AND e.foreground_resource_id IS NOT NULL \
             ORDER BY s.presentation_id, s.order_index, e.order_index",
        )
        .map_err(bad)?;
    for row in statement
        .query_map([], |row| {
            Ok((row.get::<_, Option<i64>>(0)?, row.get::<_, i64>(1)?))
        })
        .map_err(bad)?
    {
        let (Some(presentation), resource) = row.map_err(bad)? else {
            continue;
        };
        if let Some(source) = sources.get(&resource) {
            backgrounds
                .entry(presentation)
                .or_insert_with(|| source.clone());
        }
    }
    // Tema lagu (13) dan tema ayat (14).
    let mut statement = conn
        .prepare(
            "SELECT rowid FROM presentation WHERE presentation_type IN (13, 14) ORDER BY rowid",
        )
        .map_err(bad)?;
    let themes = statement
        .query_map([], |row| row.get::<_, i64>(0))
        .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
        .map_err(bad)?;
    Ok(Layouts {
        backgrounds,
        themes,
    })
}

fn themes(db: &Path, resources: Option<&Path>, scan: &mut Scan) -> Result<(), String> {
    let conn = open_sqlite(db)?;
    let layouts = layouts(&conn, resources)?;
    for theme in &layouts.themes {
        match layouts.backgrounds.get(theme) {
            Some((video, path)) => scan.references.push(Reference {
                origin: Origin::Theme,
                video: *video,
                path: path.clone(),
                size: None,
                embedded: None,
                song: None,
            }),
            None => scan.plain += 1,
        }
    }
    Ok(())
}

fn songs_ew6(
    db: &Path,
    words: Option<&PathBuf>,
    layouts_db: &Path,
    scan: &mut Scan,
) -> Result<(), String> {
    let Some(words) = words else {
        return Err("SongWords.db (lirik) tidak ada di folder yang sama.".into());
    };
    let songs = open_sqlite(db)?;
    // EasyWorship 6 lama mungkin belum punya kolom presentation_id.
    let Ok(mut statement) = songs.prepare(
        "SELECT rowid, title, presentation_id FROM song \
         WHERE presentation_id IS NOT NULL ORDER BY rowid",
    ) else {
        return Ok(());
    };
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, text(row, 1)?, row.get::<_, i64>(2)?))
        })
        .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
        .map_err(|_| "bukan database lagu EasyWorship.".to_owned())?;
    if rows.is_empty() {
        return Ok(());
    }
    let resources = resources_dir(db.parent().unwrap_or(Path::new(".")));
    let layouts = layouts(&open_sqlite(layouts_db)?, resources.as_deref())?;
    let words_db = open_sqlite(words)?;
    let mut statement = words_db
        .prepare("SELECT song_id, words FROM word")
        .map_err(|_| "SongWords.db bukan berkas lirik EasyWorship.".to_owned())?;
    let mut lyrics: HashMap<i64, String> = statement
        .query_map([], |row| Ok((row.get::<_, Option<i64>>(0)?, text(row, 1)?)))
        .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
        .map_err(|_| "SongWords.db bukan berkas lirik EasyWorship.".to_owned())?
        .into_iter()
        .filter_map(|(id, words)| Some((id?, words)))
        .collect();
    for (id, title, presentation) in rows {
        let Some((video, path)) = layouts.backgrounds.get(&presentation) else {
            continue;
        };
        let Some(song) = song(&title, &lyrics.remove(&id).unwrap_or_default()) else {
            scan.empty_songs += 1;
            continue;
        };
        scan.references.push(Reference {
            origin: Origin::Song,
            video: *video,
            path: path.clone(),
            size: None,
            embedded: None,
            song: Some(song),
        });
    }
    Ok(())
}

/// Berkas gambar dan video di folder pencarian, menurut namanya.
#[derive(Clone, Debug, Default)]
pub struct SearchIndex {
    folders: Vec<PathBuf>,
    files: HashMap<String, Vec<(PathBuf, u64)>>,
    count: usize,
}

const SEARCH_MAX_FILES: usize = 300_000;
const SEARCH_MAX_DEPTH: usize = 16;

impl SearchIndex {
    /// Mencatat semua gambar dan video di `folder` dan subfoldernya.
    /// Hasilnya jumlah berkas baru yang tercatat.
    pub fn add_folder(&mut self, folder: &Path) -> usize {
        if self.folders.iter().any(|f| f == folder) {
            return 0;
        }
        self.folders.push(folder.to_owned());
        let before = self.count;
        let mut stack = vec![(folder.to_path_buf(), 0)];
        let mut visited = 0;
        while let Some((dir, depth)) = stack.pop() {
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.filter_map(Result::ok) {
                visited += 1;
                if visited > SEARCH_MAX_FILES {
                    return self.count - before;
                }
                let Ok(kind) = entry.file_type() else {
                    continue;
                };
                let path = entry.path();
                if kind.is_dir() {
                    let name = entry.file_name();
                    let name = name.to_string_lossy();
                    if depth < SEARCH_MAX_DEPTH && !name.starts_with('$') && !name.starts_with('.')
                    {
                        stack.push((path, depth + 1));
                    }
                    continue;
                }
                if !(background::is_supported(&path) || background::is_video_file(&path)) {
                    continue;
                }
                let key = search_key(&entry.file_name().to_string_lossy());
                let list = self.files.entry(key).or_default();
                if list.iter().any(|(p, _)| p == &path) {
                    continue;
                }
                let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                list.push((path, size));
                self.count += 1;
            }
        }
        self.count - before
    }

    /// Folder yang sudah dicatat.
    pub fn folders(&self) -> &[PathBuf] {
        &self.folders
    }

    /// Berkas bernama `name`; bila ukurannya diketahui, yang ukurannya sama
    /// didahulukan. Huruf besar/kecil dan spasi ganda tidak dibedakan. Bila
    /// tidak ada yang sama, dicari berkas yang namanya potongan awal `name`
    /// (salinan dengan nama panjang yang dipotong), asalkan hanya satu.
    fn find(&self, name: &str, size: Option<u64>) -> Option<(&Path, u64)> {
        let key = search_key(name);
        fn choose(list: &[(PathBuf, u64)], size: Option<u64>) -> Option<(&Path, u64)> {
            size.and_then(|size| list.iter().find(|(_, s)| *s == size))
                .or_else(|| list.first())
                .map(|(path, size)| (path.as_path(), *size))
        }
        if let Some(list) = self.files.get(&key) {
            return choose(list, size);
        }
        let (stem, ext) = key.rsplit_once('.')?;
        let mut found = self.files.iter().filter(|(other, _)| {
            other.rsplit_once('.').is_some_and(|(s, e)| {
                e == ext && s.chars().count() >= PREFIX_MIN && stem.starts_with(s)
            })
        });
        let (_, list) = found.next()?;
        if found.next().is_some() {
            return None;
        }
        choose(list, size)
    }
}

/// Panjang minimum nama berkas yang dipotong supaya masih dianggap sama.
const PREFIX_MIN: usize = 40;

/// Kunci pencarian nama berkas: huruf kecil, spasi berderet menjadi satu, dan
/// tanpa spasi atau titik di ujung nama.
fn search_key(name: &str) -> String {
    let lower = name.to_lowercase();
    let (stem, ext) = match lower.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => (stem, Some(ext)),
        _ => (lower.as_str(), None),
    };
    let stem = stem.split_whitespace().collect::<Vec<_>>().join(" ");
    let stem = stem.trim_end_matches('.').trim_end();
    match ext {
        Some(ext) => format!("{stem}.{ext}"),
        None => stem.to_owned(),
    }
}

/// Isi berkas latar yang akan ditambahkan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    File(PathBuf),
    /// Salinan gambar di database EasyWorship 2009.
    Embedded(Embedded),
}

/// Satu berkas yang akan ditambahkan ke galeri latar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedFile {
    pub source: Source,
    /// Nama latar tanpa ekstensi.
    pub stem: String,
    pub video: bool,
    pub size: u64,
}

/// Lagu di pustaka yang diberi latar `files[file]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    pub item: u64,
    pub file: usize,
    /// Dicocokkan lewat judul saja, karena liriknya berbeda.
    pub by_title: bool,
}

/// Berkas yang tidak ketemu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Missing {
    pub path: String,
    /// Lagu di pustaka yang sebenarnya memakai berkas ini.
    pub songs: usize,
}

/// Berkas yang ketemu tetapi tidak bisa dipakai.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rejected {
    pub path: String,
    pub reason: String,
    pub songs: usize,
}

/// Jumlah lagu EasyWorship berlatar sendiri menurut hasilnya.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SongCounts {
    /// Lagu pustaka yang diberi latar; judul dan liriknya sama.
    pub exact: usize,
    /// Lagu pustaka yang diberi latar lewat judulnya saja.
    pub by_title: usize,
    /// Lagu pustaka yang sudah punya latar sendiri di Lentera (tidak diubah).
    pub kept: usize,
    /// Lagu pustaka yang tetap memakai latar umum karena berkasnya tidak ketemu.
    pub missing_file: usize,
    /// Lagu pustaka yang tetap memakai latar umum karena berkasnya ditolak.
    pub rejected_file: usize,
    /// Lagu EasyWorship yang tidak ada di pustaka profil.
    pub not_in_library: usize,
    /// Lagu EasyWorship yang judulnya dipakai beberapa lagu pustaka dengan
    /// lirik lain, jadi tidak jelas lagu mana yang dimaksud.
    pub ambiguous: usize,
}

/// Rencana impor latar EasyWorship ke satu profil.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub files: Vec<PlannedFile>,
    pub links: Vec<Link>,
    pub missing: Vec<Missing>,
    pub rejected: Vec<Rejected>,
    pub songs: SongCounts,
}

impl Plan {
    pub fn images(&self) -> usize {
        self.files.iter().filter(|f| !f.video).count()
    }

    pub fn videos(&self) -> usize {
        self.files.iter().filter(|f| f.video).count()
    }

    /// Ukuran berkas sumber seluruhnya. Gambar disimpan ulang sebagai JPEG,
    /// jadi biasanya hasilnya lebih kecil.
    pub fn bytes(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }

    /// Folder asal berkas yang tidak ketemu, yang paling banyak dulu: letak
    /// folder, jumlah berkas, dan jumlah lagu pustaka yang memakainya.
    pub fn missing_folders(&self) -> Vec<(String, usize, usize)> {
        let mut folders: Vec<(String, usize, usize)> = Vec::new();
        for missing in &self.missing {
            let name = file_name(&missing.path);
            let folder = missing.path[..missing.path.len() - name.len()]
                .trim_end_matches(['\\', '/'])
                .to_owned();
            match folders
                .iter_mut()
                .find(|(f, _, _)| f.eq_ignore_ascii_case(&folder))
            {
                Some(entry) => {
                    entry.1 += 1;
                    entry.2 += missing.songs;
                }
                None => folders.push((folder, 1, missing.songs)),
            }
        }
        folders.sort_by(|a, b| (b.2, b.1).cmp(&(a.2, a.1)).then(a.0.cmp(&b.0)));
        folders
    }
}

/// Hasil mencari satu berkas.
enum Resolved {
    File(PathBuf, u64),
    Embedded(Embedded),
    Missing,
    Rejected(String),
}

fn resolve(reference: &Reference, search: &SearchIndex, videos: bool) -> Resolved {
    let ext = reference.extension();
    let supported = if reference.video {
        background::VIDEO_EXTENSIONS.contains(&ext.as_str())
    } else {
        background::EXTENSIONS.contains(&ext.as_str())
    };
    if reference.video && !videos {
        return Resolved::Rejected("video belum bisa diputar di komputer ini".into());
    }
    let embedded = || reference.embedded.clone().filter(|_| !reference.video);
    if !supported {
        // Berkas tanpa ekstensi yang dikenal: gambar di database EasyWorship
        // 2009 adalah gambarnya sendiri. Untuk video yang dikenal, gambar di
        // database hanya gambar diam, jadi tidak dipakai.
        let known_video = OTHER_VIDEOS.contains(&ext.as_str());
        if let Some(embedded) = reference.embedded.clone().filter(|_| !known_video) {
            return Resolved::Embedded(embedded);
        }
        return Resolved::Rejected(if ext.is_empty() {
            "jenis berkas tidak dikenal".into()
        } else {
            format!("format .{ext} belum didukung")
        });
    }
    let local = Path::new(&reference.path);
    let found = if local.is_absolute() && local.is_file() {
        let size = fs::metadata(local).map(|m| m.len()).unwrap_or(0);
        Some((local.to_path_buf(), size))
    } else {
        search
            .find(reference.file_name(), reference.size)
            .map(|(path, size)| (path.to_path_buf(), size))
    };
    match found {
        Some((path, size)) => {
            let limit = if reference.video {
                background::MAX_VIDEO_BYTES
            } else {
                background::MAX_SOURCE_BYTES
            };
            if size > limit {
                Resolved::Rejected(format!("lebih besar dari {} MB", limit / 1024 / 1024))
            } else {
                Resolved::File(path, size)
            }
        }
        None => match embedded() {
            Some(embedded) => Resolved::Embedded(embedded),
            None => Resolved::Missing,
        },
    }
}

/// Lagu pustaka yang dimaksud lagu EasyWorship `song`.
enum Match {
    Item(u64, bool),
    NotInLibrary,
    Ambiguous,
}

struct Songs {
    exact: HashMap<(String, String), u64>,
    titles: HashMap<String, Vec<u64>>,
}

impl Songs {
    fn new(library: &Library) -> Self {
        let mut exact = HashMap::new();
        let mut titles: HashMap<String, Vec<u64>> = HashMap::new();
        for item in library.items.iter().filter(|i| i.kind == Kind::Song) {
            let title = fold(base_title(&item.title));
            exact
                .entry((title.clone(), fold(&item.content)))
                .or_insert(item.id);
            titles.entry(title).or_default().push(item.id);
        }
        Self { exact, titles }
    }

    fn find(&self, song: &Song) -> Match {
        let title = fold(base_title(&song.title));
        if let Some(&id) = self.exact.get(&(title.clone(), fold(&song.content))) {
            return Match::Item(id, false);
        }
        match self.titles.get(&title).map(Vec::as_slice) {
            Some([id]) => Match::Item(*id, true),
            Some([_, _, ..]) => Match::Ambiguous,
            _ => Match::NotInLibrary,
        }
    }
}

/// Satu kemungkinan latar untuk satu lagu pustaka.
struct Candidate {
    by_title: bool,
    origin: Origin,
    outcome: Outcome,
}

enum Outcome {
    File(usize),
    Missing(usize),
    Rejected(usize),
}

impl Candidate {
    /// Urutan pilihan: berkas yang ketemu, lalu judul dan lirik sama, lalu
    /// EasyWorship 6–8 (lebih baru) sebelum 2009.
    fn rank(&self) -> (u8, u8, u8) {
        (
            match self.outcome {
                Outcome::File(_) => 0,
                Outcome::Rejected(_) => 1,
                Outcome::Missing(_) => 2,
            },
            u8::from(self.by_title),
            u8::from(self.origin != Origin::Song),
        )
    }
}

/// Menyusun rencana impor: berkas yang ditambahkan ke galeri latar profil,
/// lagu pustaka yang diberi latar, serta berkas yang tidak ketemu atau tidak
/// bisa dipakai. Tidak ada yang diubah. `videos` palsu di komputer yang belum
/// bisa memutar video.
pub fn plan_backgrounds(
    scan: &Scan,
    search: &SearchIndex,
    library: &Library,
    videos: bool,
) -> Plan {
    let mut plan = Plan::default();
    let mut files: HashMap<String, usize> = HashMap::new();
    let mut missing: HashMap<String, usize> = HashMap::new();
    let mut rejected: HashMap<String, usize> = HashMap::new();
    let songs = Songs::new(library);
    let mut candidates: HashMap<u64, Vec<Candidate>> = HashMap::new();
    let mut order: Vec<u64> = Vec::new();

    for reference in &scan.references {
        let outcome = match resolve(reference, search, videos) {
            Resolved::File(path, size) => {
                let key = path.to_string_lossy().to_lowercase();
                let index = *files.entry(key).or_insert_with(|| {
                    plan.files.push(PlannedFile {
                        stem: path
                            .file_stem()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_else(|| reference.stem().to_owned()),
                        source: Source::File(path.clone()),
                        video: reference.video,
                        size,
                    });
                    plan.files.len() - 1
                });
                Outcome::File(index)
            }
            Resolved::Embedded(embedded) => {
                let key = format!("{}#{}", embedded.file.display(), embedded.start);
                let index = *files.entry(key).or_insert_with(|| {
                    plan.files.push(PlannedFile {
                        stem: reference.stem().to_owned(),
                        size: embedded.len,
                        source: Source::Embedded(embedded.clone()),
                        video: false,
                    });
                    plan.files.len() - 1
                });
                Outcome::File(index)
            }
            Resolved::Missing => {
                let key = reference.path.to_lowercase();
                let index = *missing.entry(key).or_insert_with(|| {
                    plan.missing.push(Missing {
                        path: reference.path.clone(),
                        songs: 0,
                    });
                    plan.missing.len() - 1
                });
                Outcome::Missing(index)
            }
            Resolved::Rejected(reason) => {
                let key = reference.path.to_lowercase();
                let index = *rejected.entry(key).or_insert_with(|| {
                    plan.rejected.push(Rejected {
                        path: reference.path.clone(),
                        reason,
                        songs: 0,
                    });
                    plan.rejected.len() - 1
                });
                Outcome::Rejected(index)
            }
        };
        let Some(song) = &reference.song else {
            continue;
        };
        match songs.find(song) {
            Match::Item(item, by_title) => {
                let list = candidates.entry(item).or_default();
                if list.is_empty() {
                    order.push(item);
                }
                list.push(Candidate {
                    by_title,
                    origin: reference.origin,
                    outcome,
                });
            }
            Match::NotInLibrary => plan.songs.not_in_library += 1,
            Match::Ambiguous => plan.songs.ambiguous += 1,
        }
    }

    for item in order {
        let mut list = candidates.remove(&item).unwrap_or_default();
        list.sort_by_key(Candidate::rank);
        let Some(best) = list.first() else {
            continue;
        };
        let own = library.item(item).is_some_and(|i| i.background.is_some());
        if own {
            plan.songs.kept += 1;
            continue;
        }
        match best.outcome {
            Outcome::File(file) => {
                plan.links.push(Link {
                    item,
                    file,
                    by_title: best.by_title,
                });
                if best.by_title {
                    plan.songs.by_title += 1;
                } else {
                    plan.songs.exact += 1;
                }
            }
            Outcome::Missing(index) => {
                plan.songs.missing_file += 1;
                plan.missing[index].songs += 1;
            }
            Outcome::Rejected(index) => {
                plan.songs.rejected_file += 1;
                plan.rejected[index].songs += 1;
            }
        }
    }
    plan
}

#[cfg(test)]
#[path = "backgrounds_tests.rs"]
mod tests;
