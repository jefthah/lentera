//! Impor latar EasyWorship (**Impor → Latar dari EasyWorship**).
//!
//! Database EasyWorship dibaca dan berkasnya dicari di thread lain
//! ([`lentera_core::easyworship::backgrounds`]), lalu rencananya ditunjukkan.
//! Setelah disetujui, berkas ditambahkan ke galeri latar profil satu per satu
//! di thread lain, dan lagu pustaka diberi latarnya di thread tampilan.
//! Berkas EasyWorship hanya dibaca.

use std::{
    path::{Path, PathBuf},
    rc::Rc,
    sync::mpsc,
    time::Duration,
};

use lentera_core::Library;
use lentera_core::background::{self, Added};
use lentera_core::easyworship::{
    self, SearchIndex,
    backgrounds::{
        Plan as BackgroundPlan, PlannedFile, Scan as BackgroundScan, Source as BackgroundSource,
    },
};
use rfd::{MessageButtons, MessageDialogResult, MessageLevel};
use slint::{ComponentHandle, SharedString, Timer, TimerMode};

use crate::{App, SAVED, VERSION, add_background_file, count, dialog, video};

/// Database latar EasyWorship yang sudah dibaca, beserta rencana impornya
/// ke profil yang sedang dibuka.
pub(crate) struct EwFound {
    /// Folder EasyWorship yang dipilih.
    folder: PathBuf,
    scan: BackgroundScan,
    search: SearchIndex,
    plan: BackgroundPlan,
}

/// Langkah impor latar EasyWorship yang berjalan di thread lain.
pub(crate) enum EwTask {
    /// Membaca database dan mencari berkasnya, untuk profil ini. Rencananya
    /// memakai id lagu profil itu, jadi dibuang bila profil berganti.
    Reading(
        mpsc::Receiver<Result<EwFound, String>>,
        &'static str,
        String,
    ),
    /// Menambahkan berkas ke galeri latar.
    Importing(Box<EwImport>),
}

pub(crate) struct EwImport {
    found: EwFound,
    /// Hasil tiap berkas, menurut urutannya di `plan.files`.
    results: mpsc::Receiver<(usize, Result<Added, String>)>,
    /// Profil saat impor dimulai. Lagu hanya diberi latar bila profilnya
    /// masih sama.
    profile: String,
    profile_name: String,
    names: Vec<Option<String>>,
    added: usize,
    existing: usize,
    failed: Vec<String>,
    done: usize,
}

/// Membaca database latar EasyWorship di `folder` (bila `scan` belum ada),
/// mencatat berkas di folder pencarian, lalu menyusun rencana impor.
/// Dijalankan di thread lain: membaca database dan folder besar bisa butuh
/// beberapa detik.
fn read_ew_backgrounds(
    folder: PathBuf,
    scan: Option<BackgroundScan>,
    mut search: SearchIndex,
    extra: Option<PathBuf>,
    library: &Library,
) -> Result<EwFound, String> {
    let scan = match scan {
        Some(scan) => scan,
        None => easyworship::scan_backgrounds(&folder)?,
    };
    // Berkas yang dipindah EasyWorship ke folder Resources dan berkas di
    // folder yang dipilih ikut dicari, begitu juga folder tambahan.
    for dir in scan.resources.iter().chain([&folder]).chain(extra.as_ref()) {
        search.add_folder(dir);
    }
    let plan = easyworship::plan_backgrounds(&scan, &search, library, video::SUPPORTED);
    Ok(EwFound {
        folder,
        scan,
        search,
        plan,
    })
}

impl EwImport {
    /// Mengambil hasil berkas yang sudah selesai. `true` bila semua selesai.
    fn drain(&mut self) -> bool {
        loop {
            match self.results.try_recv() {
                Ok((index, result)) => {
                    self.done += 1;
                    match result {
                        Ok(Added::New(name)) => {
                            self.added += 1;
                            self.names[index] = Some(name);
                        }
                        Ok(Added::Existing(name)) => {
                            self.existing += 1;
                            self.names[index] = Some(name);
                        }
                        Err(e) => self.failed.push(e),
                    }
                }
                Err(mpsc::TryRecvError::Empty) => return self.done >= self.names.len(),
                Err(mpsc::TryRecvError::Disconnected) => return true,
            }
        }
    }
}

/// Keadaan impor latar EasyWorship pada satu detak `App::ew_tick`.
enum EwStep {
    Idle,
    Reading(&'static str),
    Read(Box<Result<EwFound, String>>, String),
    Importing(usize, usize),
    Imported,
}

/// Menambahkan satu berkas rencana impor ke latar profil. Dijalankan di
/// thread lain.
fn add_planned_background(profile_dir: &Path, file: &PlannedFile) -> Result<Added, String> {
    match &file.source {
        BackgroundSource::File(path) => add_background_file(profile_dir, path).map_err(|e| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if e.contains(name.as_ref()) {
                e
            } else {
                format!("{name}: {e}")
            }
        }),
        BackgroundSource::Embedded(embedded) => embedded
            .read()
            .and_then(|bytes| background::add_image_bytes(profile_dir, &bytes, &file.stem)),
    }
}

/// Memberi lagu pustaka latar hasil impor: judul lagu, nama latar, dan
/// apakah dicocokkan lewat judul saja, urut judul. Lagu yang sementara itu
/// sudah diberi latar lain atau sudah dihapus dilewati.
fn link_ew_backgrounds(library: &mut Library, import: &EwImport) -> Vec<(String, String, bool)> {
    let mut linked = Vec::new();
    for link in &import.found.plan.links {
        let Some(Some(name)) = import.names.get(link.file) else {
            continue;
        };
        let Some(title) = library
            .item(link.item)
            .filter(|item| item.background.is_none())
            .map(|item| item.title.clone())
        else {
            continue;
        };
        if library.set_item_background(link.item, Some(name.clone())) {
            linked.push((title, background::label(name).to_owned(), link.by_title));
        }
    }
    linked.sort_by_cached_key(|(title, _, _)| title.to_lowercase());
    linked
}

/// Ringkasan rencana impor latar EasyWorship untuk dialog persetujuan.
fn ew_summary(found: &EwFound, profile: &str, account: bool) -> String {
    let plan = &found.plan;
    let songs = &plan.songs;
    let mut text = format!(
        "{} database EasyWorship terbaca di {}.\n",
        count(found.scan.databases.len()),
        found.folder.display()
    );
    if plan.files.is_empty() {
        text.push_str("\n\u{2022} Tidak ada gambar atau video yang bisa diimpor.");
    } else {
        let mut what = Vec::new();
        if plan.images() > 0 {
            what.push(format!("{} gambar", count(plan.images())));
        }
        if plan.videos() > 0 {
            what.push(format!("{} video", count(plan.videos())));
        }
        text.push_str(&format!(
            "\n\u{2022} {} ditambahkan ke latar profil \u{201c}{profile}\u{201d}, sekitar {}.",
            what.join(" dan "),
            size_label(plan.bytes())
        ));
        let embedded = plan
            .files
            .iter()
            .filter(|f| matches!(f.source, BackgroundSource::Embedded(_)))
            .count();
        if embedded > 0 {
            text.push_str(&format!(
                " {} gambar diambil dari salinannya di database EasyWorship 2009.",
                count(embedded)
            ));
        }
        if plan.videos() > 0 {
            text.push_str(
                " Video yang tidak bisa dibuka Windows, sering MPG atau AVI lama, dilewati saat                  diimpor.",
            );
        }
    }
    let linked = songs.exact + songs.by_title;
    if linked > 0 {
        text.push_str(&format!(
            "\n\u{2022} {} lagu di pustaka diberi latarnya sendiri seperti di EasyWorship",
            count(linked)
        ));
        if songs.by_title > 0 {
            text.push_str(&format!(
                " ({} di antaranya dicocokkan lewat judul saja karena liriknya berbeda)",
                count(songs.by_title)
            ));
        }
        text.push('.');
    }
    let unlinked = songs.missing_file + songs.rejected_file;
    if unlinked > 0 {
        text.push_str(&format!(
            "\n\u{2022} {} lagu tetap memakai latar umum karena berkas latarnya tidak ketemu \
             atau tidak bisa dipakai.",
            count(unlinked)
        ));
    }
    if songs.kept > 0 {
        text.push_str(&format!(
            "\n\u{2022} {} lagu sudah punya latar sendiri di Lentera dan tidak diubah.",
            count(songs.kept)
        ));
    }
    if songs.ambiguous > 0 {
        text.push_str(&format!(
            "\n\u{2022} {} lagu EasyWorship dilewati karena judulnya dipakai beberapa lagu \
             pustaka dengan lirik lain.",
            count(songs.ambiguous)
        ));
    }
    if songs.not_in_library > 0 {
        text.push_str(&format!(
            "\n\u{2022} {} lagu EasyWorship berlatar sendiri belum ada di pustaka profil ini. \
             Impor lagunya dulu (Lagu dari EasyWorship), lalu ulangi impor latar.",
            count(songs.not_in_library)
        ));
    }
    if found.scan.plain > 0 {
        text.push_str(&format!(
            "\n\u{2022} {} latar berupa warna, gradien, atau tekstur tidak dibawa.",
            count(found.scan.plain)
        ));
    }
    if !plan.missing.is_empty() {
        text.push_str(&format!(
            "\n\n{} berkas tidak ketemu. Dulu letaknya paling banyak di:",
            count(plan.missing.len())
        ));
        for (folder, files, songs) in plan.missing_folders().iter().take(3) {
            let songs = if *songs > 0 {
                format!(", {} lagu", count(*songs))
            } else {
                String::new()
            };
            text.push_str(&format!("\n    {folder} ({} berkas{songs})", count(*files)));
        }
    }
    if !plan.rejected.is_empty() {
        let mut reasons: Vec<&str> = Vec::new();
        for rejected in &plan.rejected {
            if !reasons.contains(&rejected.reason.as_str()) {
                reasons.push(&rejected.reason);
            }
        }
        reasons.truncate(3);
        text.push_str(&format!(
            "\n{} berkas tidak bisa dipakai: {}.",
            count(plan.rejected.len()),
            reasons.join("; ")
        ));
    }
    for problem in found.scan.problems.iter().take(2) {
        text.push_str(&format!("\nTidak terbaca: {problem}"));
    }
    let folders = found.search.folders();
    text.push_str("\n\nFolder yang dicari:");
    for folder in folders.iter().take(4) {
        text.push_str(&format!("\n    {}", folder.display()));
    }
    if folders.len() > 4 {
        text.push_str(&format!(
            "\n    \u{2026} dan {} lainnya",
            count(folders.len() - 4)
        ));
    }
    if account && !plan.files.is_empty() {
        text.push_str("\n\nLatar baru ikut diunggah ke akun sedikit demi sedikit.");
    }
    text
}

/// Laporan lengkap impor latar EasyWorship, untuk disimpan sebagai teks.
fn ew_report(import: &EwImport, linked: &[(String, String, bool)], same_profile: bool) -> String {
    let found = &import.found;
    let plan = &found.plan;
    let mut lines = vec![
        "Laporan impor latar EasyWorship".to_owned(),
        format!("Lentera {VERSION}"),
        format!("Folder EasyWorship: {}", found.folder.display()),
        format!("Profil: {}", import.profile_name),
        String::new(),
        "Database yang dibaca:".to_owned(),
    ];
    lines.extend(
        found
            .scan
            .databases
            .iter()
            .map(|db| format!("  {}", db.display())),
    );
    lines.push("Folder yang dicari:".to_owned());
    lines.extend(
        found
            .search
            .folders()
            .iter()
            .map(|dir| format!("  {}", dir.display())),
    );
    lines.push(String::new());
    lines.push(format!(
        "Latar: {} baru, {} sama persis dengan latar lain, {} gagal.",
        count(import.added),
        count(import.existing),
        count(import.failed.len())
    ));
    if !same_profile {
        lines.push(
            "Profil sudah berganti sebelum impor selesai, jadi lagu belum diberi latar.".to_owned(),
        );
    }
    lines.push(String::new());
    lines.push(format!("Lagu yang diberi latar ({}):", count(linked.len())));
    for (title, label, by_title) in linked {
        let note = if *by_title { " (lewat judul)" } else { "" };
        lines.push(format!("  {title} \u{2014} {label}{note}"));
    }
    let songs = &plan.songs;
    let failed_links = plan
        .links
        .iter()
        .filter(|link| import.names.get(link.file).is_some_and(Option::is_none))
        .count();
    let skipped = [
        (songs.kept, "sudah punya latar sendiri di Lentera"),
        (failed_links, "berkas latarnya gagal ditambahkan"),
        (songs.missing_file, "berkas latarnya tidak ketemu"),
        (songs.rejected_file, "berkas latarnya tidak bisa dipakai"),
        (
            songs.ambiguous,
            "judulnya dipakai beberapa lagu dengan lirik lain",
        ),
        (songs.not_in_library, "belum ada di pustaka profil"),
    ];
    if skipped.iter().any(|(n, _)| *n > 0) {
        lines.push(String::new());
        lines.push("Lagu yang tidak diberi latar:".to_owned());
        for (n, why) in skipped.iter().filter(|(n, _)| *n > 0) {
            lines.push(format!("  {} lagu: {why}", count(*n)));
        }
    }
    if !import.failed.is_empty() {
        lines.push(String::new());
        lines.push(format!(
            "Berkas yang gagal ditambahkan ({}):",
            count(import.failed.len())
        ));
        lines.extend(import.failed.iter().map(|e| format!("  {e}")));
    }
    let used = |songs: usize| {
        if songs > 0 {
            format!(" (dipakai {} lagu)", count(songs))
        } else {
            String::new()
        }
    };
    if !plan.missing.is_empty() {
        lines.push(String::new());
        lines.push(format!(
            "Berkas yang tidak ketemu ({}):",
            count(plan.missing.len())
        ));
        let mut missing: Vec<_> = plan.missing.iter().collect();
        missing.sort_by_cached_key(|m| m.path.to_lowercase());
        lines.extend(
            missing
                .iter()
                .map(|m| format!("  {}{}", m.path, used(m.songs))),
        );
    }
    if !plan.rejected.is_empty() {
        lines.push(String::new());
        lines.push(format!(
            "Berkas yang tidak bisa dipakai ({}):",
            count(plan.rejected.len())
        ));
        lines.extend(
            plan.rejected
                .iter()
                .map(|r| format!("  {} \u{2014} {}{}", r.path, r.reason, used(r.songs))),
        );
    }
    lines.push(String::new());
    lines.join("\n")
}

/// "2,7 GB" atau "640 MB".
fn size_label(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb >= 1024.0 {
        format!("{:.1} GB", mb / 1024.0).replace('.', ",")
    } else if mb >= 10.0 {
        format!("{mb:.0} MB")
    } else {
        format!("{mb:.1} MB").replace('.', ",")
    }
}

impl App {
    /// Mengimpor latar EasyWorship: galeri latar, pustaka media, dan tema,
    /// serta latar sendiri lagu. Folder EasyWorship dipilih dulu; isinya hanya
    /// dibaca.
    pub(crate) fn import_easyworship_backgrounds(self: &Rc<Self>) {
        if self.ew_task.borrow().is_some() {
            self.status("Latar EasyWorship masih diimpor; tunggu sebentar.", false);
            return;
        }
        if self.adding.borrow().is_some() {
            self.status("Latar masih ditambahkan; tunggu sebentar.", false);
            return;
        }
        if !self.commit_editor() {
            return;
        }
        let mut picker = rfd::FileDialog::new()
            .set_title("Pilih folder EasyWorship atau salinan folder databasenya");
        if let Some(dir) = easyworship::song_locations()
            .first()
            .and_then(|file| file.parent())
        {
            picker = picker.set_directory(dir);
        }
        self.pick_folder_then(picker, |app, folder| {
            app.start_ew_reading(folder, None, SearchIndex::default(), None);
        });
    }

    /// Membaca database latar EasyWorship, atau mencari lagi di folder
    /// `extra`, di thread lain. Hasilnya tampil di [`App::ew_found`].
    fn start_ew_reading(
        self: &Rc<Self>,
        folder: PathBuf,
        scan: Option<BackgroundScan>,
        search: SearchIndex,
        extra: Option<PathBuf>,
    ) {
        let message = if scan.is_none() {
            "Membaca database EasyWorship\u{2026}"
        } else {
            "Mencari berkas latar\u{2026}"
        };
        let (library, profile) = {
            let st = self.state.borrow();
            (st.library.clone(), st.store.id().to_owned())
        };
        let (send, results) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = send.send(read_ew_backgrounds(folder, scan, search, extra, &library));
        });
        *self.ew_task.borrow_mut() = Some(EwTask::Reading(results, message, profile));
        self.status(message, true);
        self.start_ew_timer();
    }

    fn start_ew_timer(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.ew_timer
            .start(TimerMode::Repeated, Duration::from_millis(120), move || {
                if let Some(app) = weak.upgrade() {
                    app.ew_tick();
                }
            });
    }

    fn ew_tick(self: &Rc<Self>) {
        let step = match self.ew_task.borrow_mut().as_mut() {
            None => EwStep::Idle,
            Some(EwTask::Reading(results, message, profile)) => match results.try_recv() {
                Ok(result) => EwStep::Read(Box::new(result), profile.clone()),
                Err(mpsc::TryRecvError::Empty) => EwStep::Reading(message),
                Err(mpsc::TryRecvError::Disconnected) => EwStep::Read(
                    Box::new(Err("Database EasyWorship gagal dibaca.".to_owned())),
                    profile.clone(),
                ),
            },
            Some(EwTask::Importing(import)) => {
                if import.drain() {
                    EwStep::Imported
                } else {
                    EwStep::Importing(import.done, import.names.len())
                }
            }
        };
        match step {
            EwStep::Idle => self.ew_timer.stop(),
            // Pesannya diulang supaya tidak diganti "Tersimpan otomatis".
            EwStep::Reading(message) => self.status(message, true),
            EwStep::Importing(done, total) => self.status(
                &format!(
                    "Mengimpor latar EasyWorship\u{2026} {} dari {}",
                    count(done),
                    count(total)
                ),
                true,
            ),
            EwStep::Read(result, profile) => {
                self.ew_timer.stop();
                self.ew_task.replace(None);
                if self.state.borrow().store.id() == profile {
                    self.ew_found(*result);
                } else {
                    self.status(
                        "Profil berganti saat database EasyWorship dibaca; ulangi impor latar.",
                        false,
                    );
                }
            }
            EwStep::Imported => {
                self.ew_timer.stop();
                if let Some(EwTask::Importing(import)) = self.ew_task.take() {
                    self.ew_imported(*import);
                }
            }
        }
    }

    /// Menunjukkan rencana impor latar EasyWorship dan menanyakan langkah
    /// berikutnya: impor, cari berkas yang tidak ketemu di folder lain, atau
    /// batal.
    fn ew_found(self: &Rc<Self>, result: Result<EwFound, String>) {
        const TITLE: &str = "Impor latar EasyWorship";
        let found = match result {
            Ok(found) => found,
            Err(e) => {
                self.status("Latar EasyWorship tidak diimpor.", false);
                dialog(
                    Some(self.ui.window()),
                    MessageLevel::Error,
                    "Impor latar EasyWorship gagal",
                    &e,
                    MessageButtons::Ok,
                );
                return;
            }
        };
        self.status(SAVED, true);
        let (profile, account) = (
            self.state.borrow().store.name().to_owned(),
            self.account.borrow().is_some(),
        );
        let mut text = ew_summary(&found, &profile, account);
        let has_files = !found.plan.files.is_empty();
        let can_search = !found.plan.missing.is_empty();
        let answer = match (has_files, can_search) {
            (false, false) => {
                dialog(
                    Some(self.ui.window()),
                    MessageLevel::Info,
                    TITLE,
                    &text,
                    MessageButtons::Ok,
                );
                return;
            }
            (false, true) => {
                text.push_str(
                    "\n\nCari berkas yang tidak ketemu di folder lain, misalnya salinan \
                     folder latar di flashdisk atau SSD?",
                );
                match dialog(
                    Some(self.ui.window()),
                    MessageLevel::Info,
                    TITLE,
                    &text,
                    MessageButtons::YesNo,
                ) {
                    MessageDialogResult::Yes => MessageDialogResult::No,
                    _ => MessageDialogResult::Cancel,
                }
            }
            (true, false) => {
                text.push_str("\n\nImpor sekarang?");
                match dialog(
                    Some(self.ui.window()),
                    MessageLevel::Info,
                    TITLE,
                    &text,
                    MessageButtons::YesNo,
                ) {
                    MessageDialogResult::Yes => MessageDialogResult::Yes,
                    _ => MessageDialogResult::Cancel,
                }
            }
            (true, true) => {
                text.push_str(
                    "\n\nYa (Yes): impor sekarang.\nTidak (No): cari dulu berkas yang tidak \
                     ketemu di folder lain, misalnya salinan folder latar di flashdisk atau \
                     SSD.\nBatal (Cancel): tidak jadi.",
                );
                dialog(
                    Some(self.ui.window()),
                    MessageLevel::Info,
                    TITLE,
                    &text,
                    MessageButtons::YesNoCancel,
                )
            }
        };
        match answer {
            MessageDialogResult::Yes => self.ew_start_import(found),
            MessageDialogResult::No => self.ew_search_more(found),
            _ => {}
        }
    }

    /// Memilih folder lain tempat berkas yang tidak ketemu dicari, lalu
    /// menyusun ulang rencananya. Bila tidak jadi memilih, ringkasan yang
    /// sama tampil lagi.
    fn ew_search_more(self: &Rc<Self>, found: EwFound) {
        let picked = rfd::FileDialog::new()
            .set_title("Pilih folder tempat gambar dan video latar disimpan")
            .set_directory(&found.folder)
            .set_parent(&self.ui.window().window_handle())
            .pick_folder();
        // Seperti `pick_file_then`: kotak pesan sesudahnya baru tampil setelah
        // callback ini selesai.
        let weak = Rc::downgrade(self);
        Timer::single_shot(Duration::from_millis(50), move || {
            let Some(app) = weak.upgrade() else {
                return;
            };
            match picked {
                Some(dir) => {
                    let EwFound {
                        folder,
                        scan,
                        search,
                        ..
                    } = found;
                    app.start_ew_reading(folder, Some(scan), search, Some(dir));
                }
                None => app.ew_found(Ok(found)),
            }
        });
    }

    /// Menambahkan berkas rencana impor ke galeri latar di thread lain.
    /// Menyalin video bisa butuh beberapa menit; kemajuannya tampil di
    /// bilah status.
    fn ew_start_import(self: &Rc<Self>, found: EwFound) {
        let dir = self.profile_dir();
        let files = found.plan.files.clone();
        let total = files.len();
        let (send, results) = mpsc::channel();
        std::thread::spawn(move || {
            for (index, file) in files.iter().enumerate() {
                if send
                    .send((index, add_planned_background(&dir, file)))
                    .is_err()
                {
                    return;
                }
            }
        });
        let (profile, profile_name) = {
            let st = self.state.borrow();
            (st.store.id().to_owned(), st.store.name().to_owned())
        };
        *self.ew_task.borrow_mut() = Some(EwTask::Importing(Box::new(EwImport {
            found,
            results,
            profile,
            profile_name,
            names: vec![None; total],
            added: 0,
            existing: 0,
            failed: Vec::new(),
            done: 0,
        })));
        self.status(
            &format!(
                "Mengimpor latar EasyWorship\u{2026} 0 dari {}",
                count(total)
            ),
            true,
        );
        self.start_ew_timer();
    }

    /// Impor latar selesai: lagu diberi latarnya, lalu hasilnya ditunjukkan.
    /// Lagu yang sementara itu sudah diberi latar lain tidak diubah.
    fn ew_imported(&self, import: EwImport) {
        let same_profile = self.state.borrow().store.id() == import.profile;
        let linked = if same_profile {
            link_ew_backgrounds(&mut self.state.borrow_mut().library, &import)
        } else {
            Vec::new()
        };
        if !linked.is_empty() {
            self.persist();
        }
        // Latar baru diunggah ke akun sedikit demi sedikit.
        if import.added > 0 {
            self.transfer_now();
        }
        self.prune_pictures();
        self.apply_background();
        self.ui.set_bg_filter(SharedString::new());
        self.refresh_background_tiles();
        let failed = import.failed.len();
        self.status(
            &format!(
                "{} latar EasyWorship ditambahkan, {} lagu diberi latar.",
                count(import.added),
                count(linked.len())
            ),
            failed == 0,
        );

        let mut text = format!(
            "\u{2022} {} latar baru ditambahkan ke profil \u{201c}{}\u{201d}",
            count(import.added),
            import.profile_name
        );
        if import.existing > 0 {
            text.push_str(&format!(
                "; {} sama persis dengan latar lain dan tidak disalin dua kali",
                count(import.existing)
            ));
        }
        text.push('.');
        if same_profile {
            text.push_str(&format!(
                "\n\u{2022} {} lagu diberi latarnya sendiri.",
                count(linked.len())
            ));
        } else {
            text.push_str(&format!(
                "\n\u{2022} Profil sudah berganti sebelum impor selesai, jadi lagu belum \
                 diberi latar. Buka profil \u{201c}{}\u{201d} lalu ulangi impor; latar yang \
                 sudah ada tidak disalin dua kali.",
                import.profile_name
            ));
        }
        if failed > 0 {
            text.push_str(&format!(
                "\n\u{2022} {} berkas gagal ditambahkan, misalnya:",
                count(failed)
            ));
            for e in import.failed.iter().take(3) {
                text.push_str(&format!("\n    {e}"));
            }
        }
        let plan = &import.found.plan;
        if !plan.missing.is_empty() || !plan.rejected.is_empty() {
            text.push_str(&format!(
                "\n\u{2022} {} berkas tidak ketemu dan {} tidak bisa dipakai.",
                count(plan.missing.len()),
                count(plan.rejected.len())
            ));
        }
        text.push_str("\n\nSimpan laporan lengkap (daftar lagu dan berkas) sebagai berkas teks?");
        let answer = dialog(
            Some(self.ui.window()),
            if failed == 0 {
                MessageLevel::Info
            } else {
                MessageLevel::Warning
            },
            "Impor latar EasyWorship selesai",
            &text,
            MessageButtons::YesNo,
        );
        if answer != MessageDialogResult::Yes {
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .set_title("Simpan laporan impor latar")
            .set_file_name("Laporan impor latar EasyWorship.txt")
            .add_filter("Teks", &["txt"])
            .set_parent(&self.ui.window().window_handle())
            .save_file()
        else {
            return;
        };
        // Sesudah dialog berkas, hasilnya cukup di bilah status (lihat
        // `pick_file_then`).
        match std::fs::write(&path, ew_report(&import, &linked, same_profile)) {
            Ok(()) => self.status(&format!("Laporan disimpan: {}", path.display()), true),
            Err(e) => self.status(&format!("Laporan tidak tersimpan: {e}"), false),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    /// Impor latar EasyWorship sungguhan ke folder profil uji, seperti lewat
    /// menu tetapi tanpa dialog: lagu diimpor dulu dari database lagu di
    /// folder yang sama, lalu latarnya. Folder EasyWorship hanya dibaca.
    ///
    /// ```text
    /// LENTERA_EW_DIR=<folder EasyWorship atau salinannya>
    /// LENTERA_EW_OUT=<folder kosong untuk profil uji>
    /// cargo test -p lentera-app real_easyworship_background_import -- --ignored --nocapture
    /// ```
    #[test]
    #[ignore = "butuh data EasyWorship di LENTERA_EW_DIR"]
    fn real_easyworship_background_import() {
        let folder = PathBuf::from(std::env::var_os("LENTERA_EW_DIR").expect("LENTERA_EW_DIR"));
        let out = PathBuf::from(std::env::var_os("LENTERA_EW_OUT").expect("LENTERA_EW_OUT"));
        assert!(
            std::fs::read_dir(&out).map_or(true, |mut d| d.next().is_none()),
            "LENTERA_EW_OUT harus kosong"
        );
        let profile_dir = out.join("profil");

        let mut library = Library::default();
        let scan = easyworship::scan_backgrounds(&folder).unwrap();
        for db in &scan.databases {
            if !db
                .file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case("songs.db"))
            {
                continue;
            }
            let songs = easyworship::read_songs(db).unwrap();
            let plan =
                library.plan_song_import(songs.songs.into_iter().map(|s| (s.title, s.content)));
            let added = library.add_songs(plan).len();
            println!("lagu dari {}: {added}", db.display());
        }

        let started = Instant::now();
        let found =
            read_ew_backgrounds(folder.clone(), None, SearchIndex::default(), None, &library)
                .unwrap();
        println!("baca dan cari: {:?}", started.elapsed());
        println!(
            "--- ringkasan ---\n{}\n---",
            ew_summary(&found, "Uji", true)
        );

        let started = Instant::now();
        let total = found.plan.files.len();
        let (send, results) = mpsc::channel();
        let mut import = EwImport {
            found,
            results,
            profile: "uji".into(),
            profile_name: "Uji".into(),
            names: vec![None; total],
            added: 0,
            existing: 0,
            failed: Vec::new(),
            done: 0,
        };
        for (index, file) in import.found.plan.files.iter().enumerate() {
            send.send((index, add_planned_background(&profile_dir, file)))
                .unwrap();
        }
        drop(send);
        assert!(import.drain());
        println!(
            "salin: {:?}; {} baru, {} sudah ada, {} gagal",
            started.elapsed(),
            import.added,
            import.existing,
            import.failed.len()
        );
        for e in &import.failed {
            println!("  gagal: {e}");
        }
        assert_eq!(import.done, total);
        assert_eq!(background::list(&profile_dir).len(), import.added);

        let linked = link_ew_backgrounds(&mut library, &import);
        let failed_links = import
            .found
            .plan
            .links
            .iter()
            .filter(|l| import.names[l.file].is_none())
            .count();
        println!(
            "lagu diberi latar: {} (lewat judul {}), latarnya gagal {failed_links}",
            linked.len(),
            linked.iter().filter(|l| l.2).count()
        );
        assert_eq!(linked.len() + failed_links, import.found.plan.links.len());
        for (title, label, _) in linked.iter().take(5) {
            println!("  {title} \u{2014} {label}");
        }
        let with_background = library
            .items
            .iter()
            .filter(|i| i.background.is_some())
            .count();
        assert_eq!(with_background, linked.len());
        std::fs::write(out.join("laporan.txt"), ew_report(&import, &linked, true)).unwrap();

        // Diulang: lagu yang sudah diberi latar tidak diubah, dan berkas yang
        // sama tidak disalin lagi.
        let again =
            read_ew_backgrounds(folder, None, SearchIndex::default(), None, &library).unwrap();
        println!(
            "ulang: {} lagu dipertahankan, {} akan diberi latar",
            again.plan.songs.kept,
            again.plan.links.len()
        );
        assert_eq!(again.plan.songs.kept, linked.len());
        let mut existing = 0;
        for file in again
            .plan
            .files
            .iter()
            .filter(|f| !f.video)
            .chain(again.plan.files.iter().filter(|f| f.video).take(5))
        {
            match add_planned_background(&profile_dir, file) {
                Ok(Added::Existing(_)) => existing += 1,
                Ok(Added::New(name)) => panic!("disalin lagi: {name}"),
                Err(_) => {}
            }
        }
        println!("ulang: {existing} berkas sudah ada");
        assert_eq!(background::list(&profile_dir).len(), import.added);
    }
}
