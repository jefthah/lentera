//! Galeri latar di catatan sinkron (tabel `background_files`, lihat
//! [`BACKGROUND_FILES`](crate::store::BACKGROUND_FILES)).
//!
//! Berkas di folder `backgrounds/` profil tetap sumber utama di komputer ini.
//! [`SyncDb::scan_backgrounds`], yang dijalankan [`Transfers`](super::Transfers)
//! di thread lain, mencocokkan tabel dengan folder: berkas baru
//! dicatat, berkas yang diganti di luar Lentera dihitung ulang, dan berkas
//! yang hilang diunduh lagi. Galeri dari server diterapkan oleh
//! [`SyncDb::apply_backgrounds`]: latar baru ditandai untuk diunduh, latar
//! yang dihapus di komputer lain dihapus juga di sini, dan latar lain dengan
//! nama yang sudah dipakai di sini membuat latar di sini diberi nama lain,
//! misalnya "Salib (2).jpg".

use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use rusqlite::{Connection, OptionalExtension, params};

use super::{RemoteBackground, db::SyncDb};
use crate::{background, store};

const COLUMNS: &str = "name, sha256, size, created_at, updated_at, deleted_at, synced_at,
    uploaded, hashed, download, file_size, file_time,
    other_sha256, other_size, other_created_at, other_updated_at";

/// Satu baris `background_files`.
#[derive(Clone, Debug)]
pub(crate) struct Row {
    pub name: String,
    pub sha256: Option<String>,
    pub size: i64,
    pub created_at: i64,
    pub updated_at: i64,
    pub deleted_at: Option<i64>,
    pub synced_at: Option<i64>,
    pub hashed: bool,
    pub download: bool,
    pub file_size: i64,
    pub file_time: i64,
    /// Latar lain bernama sama dari server, menunggu berkas di sini dihitung.
    pub other: Option<RemoteBackground>,
}

impl Row {
    fn alive(&self) -> bool {
        self.deleted_at.is_none()
    }

    fn dirty(&self) -> bool {
        self.synced_at != Some(self.updated_at)
    }
}

fn read_row(row: &rusqlite::Row) -> rusqlite::Result<Row> {
    let name: String = row.get(0)?;
    let other_sha: Option<String> = row.get(12)?;
    let other = match other_sha {
        Some(sha256) => Some(RemoteBackground {
            name: name.clone(),
            sha256,
            size: row.get::<_, Option<i64>>(13)?.unwrap_or(0).max(0) as u64,
            created_at: row.get::<_, Option<i64>>(14)?.unwrap_or(0),
            updated_at: row.get::<_, Option<i64>>(15)?.unwrap_or(0),
            deleted_at: None,
        }),
        None => None,
    };
    Ok(Row {
        name,
        sha256: row.get(1)?,
        size: row.get(2)?,
        created_at: row.get(3)?,
        updated_at: row.get(4)?,
        deleted_at: row.get(5)?,
        synced_at: row.get(6)?,
        hashed: row.get(8)?,
        download: row.get(9)?,
        file_size: row.get(10)?,
        file_time: row.get(11)?,
        other,
    })
}

fn find(conn: &Connection, name: &str) -> rusqlite::Result<Option<Row>> {
    conn.query_row(
        &format!("SELECT {COLUMNS} FROM background_files WHERE name = ?1"),
        [name],
        read_row,
    )
    .optional()
}

fn all_rows(conn: &Connection) -> rusqlite::Result<Vec<Row>> {
    let mut stmt = conn.prepare(&format!("SELECT {COLUMNS} FROM background_files"))?;
    stmt.query_map([], read_row)?.collect()
}

/// Ukuran (byte) dan waktu ubah (milidetik) berkas, atau `None` bila tidak
/// ada.
pub(crate) fn stat(path: &Path) -> Option<(i64, i64)> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let time = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as i64);
    Some((meta.len() as i64, time))
}

/// Gambar sampai sebesar ini dihitung saat itu juga bila namanya bentrok
/// dengan latar dari server; yang lebih besar (video) diputuskan setelah
/// dihitung [`Transfers`](super::Transfers).
const QUICK_HASH_BYTES: i64 = 16 << 20;

/// Isi SHA-256 yang sah dari server: 64 huruf heksadesimal kecil.
fn valid_sha(sha: &str) -> bool {
    sha.len() == 64 && sha.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Akibat menerapkan galeri dari server.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Changes {
    /// Materi atau latar umum berubah (latar yang dipakai dihapus atau
    /// diberi nama lain).
    pub library: bool,
    /// Isi galeri berubah.
    pub gallery: bool,
}

impl std::ops::BitOrAssign for Changes {
    fn bitor_assign(&mut self, other: Self) {
        self.library |= other.library;
        self.gallery |= other.gallery;
    }
}

/// Satu pekerjaan berkas dari [`SyncDb::next_hash`], [`SyncDb::next_upload`],
/// atau [`SyncDb::next_download`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Job {
    pub name: String,
    pub sha256: String,
    pub size: u64,
    pub file_size: i64,
    pub file_time: i64,
}

impl SyncDb {
    pub(super) fn profile_dir(&self) -> PathBuf {
        self.path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default()
    }

    /// Mencocokkan catatan galeri dengan berkas di folder latar. Mengembalikan
    /// `true` bila galeri berubah: berkas latar yang sudah dihapus di komputer
    /// lain akhirnya terhapus, atau berkas yang hilang perlu diunduh lagi.
    pub fn scan_backgrounds(&self) -> Result<bool, String> {
        let err = |e| self.err(e);
        let dir = self.profile_dir();
        let folder = background::folder(&dir);
        let files: Vec<(String, i64, i64)> = background::list(&dir)
            .into_iter()
            .filter_map(|name| stat(&folder.join(&name)).map(|(size, time)| (name, size, time)))
            .collect();
        let now = store::now_ms();
        let tx = self.conn.unchecked_transaction().map_err(err)?;
        let rows: HashMap<String, Row> = all_rows(&tx)
            .map_err(err)?
            .into_iter()
            .map(|row| (row.name.to_lowercase(), row))
            .collect();
        let mut changed = false;
        let mut present = HashSet::new();
        for (name, size, time) in &files {
            let key = name.to_lowercase();
            match rows.get(&key) {
                None => {
                    tx.execute(
                        "INSERT INTO background_files
                             (name, size, created_at, updated_at, file_size, file_time)
                         VALUES (?1, ?2, ?3, ?3, ?2, ?4)",
                        params![name, size, now, time],
                    )
                    .map_err(err)?;
                }
                Some(row) if !row.alive() => {
                    if (row.file_size, row.file_time) == (*size, *time) {
                        // Latar yang dihapus di komputer lain; berkasnya
                        // tadi belum bisa dihapus (misalnya sedang diputar).
                        if background::remove(&dir, name).is_ok() {
                            changed = true;
                            continue;
                        }
                    } else {
                        // Latar baru dengan nama latar yang sudah dihapus.
                        tx.execute(
                            "UPDATE background_files SET sha256 = NULL, size = ?2,
                                 created_at = ?3, updated_at = MAX(updated_at + 1, ?3),
                                 deleted_at = NULL, synced_at = NULL, uploaded = 0, hashed = 0,
                                 download = 0, file_size = ?2, file_time = ?4,
                                 other_sha256 = NULL
                             WHERE name = ?1",
                            params![name, size, now, time],
                        )
                        .map_err(err)?;
                    }
                }
                Some(row) if row.download => {
                    if (row.file_size, row.file_time) != (*size, *time) {
                        // Bukan versi lama latar yang sedang diunduh, tapi
                        // berkas baru di sini: diberi nama lain supaya tidak
                        // tertimpa unduhan, lalu dicatat di pemeriksaan
                        // berikutnya.
                        let to = self.free_name(&tx, &dir, name)?;
                        background::rename(&dir, name, &to)?;
                        changed = true;
                    }
                }
                Some(row) => {
                    if (row.file_size, row.file_time) != (*size, *time) {
                        // Diganti di luar Lentera: dihitung dan dikirim lagi.
                        tx.execute(
                            "UPDATE background_files SET size = ?2,
                                 updated_at = MAX(updated_at + 1, ?3), uploaded = 0, hashed = 0,
                                 file_size = ?2, file_time = ?4
                             WHERE name = ?1",
                            params![name, size, now, time],
                        )
                        .map_err(err)?;
                    }
                }
            }
            present.insert(key);
        }
        for row in rows.values() {
            if !row.alive() || row.download || present.contains(&row.name.to_lowercase()) {
                continue;
            }
            if row.synced_at.is_none() {
                // Belum pernah sampai di server.
                tx.execute("DELETE FROM background_files WHERE name = ?1", [&row.name])
                    .map_err(err)?;
            } else {
                // Berkasnya hilang dari folder (bukan dihapus lewat Lentera):
                // diunduh lagi dari server.
                tx.execute(
                    "UPDATE background_files SET download = 1, hashed = 0, file_size = 0,
                         file_time = 0
                     WHERE name = ?1",
                    [&row.name],
                )
                .map_err(err)?;
                changed = true;
            }
        }
        tx.commit().map_err(err)?;
        Ok(changed)
    }

    /// Catatan galeri yang belum terkirim, paling banyak `limit`. Latar baru
    /// atau yang isinya berubah baru dikirim setelah berkasnya selesai
    /// diunggah.
    pub fn dirty_backgrounds(&self, limit: usize) -> Result<Vec<RemoteBackground>, String> {
        let err = |e| self.err(e);
        let mut stmt = self
            .conn
            .prepare(
                "SELECT name, sha256, size, created_at, updated_at, deleted_at
                 FROM background_files
                 WHERE (synced_at IS NULL OR synced_at <> updated_at)
                   AND sha256 IS NOT NULL AND size > 0 AND download = 0
                   AND (deleted_at IS NOT NULL
                        OR (hashed = 1 AND uploaded = 1 AND other_sha256 IS NULL))
                 ORDER BY name LIMIT ?1",
            )
            .map_err(err)?;
        let rows = stmt
            .query_map([limit as i64], |row| {
                Ok(RemoteBackground {
                    name: row.get(0)?,
                    sha256: row.get(1)?,
                    size: row.get::<_, i64>(2)?.max(0) as u64,
                    created_at: row.get(3)?,
                    updated_at: row.get(4)?,
                    deleted_at: row.get(5)?,
                })
            })
            .map_err(err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(err)
    }

    /// Menerapkan catatan galeri dari satu jawaban sinkron, di dalam
    /// transaksi `tx` milik [`SyncDb::apply`]. `ready` = server sudah
    /// menyimpan latar profil ini sebelum jawaban ini.
    pub(super) fn apply_backgrounds(
        &self,
        tx: &Connection,
        sent: &[(String, i64)],
        backgrounds: &[RemoteBackground],
        ready: bool,
    ) -> Result<Changes, String> {
        let err = |e| self.err(e);
        let mut mark = tx
            .prepare(
                "UPDATE background_files SET synced_at = updated_at
                 WHERE name = ?1 AND updated_at = ?2",
            )
            .map_err(err)?;
        for (name, at) in sent {
            mark.execute(params![name, at]).map_err(err)?;
        }
        let dir = self.profile_dir();
        let mut changes = Changes::default();
        for remote in backgrounds {
            if background::valid_name(&remote.name) && valid_sha(&remote.sha256) && remote.size > 0
            {
                changes |= self.apply_background(tx, &dir, remote, ready)?;
            }
        }
        Ok(changes)
    }

    fn apply_background(
        &self,
        tx: &Connection,
        dir: &Path,
        remote: &RemoteBackground,
        ready: bool,
    ) -> Result<Changes, String> {
        let err = |e| self.err(e);
        let local = match find(tx, &remote.name).map_err(err)? {
            Some(local) => local,
            None if remote.deleted_at.is_some() => return Ok(Changes::default()),
            None => match stat(&background::folder(dir).join(&remote.name)) {
                None => {
                    insert_remote(tx, remote).map_err(err)?;
                    return Ok(Changes {
                        library: false,
                        gallery: true,
                    });
                }
                // Berkas di sini yang belum diperiksa: dicatat seperti di
                // `scan_backgrounds`, lalu dibandingkan seperti latar lain.
                Some((size, time)) => {
                    tx.execute(
                        "INSERT INTO background_files
                             (name, size, created_at, updated_at, file_size, file_time)
                         VALUES (?1, ?2, ?3, ?3, ?2, ?4)",
                        params![remote.name, size, store::now_ms(), time],
                    )
                    .map_err(err)?;
                    find(tx, &remote.name)
                        .map_err(err)?
                        .ok_or_else(|| format!("Latar {} tidak tercatat.", remote.name))?
                }
            },
        };
        let newer_here = local.dirty() && local.updated_at > remote.updated_at;
        if local.created_at == remote.created_at {
            if newer_here {
                return Ok(Changes::default());
            }
            return self.take(tx, dir, &local, remote);
        }
        // Latar lain dengan nama yang sama.
        if !local.alive() || (local.synced_at.is_some() && !newer_here) {
            // Latar di sini sudah dihapus, atau server sudah mengganti latar
            // yang dulu sama dengan latar di sini.
            return self.take(tx, dir, &local, remote);
        }
        let mut local = local;
        if !local.hashed
            && !local.download
            && local.size == remote.size as i64
            && local.size <= QUICK_HASH_BYTES
            && !background::is_video(&local.name)
            && remote.deleted_at.is_none()
        {
            let path = background::folder(dir).join(&local.name);
            if stat(&path) == Some((local.file_size, local.file_time))
                && let Ok(sha256) = super::transfer::hash_file(&path)
            {
                tx.execute(
                    "UPDATE background_files SET sha256 = ?2, hashed = 1,
                         uploaded = CASE WHEN sha256 IS ?2 THEN uploaded ELSE 0 END
                     WHERE name = ?1",
                    params![local.name, sha256],
                )
                .map_err(err)?;
                local.sha256 = Some(sha256);
                local.hashed = true;
            }
        }
        if remote.deleted_at.is_some() {
            // Latar di sini baru; server menerimanya sebagai pengganti.
            tx.execute(
                "UPDATE background_files SET other_sha256 = NULL WHERE name = ?1",
                [&local.name],
            )
            .map_err(err)?;
            return Ok(Changes::default());
        }
        if local.hashed && !local.download {
            if local.sha256.as_deref() == Some(remote.sha256.as_str()) {
                // Berkas yang sama ditambahkan di dua komputer: satu latar.
                adopt(tx, &local.name, remote).map_err(err)?;
                return Ok(Changes::default());
            }
        } else if local.size == remote.size as i64 {
            // Belum tahu sama atau tidak: diputuskan setelah berkas di sini
            // selesai dihitung (`set_hash`).
            tx.execute(
                "UPDATE background_files SET other_sha256 = ?2, other_size = ?3,
                     other_created_at = ?4, other_updated_at = ?5
                 WHERE name = ?1",
                params![
                    local.name,
                    remote.sha256,
                    remote.size as i64,
                    remote.created_at,
                    remote.updated_at
                ],
            )
            .map_err(err)?;
            return Ok(Changes::default());
        }
        let library = self.rename_row(tx, dir, &local, ready)?;
        insert_remote(tx, remote).map_err(err)?;
        Ok(Changes {
            library,
            gallery: true,
        })
    }

    /// Memakai versi server untuk latar `local`.
    fn take(
        &self,
        tx: &Connection,
        dir: &Path,
        local: &Row,
        remote: &RemoteBackground,
    ) -> Result<Changes, String> {
        let err = |e| self.err(e);
        if remote.deleted_at.is_some() {
            let mut changes = Changes::default();
            if local.alive() {
                // Bila belum bisa dihapus, pemeriksaan folder berikutnya
                // mencoba lagi (`file_size` dan `file_time` tetap dicatat).
                let _ = background::remove(dir, &local.name);
                changes.library = clear_references(tx, &local.name).map_err(err)?;
                changes.gallery = true;
            }
            tx.execute(
                "UPDATE background_files SET sha256 = ?2, size = ?3, created_at = ?4,
                     updated_at = ?5, deleted_at = ?6, synced_at = ?5, uploaded = 0, hashed = 0,
                     download = 0, other_sha256 = NULL
                 WHERE name = ?1",
                params![
                    local.name,
                    remote.sha256,
                    remote.size as i64,
                    remote.created_at,
                    remote.updated_at,
                    remote.deleted_at
                ],
            )
            .map_err(err)?;
            return Ok(changes);
        }
        let same = local.alive()
            && !local.download
            && local.hashed
            && local.sha256.as_deref() == Some(remote.sha256.as_str())
            && stat(&background::folder(dir).join(&local.name)).is_some();
        tx.execute(
            "UPDATE background_files SET sha256 = ?2, size = ?3, created_at = ?4,
                 updated_at = ?5, deleted_at = NULL, synced_at = ?5, download = ?6,
                 hashed = ?7, uploaded = CASE WHEN ?7 THEN uploaded ELSE 0 END,
                 other_sha256 = NULL
             WHERE name = ?1",
            params![
                local.name,
                remote.sha256,
                remote.size as i64,
                remote.created_at,
                remote.updated_at,
                !same,
                same
            ],
        )
        .map_err(err)?;
        Ok(Changes {
            library: false,
            gallery: !same,
        })
    }

    /// Memberi nama lain pada latar di sini, karena namanya dipakai latar
    /// lain dari server. Materi dan latar umum yang memilihnya di komputer
    /// ini ikut memakai nama baru. Mengembalikan `true` bila pustaka berubah.
    fn rename_row(
        &self,
        tx: &Connection,
        dir: &Path,
        local: &Row,
        ready: bool,
    ) -> Result<bool, String> {
        let err = |e| self.err(e);
        let to = self.free_name(tx, dir, &local.name)?;
        background::rename(dir, &local.name, &to)?;
        let now = store::now_ms();
        tx.execute(
            "UPDATE background_files SET name = ?2, updated_at = MAX(updated_at + 1, ?3),
                 synced_at = NULL, other_sha256 = NULL
             WHERE name = ?1",
            params![local.name, to, now],
        )
        .map_err(err)?;
        // Sebelum server menyimpan latar, semua pilihan latar dibuat di
        // komputer ini. Setelahnya, yang sudah tersinkron menunjuk ke latar
        // dari server, jadi hanya yang belum terkirim yang ikut nama baru.
        let pending = if ready {
            " AND NOT EXISTS (SELECT 1 FROM synced s
                              WHERE s.uid = items.uid AND s.updated_at = items.updated_at)"
        } else {
            ""
        };
        let items = tx
            .execute(
                &format!(
                    "UPDATE items SET background = ?2, updated_at = MAX(updated_at + 1, ?3)
                     WHERE background = ?1 COLLATE NOCASE AND deleted_at IS NULL{pending}"
                ),
                params![local.name, to, now],
            )
            .map_err(err)?;
        let mut library = items > 0;
        let image = store::get_meta(tx, "background_image")
            .map_err(err)?
            .unwrap_or_default();
        let at = meta_number(tx, store::BACKGROUND_AT).map_err(err)?;
        let synced = meta_number(tx, super::db::BACKGROUND_SYNCED).map_err(err)?;
        if image.eq_ignore_ascii_case(&local.name) && (!ready || at != synced) {
            store::set_meta(tx, "background_image", &to).map_err(err)?;
            store::set_meta(tx, store::BACKGROUND_AT, &(at + 1).max(now).to_string())
                .map_err(err)?;
            library = true;
        }
        Ok(library)
    }

    /// Nama latar dengan nomor yang belum dipakai berkas di folder maupun
    /// catatan galeri. Gambar dan video berbagi label, jadi "Natal.mp4"
    /// tidak boleh menjadi "Natal (2).mp4" bila sudah ada "Natal (2).jpg".
    fn free_name(&self, tx: &Connection, dir: &Path, name: &str) -> Result<String, String> {
        let err = |e| self.err(e);
        let mut taken: HashSet<String> = background::list(dir)
            .iter()
            .map(|n| background::label(n).to_lowercase())
            .collect();
        let mut stmt = tx
            .prepare("SELECT name FROM background_files")
            .map_err(err)?;
        let names = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(err)?;
        taken.extend(names.iter().map(|n| background::label(n).to_lowercase()));
        let folder = background::folder(dir);
        (2..10_000)
            .map(|number| background::numbered(name, number))
            .find(|candidate| {
                background::valid_name(candidate)
                    && !taken.contains(&background::label(candidate).to_lowercase())
                    && !folder.join(candidate).exists()
            })
            .ok_or_else(|| format!("Latar {name} tidak bisa diberi nama lain."))
    }

    /// Server menolak catatan latar `name` karena namanya sudah dipakai latar
    /// lain: latar di sini diberi nama lain dan dikirim dengan nama itu.
    pub fn rename_background(&self, name: &str) -> Result<bool, String> {
        let err = |e| self.err(e);
        let ready = self.backgrounds_ready()?;
        let tx = self.conn.unchecked_transaction().map_err(err)?;
        let Some(local) = find(&tx, name).map_err(err)? else {
            return Ok(false);
        };
        let library = self.rename_row(&tx, &self.profile_dir(), &local, ready)?;
        tx.commit().map_err(err)?;
        Ok(library)
    }

    /// Server belum punya berkas latar `name` dari akun ini: unggah lagi.
    pub fn background_not_uploaded(&self, name: &str) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE background_files SET uploaded = 0 WHERE name = ?1",
                [name],
            )
            .map(|_| ())
            .map_err(|e| self.err(e))
    }

    /// Latar yang isinya belum dihitung, yang kecil lebih dulu.
    pub fn next_hash(&self, skip: &HashSet<String>) -> Result<Option<Job>, String> {
        self.next_job(
            "SELECT name, COALESCE(sha256, ''), size, file_size, file_time FROM background_files
             WHERE deleted_at IS NULL AND download = 0 AND hashed = 0 ORDER BY size, name",
            skip,
        )
    }

    /// Latar yang catatannya belum terkirim dan berkasnya belum diunggah,
    /// yang kecil lebih dulu.
    pub fn next_upload(&self, skip: &HashSet<String>) -> Result<Option<Job>, String> {
        self.next_job(
            "SELECT name, sha256, size, file_size, file_time FROM background_files
             WHERE deleted_at IS NULL AND download = 0 AND hashed = 1 AND uploaded = 0
               AND sha256 IS NOT NULL AND size > 0 AND other_sha256 IS NULL
               AND (synced_at IS NULL OR synced_at <> updated_at)
             ORDER BY size, name",
            skip,
        )
    }

    /// Latar dari server yang belum diunduh, yang kecil lebih dulu. Video
    /// dilewati bila `videos` = `false`.
    pub fn next_download(
        &self,
        skip: &HashSet<String>,
        videos: bool,
    ) -> Result<Option<Job>, String> {
        let job = self.next_job(
            if videos {
                "SELECT name, sha256, size, file_size, file_time FROM background_files
                 WHERE deleted_at IS NULL AND download = 1 AND sha256 IS NOT NULL
                 ORDER BY size, name"
            } else {
                "SELECT name, sha256, size, file_size, file_time FROM background_files
                 WHERE deleted_at IS NULL AND download = 1 AND sha256 IS NOT NULL
                   AND name LIKE '%.jpg'
                 ORDER BY size, name"
            },
            skip,
        )?;
        Ok(job)
    }

    fn next_job(&self, sql: &str, skip: &HashSet<String>) -> Result<Option<Job>, String> {
        let err = |e| self.err(e);
        let mut stmt = self.conn.prepare(sql).map_err(err)?;
        let mut rows = stmt.query([]).map_err(err)?;
        while let Some(row) = rows.next().map_err(err)? {
            let name: String = row.get(0).map_err(err)?;
            if skip.contains(&name.to_lowercase()) || !background::valid_name(&name) {
                continue;
            }
            return Ok(Some(Job {
                name,
                sha256: row.get(1).map_err(err)?,
                size: row.get::<_, i64>(2).map_err(err)?.max(0) as u64,
                file_size: row.get(3).map_err(err)?,
                file_time: row.get(4).map_err(err)?,
            }));
        }
        Ok(None)
    }

    /// Mencatat isi berkas latar `name` yang baru dihitung, bila berkasnya
    /// masih sama dengan saat diperiksa (`file_size`, `file_time`). Latar
    /// lain bernama sama dari server yang menunggu diputuskan: isi sama
    /// berarti satu latar; isi berbeda membuat latar di sini diberi nama lain.
    pub fn set_hash(
        &self,
        name: &str,
        file_size: i64,
        file_time: i64,
        sha256: &str,
    ) -> Result<Changes, String> {
        let err = |e| self.err(e);
        let ready = self.backgrounds_ready()?;
        let tx = self.conn.unchecked_transaction().map_err(err)?;
        let Some(local) = find(&tx, name).map_err(err)? else {
            return Ok(Changes::default());
        };
        if !local.alive()
            || local.download
            || (local.file_size, local.file_time) != (file_size, file_time)
        {
            return Ok(Changes::default());
        }
        tx.execute(
            "UPDATE background_files SET sha256 = ?2, size = ?3, hashed = 1,
                 uploaded = CASE WHEN sha256 IS ?2 THEN uploaded ELSE 0 END
             WHERE name = ?1",
            params![local.name, sha256, file_size],
        )
        .map_err(err)?;
        let mut changes = Changes::default();
        if let Some(other) = &local.other {
            if other.sha256 == sha256 {
                adopt(&tx, &local.name, other).map_err(err)?;
            } else {
                changes.library = self.rename_row(&tx, &self.profile_dir(), &local, ready)?;
                insert_remote(&tx, other).map_err(err)?;
                changes.gallery = true;
            }
        }
        tx.commit().map_err(err)?;
        Ok(changes)
    }

    /// Server sudah menyimpan berkas `sha256` untuk latar `name`.
    pub fn set_uploaded(&self, name: &str, sha256: &str) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE background_files SET uploaded = 1 WHERE name = ?1 AND sha256 = ?2",
                [name, sha256],
            )
            .map(|_| ())
            .map_err(|e| self.err(e))
    }

    /// Isi berkas latar `name` harus dihitung lagi.
    pub fn rehash(&self, name: &str) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE background_files SET hashed = 0, uploaded = 0 WHERE name = ?1",
                [name],
            )
            .map(|_| ())
            .map_err(|e| self.err(e))
    }

    /// Memasang berkas `part` yang sudah diunduh dan diperiksa sebagai latar
    /// `name`, bila latar itu masih menunggu isi `sha256`. Mengembalikan
    /// `true` bila terpasang; bila tidak, `part` dibuang.
    pub fn install(&self, name: &str, sha256: &str, part: &Path) -> Result<bool, String> {
        let err = |e| self.err(e);
        let tx = self.conn.unchecked_transaction().map_err(err)?;
        let local = find(&tx, name).map_err(err)?;
        let Some(local) =
            local.filter(|l| l.alive() && l.download && l.sha256.as_deref() == Some(sha256))
        else {
            let _ = fs::remove_file(part);
            return Ok(false);
        };
        let dir = self.profile_dir();
        let target = background::folder(&dir).join(&local.name);
        if stat(&target).is_some_and(|found| found != (local.file_size, local.file_time)) {
            // Berkas baru di sini dengan nama yang sama: jangan ditimpa.
            let to = self.free_name(&tx, &dir, &local.name)?;
            background::rename(&dir, &local.name, &to)?;
        }
        fs::rename(part, &target)
            .map_err(|e| format!("Latar {} tidak bisa dipasang: {e}", local.name))?;
        background::forget_previews(&dir, &local.name);
        let (size, time) = stat(&target).unwrap_or((0, 0));
        tx.execute(
            "UPDATE background_files SET download = 0, hashed = 1, file_size = ?2, file_time = ?3
             WHERE name = ?1",
            params![local.name, size, time],
        )
        .map_err(err)?;
        tx.commit().map_err(err)?;
        Ok(true)
    }

    /// Isi (SHA-256) latar yang sedang menunggu diunduh, untuk membersihkan
    /// unduhan lama yang tidak diperlukan lagi.
    pub fn wanted_downloads(&self) -> Result<HashSet<String>, String> {
        let err = |e| self.err(e);
        let mut stmt = self
            .conn
            .prepare(
                "SELECT sha256 FROM background_files
                 WHERE deleted_at IS NULL AND download = 1 AND sha256 IS NOT NULL",
            )
            .map_err(err)?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(err)?;
        rows.collect::<Result<HashSet<_>, _>>().map_err(err)
    }
}

/// Latar `name` di sini ternyata sama dengan latar `remote` dari server.
fn adopt(tx: &Connection, name: &str, remote: &RemoteBackground) -> rusqlite::Result<usize> {
    tx.execute(
        "UPDATE background_files SET created_at = ?2, updated_at = ?3, synced_at = ?3,
             other_sha256 = NULL
         WHERE name = ?1",
        params![name, remote.created_at, remote.updated_at],
    )
}

/// Latar dari server yang belum ada di sini, menunggu diunduh.
fn insert_remote(tx: &Connection, remote: &RemoteBackground) -> rusqlite::Result<usize> {
    tx.execute(
        "INSERT INTO background_files
             (name, sha256, size, created_at, updated_at, deleted_at, synced_at, download)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?5, ?7)
         ON CONFLICT (name) DO UPDATE SET sha256 = excluded.sha256, size = excluded.size,
             created_at = excluded.created_at, updated_at = excluded.updated_at,
             deleted_at = excluded.deleted_at, synced_at = excluded.synced_at,
             uploaded = 0, hashed = 0, download = excluded.download, other_sha256 = NULL",
        params![
            remote.name,
            remote.sha256,
            remote.size as i64,
            remote.created_at,
            remote.updated_at,
            remote.deleted_at,
            remote.deleted_at.is_none()
        ],
    )
}

/// Melepas latar yang dihapus di komputer lain dari materi dan latar umum,
/// tanpa mengubah waktu ubahnya: komputer itu sudah mengirim perubahannya
/// sendiri.
fn clear_references(tx: &Connection, name: &str) -> rusqlite::Result<bool> {
    let items = tx.execute(
        "UPDATE items SET background = NULL WHERE background = ?1 COLLATE NOCASE",
        [name],
    )?;
    let image = store::get_meta(tx, "background_image")?.unwrap_or_default();
    if image.eq_ignore_ascii_case(name) {
        store::set_meta(tx, "background_image", "")?;
        return Ok(true);
    }
    Ok(items > 0)
}

fn meta_number(conn: &Connection, key: &str) -> rusqlite::Result<i64> {
    Ok(store::get_meta(conn, key)?
        .and_then(|value| value.parse().ok())
        .unwrap_or(0))
}
