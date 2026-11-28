//! Galeri latar: catatan lewat sinkron, berkas lewat [`Transfers`].

use super::*;
use crate::{background, store::PROFILES_DIR};

fn profile_dir(dir: &Path, id: &str) -> PathBuf {
    dir.join(PROFILES_DIR).join(id)
}

fn put_file(dir: &Path, id: &str, name: &str, bytes: &[u8]) {
    let folder = background::folder(&profile_dir(dir, id));
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join(name), bytes).unwrap();
}

fn file(dir: &Path, id: &str, name: &str) -> Option<Vec<u8>> {
    fs::read(background::folder(&profile_dir(dir, id)).join(name)).ok()
}

fn gallery(dir: &Path, id: &str) -> Vec<String> {
    background::list(&profile_dir(dir, id))
}

/// Memindahkan berkas sampai tidak ada lagi yang perlu dipindahkan.
fn transfer_all(dir: &Path, server: &FakeServer) -> Vec<Work> {
    let mut transfers = Transfers::new(dir, ACCOUNT);
    let mut done = Vec::new();
    for _ in 0..1000 {
        match transfers.step(server).unwrap() {
            Work::Idle => return done,
            work => done.push(work),
        }
    }
    panic!("pemindahan tidak selesai: {done:?}");
}

/// Sinkron dan pindahkan berkas beberapa kali, seperti aplikasi yang
/// dibiarkan menyala.
fn settle(dir: &Path, server: &FakeServer) {
    for _ in 0..3 {
        let report = sync(dir, server, None);
        assert_eq!(report.stop, None, "{report:?}");
        assert_eq!(report.problems, Vec::<String>::new());
        let problems: Vec<Work> = transfer_all(dir, server)
            .into_iter()
            .filter(|w| matches!(w, Work::Problem(_)))
            .collect();
        assert_eq!(problems, Vec::new());
    }
}

fn server_gallery(server: &FakeServer, id: &str) -> Vec<(String, bool)> {
    let profiles = server.profiles.borrow();
    let mut list: Vec<(String, bool)> = profiles[id]
        .backgrounds
        .values()
        .map(|(b, _)| (b.name.clone(), b.deleted_at.is_none()))
        .collect();
    list.sort();
    list
}

fn sha(bytes: &[u8]) -> String {
    use sha2::Digest;
    transfer::hex(&sha2::Sha256::digest(bytes))
}

/// Video lebih besar dari dua potongan.
fn video() -> Vec<u8> {
    (0..transfer::CHUNK_BYTES * 2 + 12_345)
        .map(|i| (i % 251) as u8)
        .collect()
}

fn first_song(library: &Library) -> u64 {
    library
        .items
        .iter()
        .find(|i| i.kind == Kind::Song)
        .unwrap()
        .id
}

/// Profil di A dengan gambar untuk lagu pertama dan video latar umum, sudah
/// sinkron ke server bersama berkasnya.
fn profile_with_backgrounds(a: &Path, server: &FakeServer) -> String {
    let opened = Store::open(a).unwrap();
    let id = opened.store.id().to_owned();
    let mut library = opened.library;
    put_file(a, &id, "Salib.jpg", b"gambar salib");
    put_file(a, &id, "Natal.mp4", &video());
    let song = first_song(&library);
    assert!(library.set_item_background(song, Some("Salib.jpg".into())));
    library.background_image = Some("Natal.mp4".into());
    opened.store.save(&library).unwrap();
    drop(opened.store);

    // Sinkron pertama menyambungkan profil; berkas diunggah sesudahnya, dan
    // catatannya ikut sinkron berikutnya.
    let report = sync(a, server, Some(&id));
    assert_eq!(report.problems, Vec::<String>::new());
    assert_eq!(server_gallery(server, &id), vec![]);
    let work = transfer_all(a, server);
    assert!(work.contains(&Work::Uploaded {
        name: "Salib.jpg".into()
    }));
    assert!(
        work.iter()
            .any(|w| matches!(w, Work::Uploading { name, done, .. } if name == "Natal.mp4" && *done == transfer::CHUNK_BYTES)),
        "{work:?}"
    );
    let report = sync(a, server, Some(&id));
    assert_eq!(report.problems, Vec::<String>::new());
    assert_eq!(
        server_gallery(server, &id),
        vec![("Natal.mp4".into(), true), ("Salib.jpg".into(), true)]
    );
    id
}

#[test]
fn backgrounds_travel_with_items_and_general_background() {
    let a = TempDir::new("bg-travel-a");
    let b = TempDir::new("bg-travel-b");
    let server = FakeServer::new();
    let id = profile_with_backgrounds(&a.0, &server);
    {
        let profiles = server.profiles.borrow();
        let p = &profiles[&id];
        assert!(
            p.items
                .values()
                .any(|(i, _)| i.background.as_deref() == Some("Salib.jpg"))
        );
        assert_eq!(
            p.settings.as_ref().unwrap().0.background_image.as_deref(),
            Some("Natal.mp4")
        );
    }

    let report = sync(&b.0, &server, None);
    assert_eq!(report.problems, Vec::<String>::new());
    let (store, library) = open(&b.0, &id);
    let song = library.item(first_song(&library)).unwrap();
    assert_eq!(song.background.as_deref(), Some("Salib.jpg"));
    assert_eq!(library.background_image.as_deref(), Some("Natal.mp4"));
    let pending: Vec<String> = store
        .pending_backgrounds()
        .unwrap()
        .into_iter()
        .map(|p| p.name)
        .collect();
    assert_eq!(pending, ["Natal.mp4", "Salib.jpg"]);
    drop(store);

    // Yang kecil diunduh lebih dulu; video per potongan.
    let work = transfer_all(&b.0, &server);
    let installed: Vec<&Work> = work
        .iter()
        .filter(|w| matches!(w, Work::Installed { .. }))
        .collect();
    assert_eq!(
        installed,
        [
            &Work::Installed {
                profile: id.clone(),
                name: "Salib.jpg".into()
            },
            &Work::Installed {
                profile: id.clone(),
                name: "Natal.mp4".into()
            }
        ]
    );
    assert_eq!(file(&b.0, &id, "Salib.jpg").unwrap(), b"gambar salib");
    assert_eq!(file(&b.0, &id, "Natal.mp4").unwrap(), video());
    assert!(
        !background::folder(&profile_dir(&b.0, &id))
            .join(".unduh")
            .exists()
    );
    let (store, _) = open(&b.0, &id);
    assert_eq!(store.pending_backgrounds().unwrap(), vec![]);
    drop(store);

    // Tidak ada yang dikirim balik: B tidak mengunggah dan galerinya tetap.
    let revision = server.profiles.borrow()[&id].revision;
    settle(&b.0, &server);
    settle(&a.0, &server);
    assert_eq!(server.profiles.borrow()[&id].revision, revision);
    assert_eq!(gallery(&b.0, &id), ["Natal.mp4", "Salib.jpg"]);
}

#[test]
fn deleted_backgrounds_disappear_on_other_computers() {
    let a = TempDir::new("bg-delete-a");
    let b = TempDir::new("bg-delete-b");
    let server = FakeServer::new();
    let id = profile_with_backgrounds(&a.0, &server);
    settle(&b.0, &server);
    assert_eq!(gallery(&b.0, &id), ["Natal.mp4", "Salib.jpg"]);

    // B menghapus gambar salib lewat Lentera.
    pause();
    let (store, _) = open(&b.0, &id);
    background::remove(&profile_dir(&b.0, &id), "Salib.jpg").unwrap();
    store.forget_background("Salib.jpg").unwrap();
    drop(store);
    settle(&b.0, &server);
    assert_eq!(
        server_gallery(&server, &id),
        vec![("Natal.mp4".into(), true), ("Salib.jpg".into(), false)]
    );

    let report = sync(&a.0, &server, None);
    assert_eq!(report.problems, Vec::<String>::new());
    assert_eq!(gallery(&a.0, &id), ["Natal.mp4"]);
    let (_, library) = open(&a.0, &id);
    assert_eq!(library.item(first_song(&library)).unwrap().background, None);
    // Tidak muncul lagi dan tidak diunduh lagi.
    settle(&a.0, &server);
    assert_eq!(gallery(&a.0, &id), ["Natal.mp4"]);

    // Berkas yang hilang dari folder di luar Lentera diunduh lagi.
    fs::remove_file(background::folder(&profile_dir(&a.0, &id)).join("Natal.mp4")).unwrap();
    settle(&a.0, &server);
    assert_eq!(file(&a.0, &id, "Natal.mp4").unwrap(), video());
    assert_eq!(
        server_gallery(&server, &id),
        vec![("Natal.mp4".into(), true), ("Salib.jpg".into(), false)]
    );

    // Gambar baru dengan nama latar yang sudah dihapus adalah latar baru.
    pause();
    put_file(&a.0, &id, "Salib.jpg", b"salib baru");
    settle(&a.0, &server);
    settle(&b.0, &server);
    assert_eq!(file(&b.0, &id, "Salib.jpg").unwrap(), b"salib baru");
}

#[test]
fn replaced_files_travel_and_old_versions_are_replaced() {
    let a = TempDir::new("bg-replace-a");
    let b = TempDir::new("bg-replace-b");
    let server = FakeServer::new();
    let id = profile_with_backgrounds(&a.0, &server);
    settle(&b.0, &server);

    // Berkas diganti di luar Lentera (misalnya disalin lewat Explorer).
    pause();
    put_file(&b.0, &id, "Salib.jpg", b"salib versi kedua");
    settle(&b.0, &server);
    settle(&a.0, &server);
    assert_eq!(file(&a.0, &id, "Salib.jpg").unwrap(), b"salib versi kedua");
    assert_eq!(
        server_gallery(&server, &id),
        vec![("Natal.mp4".into(), true), ("Salib.jpg".into(), true)]
    );
}

/// Profil yang sama di A dan B, belum ada latar.
fn shared_profile(a: &Path, b: &Path, server: &FakeServer) -> String {
    let id = Store::open(a).unwrap().store.id().to_owned();
    settle(a, server);
    settle(b, server);
    id
}

#[test]
fn same_name_with_other_content_gets_a_number() {
    for same_size in [false, true] {
        let a = TempDir::new(&format!("bg-name-a-{same_size}"));
        let b = TempDir::new(&format!("bg-name-b-{same_size}"));
        let server = FakeServer::new();
        let id = shared_profile(&a.0, &b.0, &server);
        let theirs: &[u8] = if same_size {
            b"natal B"
        } else {
            b"natal dari B"
        };
        put_file(&a.0, &id, "Natal.jpg", b"natal A");
        put_file(&b.0, &id, "Natal.jpg", theirs);
        // B memakai gambarnya sendiri untuk latar umum.
        let (store, mut library) = open(&b.0, &id);
        library.background_image = Some("Natal.jpg".into());
        store.save(&library).unwrap();
        drop(store);

        settle(&a.0, &server);
        settle(&b.0, &server);
        settle(&a.0, &server);
        for dir in [&a.0, &b.0] {
            assert_eq!(gallery(dir, &id), ["Natal (2).jpg", "Natal.jpg"]);
            assert_eq!(file(dir, &id, "Natal.jpg").unwrap(), b"natal A");
            assert_eq!(file(dir, &id, "Natal (2).jpg").unwrap(), theirs);
            let (_, library) = open(dir, &id);
            assert_eq!(library.background_image.as_deref(), Some("Natal (2).jpg"));
        }
    }
}

#[test]
fn same_file_added_on_two_computers_is_one_background() {
    let a = TempDir::new("bg-same-a");
    let b = TempDir::new("bg-same-b");
    let server = FakeServer::new();
    let id = shared_profile(&a.0, &b.0, &server);
    put_file(&a.0, &id, "Natal.jpg", b"natal");
    put_file(&b.0, &id, "Natal.jpg", b"natal");
    settle(&a.0, &server);
    let uploaded = server.calls.get();
    settle(&b.0, &server);
    settle(&a.0, &server);
    for dir in [&a.0, &b.0] {
        assert_eq!(gallery(dir, &id), ["Natal.jpg"]);
    }
    assert_eq!(
        server_gallery(&server, &id),
        vec![("Natal.jpg".into(), true)]
    );
    // B tidak perlu mengunggah berkas yang sudah ada.
    assert!(server.blobs.borrow().len() == 1 && server.calls.get() > uploaded);
}

#[test]
fn name_taken_by_another_computer_meanwhile_gets_a_number() {
    let a = TempDir::new("bg-race-a");
    let server = FakeServer::new();
    let id = Store::open(&a.0).unwrap().store.id().to_owned();
    settle(&a.0, &server);
    put_file(&a.0, &id, "Natal.jpg", b"natal A");
    sync(&a.0, &server, None);
    transfer_all(&a.0, &server);
    // Komputer lain mengirim "Natal.jpg" tepat sebelum kiriman A.
    let other = b"natal dari komputer lain".to_vec();
    server
        .blobs
        .borrow_mut()
        .insert(sha(&other), (other.len() as u64, other.clone()));
    *server.inject.borrow_mut() = Some(RemoteBackground {
        name: "Natal.jpg".into(),
        sha256: sha(&other),
        size: other.len() as u64,
        created_at: 1,
        updated_at: 1,
        deleted_at: None,
    });
    settle(&a.0, &server);
    assert_eq!(gallery(&a.0, &id), ["Natal (2).jpg", "Natal.jpg"]);
    assert_eq!(file(&a.0, &id, "Natal.jpg").unwrap(), other);
    assert_eq!(file(&a.0, &id, "Natal (2).jpg").unwrap(), b"natal A");
    assert_eq!(
        server_gallery(&server, &id),
        vec![("Natal (2).jpg".into(), true), ("Natal.jpg".into(), true)]
    );
}

#[test]
fn missing_upload_is_sent_again_before_the_record() {
    let a = TempDir::new("bg-missing-a");
    let server = FakeServer::new();
    let id = Store::open(&a.0).unwrap().store.id().to_owned();
    settle(&a.0, &server);
    put_file(&a.0, &id, "Salib.jpg", b"salib");
    sync(&a.0, &server, None);
    transfer_all(&a.0, &server);
    // Server membuang unggahan (misalnya terlalu lama tidak dipakai).
    server.blobs.borrow_mut().clear();
    let report = sync(&a.0, &server, None);
    assert_eq!(report.problems, Vec::<String>::new());
    assert_eq!(server_gallery(&server, &id), vec![]);
    settle(&a.0, &server);
    assert_eq!(
        server_gallery(&server, &id),
        vec![("Salib.jpg".into(), true)]
    );
    assert_eq!(server.blobs.borrow()[&sha(b"salib")].1, b"salib");
}

#[test]
fn backgrounds_chosen_before_the_server_kept_them_are_sent_once_it_does() {
    let a = TempDir::new("bg-old-a");
    let b = TempDir::new("bg-old-b");
    let server = FakeServer::new();
    server.old.set(true);
    let opened = Store::open(&a.0).unwrap();
    let id = opened.store.id().to_owned();
    let mut library = opened.library;
    put_file(&a.0, &id, "Salib.jpg", b"salib");
    library.set_item_background(first_song(&library), Some("Salib.jpg".into()));
    library.background_image = Some("Salib.jpg".into());
    opened.store.save(&library).unwrap();
    drop(opened.store);
    settle(&a.0, &server);
    settle(&b.0, &server);
    // Server lama: tidak ada yang diunggah, latar di sini tetap.
    assert!(server.blobs.borrow().is_empty());
    let (_, library) = open(&a.0, &id);
    assert_eq!(library.background_image.as_deref(), Some("Salib.jpg"));
    assert_eq!(
        library
            .item(first_song(&library))
            .unwrap()
            .background
            .as_deref(),
        Some("Salib.jpg")
    );

    // Server diperbarui.
    server.old.set(false);
    settle(&a.0, &server);
    settle(&b.0, &server);
    let (_, library) = open(&b.0, &id);
    assert_eq!(library.background_image.as_deref(), Some("Salib.jpg"));
    assert_eq!(
        library
            .item(first_song(&library))
            .unwrap()
            .background
            .as_deref(),
        Some("Salib.jpg")
    );
    assert_eq!(file(&b.0, &id, "Salib.jpg").unwrap(), b"salib");
}

#[test]
fn local_file_with_the_name_of_a_pending_download_is_kept() {
    let a = TempDir::new("bg-pending-a");
    let b = TempDir::new("bg-pending-b");
    let server = FakeServer::new();
    let id = shared_profile(&a.0, &b.0, &server);
    put_file(&a.0, &id, "Natal.jpg", b"natal A");
    settle(&a.0, &server);
    sync(&b.0, &server, None);
    // Sebelum unduhan selesai, B menambah gambar sendiri dengan nama itu.
    put_file(&b.0, &id, "Natal.jpg", b"punya B");
    settle(&b.0, &server);
    settle(&a.0, &server);
    for dir in [&a.0, &b.0] {
        assert_eq!(gallery(dir, &id), ["Natal (2).jpg", "Natal.jpg"]);
        assert_eq!(file(dir, &id, "Natal.jpg").unwrap(), b"natal A");
        assert_eq!(file(dir, &id, "Natal (2).jpg").unwrap(), b"punya B");
    }
}

#[test]
fn videos_with_the_same_name_and_size_are_compared_after_hashing() {
    for same in [false, true] {
        let a = TempDir::new(&format!("bg-video-a-{same}"));
        let b = TempDir::new(&format!("bg-video-b-{same}"));
        let server = FakeServer::new();
        let id = shared_profile(&a.0, &b.0, &server);
        let theirs: &[u8] = if same { b"video A" } else { b"video B" };
        put_file(&a.0, &id, "Natal.mp4", b"video A");
        put_file(&b.0, &id, "Natal.mp4", theirs);
        settle(&a.0, &server);
        // B belum menghitung videonya saat catatan A datang.
        sync(&b.0, &server, None);
        let work = transfer_all(&b.0, &server);
        assert_eq!(
            work.contains(&Work::Changed {
                profile: id.clone(),
                library: false
            }),
            !same,
            "{work:?}"
        );
        settle(&b.0, &server);
        settle(&a.0, &server);
        let expected: &[&str] = if same {
            &["Natal.mp4"]
        } else {
            &["Natal (2).mp4", "Natal.mp4"]
        };
        for dir in [&a.0, &b.0] {
            assert_eq!(gallery(dir, &id), expected);
            assert_eq!(file(dir, &id, "Natal.mp4").unwrap(), b"video A");
        }
        if !same {
            assert_eq!(file(&a.0, &id, "Natal (2).mp4").unwrap(), b"video B");
        }
        assert_eq!(server.blobs.borrow().len(), if same { 1 } else { 2 });
    }
}

/// Langkah pemindahan sampai `stop` terpenuhi.
fn step_until(transfers: &mut Transfers, server: &FakeServer, stop: impl Fn(&Work) -> bool) {
    for _ in 0..100 {
        let work = transfers.step(server).unwrap();
        assert_ne!(work, Work::Idle, "pemindahan selesai terlalu cepat");
        if stop(&work) {
            return;
        }
    }
    panic!("langkah yang ditunggu tidak terjadi");
}

/// Kemajuan pertama yang dilaporkan untuk berkas yang sedang dipindahkan.
fn first_progress(work: &[Work]) -> Option<u64> {
    work.iter().find_map(|w| match w {
        Work::Uploading { done, .. } | Work::Downloading { done, .. } => Some(*done),
        _ => None,
    })
}

#[test]
fn interrupted_transfers_continue_where_they_stopped() {
    let a = TempDir::new("bg-resume-a");
    let b = TempDir::new("bg-resume-b");
    let server = FakeServer::new();
    let id = shared_profile(&a.0, &b.0, &server);
    let natal = video();
    put_file(&a.0, &id, "Natal.mp4", &natal);
    let chunk = transfer::CHUNK_BYTES;

    // Internet putus setelah potongan pertama terunggah, lalu Lentera dibuka
    // lagi: unggahan berlanjut dari potongan kedua.
    sync(&a.0, &server, None);
    let mut transfers = Transfers::new(&a.0, ACCOUNT);
    step_until(
        &mut transfers,
        &server,
        |w| matches!(w, Work::Uploading { done, .. } if *done == chunk),
    );
    *server.fail.borrow_mut() = Some(ApiError::offline("tidak ada jaringan"));
    assert!(transfers.step(&server).unwrap_err().is_offline());
    drop(transfers);
    let work = transfer_all(&a.0, &server);
    assert_eq!(first_progress(&work), Some(2 * chunk), "{work:?}");
    assert!(work.contains(&Work::Uploaded {
        name: "Natal.mp4".into()
    }));
    settle(&a.0, &server);

    // Sama untuk unduhan di B.
    sync(&b.0, &server, None);
    let mut transfers = Transfers::new(&b.0, ACCOUNT);
    step_until(
        &mut transfers,
        &server,
        |w| matches!(w, Work::Downloading { done, .. } if *done == chunk),
    );
    *server.fail.borrow_mut() = Some(ApiError::offline("tidak ada jaringan"));
    assert!(transfers.step(&server).unwrap_err().is_offline());
    drop(transfers);
    assert_eq!(file(&b.0, &id, "Natal.mp4"), None);
    let work = transfer_all(&b.0, &server);
    assert_eq!(first_progress(&work), Some(2 * chunk), "{work:?}");
    assert_eq!(file(&b.0, &id, "Natal.mp4").unwrap(), natal);
    // Berkas unduhan sementara tidak tertinggal.
    let downloads = background::folder(&profile_dir(&b.0, &id)).join(background::DOWNLOADS_DIR);
    assert_eq!(fs::read_dir(&downloads).map_or(0, |d| d.count()), 0);
}
