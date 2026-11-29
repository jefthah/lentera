use super::*;
use crate::easyworship::paradox::tests::{alpha, memo_field, table};
use image::{RgbImage, codecs::jpeg::JpegEncoder};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("lentera-ewbg-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn jpeg(width: u32, height: u32, shade: u8) -> Vec<u8> {
    let image = RgbImage::from_pixel(width, height, image::Rgb([shade, 40, 90]));
    let mut bytes = Vec::new();
    JpegEncoder::new(&mut bytes).encode_image(&image).unwrap();
    bytes
}

/// Menambahkan blob ke isi berkas `.MB` dalam blok tipe 2 sendiri.
/// Hasilnya letak bloknya.
fn mb_blob(mb: &mut Vec<u8>, data: &[u8]) -> u32 {
    if mb.is_empty() {
        mb.resize(0x100, 0);
    }
    let block = mb.len().div_ceil(0x100) * 0x100;
    mb.resize(block, 0);
    mb.push(2);
    mb.extend([0u8; 8]);
    mb.extend(data);
    block as u32
}

fn short(value: i16) -> Vec<u8> {
    let mut b = value.to_be_bytes();
    b[0] ^= 0x80;
    b.to_vec()
}

fn logical(value: bool) -> Vec<u8> {
    vec![if value { 0x81 } else { 0x80 }]
}

fn blob_field(mb: &mut Vec<u8>, data: Option<&[u8]>) -> Vec<u8> {
    match data {
        Some(data) => memo_field(20, mb_blob(mb, data), data.len()),
        None => vec![0u8; 20],
    }
}

/// Lebar kolom letak berkas di galeri buatan: paling lebar yang bisa di
/// Paradox, karena letak folder sementara (di macOS sekitar 90 karakter)
/// ikut ditulis.
const GALLERY_PATH: usize = 255;

/// Galeri latar EasyWorship 2009: (jenis, letak berkas, gambar di database).
fn gallery_2009(dir: &Path, rows: &[(i16, &str, Option<&[u8]>)]) {
    let fields = [
        ("Index", 0x03, 2),
        ("BK Type", 0x03, 2),
        ("BK Bitmap Name", 0x01, GALLERY_PATH as u8),
        ("BK Bitmap", 0x10, 20),
    ];
    let mut mb = Vec::new();
    let records: Vec<Vec<u8>> = rows
        .iter()
        .enumerate()
        .map(|(i, (kind, path, picture))| {
            assert!(path.len() <= GALLERY_PATH, "letak terlalu panjang: {path}");
            [
                short(i as i16),
                short(*kind),
                alpha(path.as_bytes(), GALLERY_PATH),
                blob_field(&mut mb, *picture),
            ]
            .concat()
        })
        .collect();
    fs::write(dir.join("BackGrounds.DB"), table(&fields, &records)).unwrap();
    fs::write(dir.join("BackGrounds.MB"), mb).unwrap();
}

/// Satu lagu EasyWorship 2009: judul, lirik, latar sendiri (jenis dan
/// letak), dan gambar di database.
type Song2009<'a> = (&'a str, &'a str, Option<(i16, &'a str)>, Option<&'a [u8]>);

/// Tabel lagu EasyWorship 2009 beserta berkas `.MB`-nya.
fn songs_2009(dir: &Path, rows: &[Song2009]) {
    let fields = [
        ("Title", 0x01, 20),
        ("Words", 0x0C, 20),
        ("Default Background", 0x09, 1),
        ("BK Type", 0x03, 2),
        ("BK Bitmap Name", 0x01, 60),
        ("BK Bitmap", 0x10, 20),
    ];
    let mut mb = Vec::new();
    let records: Vec<Vec<u8>> = rows
        .iter()
        .map(|(title, words, own, picture)| {
            let words = memo_field(20, mb_blob(&mut mb, words.as_bytes()), words.len());
            let (kind, path) = own.unwrap_or((0, ""));
            [
                alpha(title.as_bytes(), 20),
                words,
                logical(own.is_none()),
                short(kind),
                alpha(path.as_bytes(), 60),
                blob_field(&mut mb, *picture),
            ]
            .concat()
        })
        .collect();
    fs::write(dir.join("Songs.DB"), table(&fields, &records)).unwrap();
    fs::write(dir.join("Songs.MB"), mb).unwrap();
}

fn library(songs: &[(&str, &str)]) -> Library {
    let mut library = Library::default();
    library.items.clear();
    for (title, content) in songs {
        library.add(Kind::Song, (*title).into(), (*content).into());
    }
    library
}

fn id_of(library: &Library, title: &str) -> u64 {
    library.items.iter().find(|i| i.title == title).unwrap().id
}

#[test]
fn easyworship_2009_gallery_and_songs() {
    let root = temp_dir("2009");
    let data = root.join("Databases").join("Data");
    fs::create_dir_all(&data).unwrap();
    let here = root.join("asli");
    fs::create_dir_all(&here).unwrap();
    let salib = here.join("Salib.wmv");
    fs::write(&salib, b"video salib").unwrap();
    let salib = salib.to_string_lossy().into_owned();
    let natal = jpeg(64, 36, 200);
    let kasih = jpeg(48, 27, 10);
    gallery_2009(
        &data,
        &[
            (4, &salib, None),
            // Gambar asli hilang, salinannya ada di database.
            (3, r"E:\gambar\Natal.jpg", Some(&natal)),
            // Video hilang: gambar diamnya tidak dipakai.
            (4, r"D:\Background EW\CAMPUR\Awan.wmv", Some(&natal)),
            (4, r"D:\Background EW\CAMPUR\Laut.mkv", None),
            (0, "", None),
            (1, "", None),
        ],
    );
    // Lagu memakai letak lama Salib.wmv; berkasnya ketemu di folder pencarian.
    // Lirik lebih dari 10 huruf supaya tersimpan di berkas .MB.
    let lama = r"C:\lama\Salib.wmv";
    songs_2009(
        &data,
        &[
            ("Kasih", "Kasih Tuhan kekal", Some((4, lama)), None),
            // Judul sama, lirik versi lain: dicocokkan lewat judul.
            (
                "Hari Ini",
                "Versi lama sekali",
                Some((3, r"E:\Kasih.jpg")),
                Some(&kasih),
            ),
            (
                "Awan",
                "Awan putih bersih",
                Some((4, r"D:\Background EW\CAMPUR\Awan.wmv")),
                None,
            ),
            ("Dua", "Lirik nomor dua", Some((4, lama)), None),
            ("Sendiri", "Punya latar sendiri", Some((4, lama)), None),
            ("Tidak Ada", "Tidak di pustaka", Some((4, lama)), None),
            ("Biasa", "Tanpa latar sendiri", None, None),
            ("Warna", "Latar warna saja", Some((0, "")), None),
        ],
    );
    let mut lib = library(&[
        ("Kasih", "Kasih Tuhan kekal"),
        ("Hari Ini", "Versi baru"),
        ("Awan", "Awan putih bersih"),
        ("Dua", "Lirik lain"),
        ("Dua (2)", "Lirik lain lagi"),
        ("Sendiri", "Punya latar sendiri"),
        ("Biasa", "Tanpa latar sendiri"),
    ]);
    let sendiri = id_of(&lib, "Sendiri");
    lib.set_item_background(sendiri, Some("Pilihan.jpg".into()));

    let scan = scan_backgrounds(&root).unwrap();
    assert_eq!(scan.databases.len(), 2, "{:?}", scan.problems);
    assert!(scan.problems.is_empty());
    // Galeri: 4 rujukan berkas, 2 warna/gradien. Lagu: 6 berlatar berkas, 1 warna.
    assert_eq!(scan.references.len(), 4 + 6);
    assert_eq!(scan.plain, 3);
    assert_eq!(scan.empty_songs, 0);

    let mut search = SearchIndex::default();
    assert_eq!(search.add_folder(&here), 1);
    let plan = plan_backgrounds(&scan, &search, &lib, true);
    // Salib.wmv sekali saja, Natal dan Kasih dari database.
    assert_eq!(plan.files.len(), 3);
    assert_eq!((plan.images(), plan.videos()), (2, 1));
    assert_eq!(plan.files[0].source, Source::File(PathBuf::from(&salib)));
    assert_eq!(plan.files[0].stem, "Salib");
    assert!(matches!(&plan.files[1].source, Source::Embedded(e) if e.read().unwrap() == natal));
    assert_eq!(plan.files[1].stem, "Natal");
    assert_eq!(plan.files[2].stem, "Kasih");
    assert_eq!(
        plan.rejected,
        [Rejected {
            path: r"D:\Background EW\CAMPUR\Laut.mkv".into(),
            reason: "format .mkv belum didukung".into(),
            songs: 0,
        }]
    );
    assert_eq!(
        plan.missing,
        [Missing {
            path: r"D:\Background EW\CAMPUR\Awan.wmv".into(),
            songs: 1,
        }]
    );
    assert_eq!(
        plan.missing_folders(),
        [(r"D:\Background EW\CAMPUR".to_owned(), 1, 1)]
    );
    let links: Vec<(u64, usize, bool)> = plan
        .links
        .iter()
        .map(|l| (l.item, l.file, l.by_title))
        .collect();
    assert_eq!(
        links,
        [
            (id_of(&lib, "Kasih"), 0, false),
            (id_of(&lib, "Hari Ini"), 2, true),
        ]
    );
    assert_eq!(
        plan.songs,
        SongCounts {
            exact: 1,
            by_title: 1,
            kept: 1,
            missing_file: 1,
            rejected_file: 0,
            not_in_library: 1,
            ambiguous: 1,
        }
    );

    // Folder pencarian menemukan video yang hilang menurut namanya.
    let usb = root.join("flashdisk").join("CAMPUR");
    fs::create_dir_all(&usb).unwrap();
    fs::write(usb.join("awan.WMV"), b"video awan").unwrap();
    assert_eq!(search.add_folder(&root.join("flashdisk")), 1);
    assert_eq!(search.add_folder(&root.join("flashdisk")), 0);
    let plan = plan_backgrounds(&scan, &search, &lib, true);
    assert!(plan.missing.is_empty());
    assert_eq!(plan.files.len(), 4);
    assert_eq!(plan.songs.exact, 2);
    assert_eq!(plan.songs.missing_file, 0);

    // Komputer tanpa pemutar video: video ditolak, lagunya tetap latar umum.
    let plan = plan_backgrounds(&scan, &search, &lib, false);
    assert_eq!(plan.videos(), 0);
    assert_eq!(plan.songs.rejected_file, 2);
    assert_eq!(plan.songs.by_title, 1);

    // Gambar dari database bisa disimpan sebagai latar, sekali saja.
    let profile = root.join("profil");
    let Source::Embedded(embedded) = &plan.files[0].source else {
        panic!("{:?}", plan.files[0]);
    };
    let bytes = embedded.read().unwrap();
    let added = background::add_image_bytes(&profile, &bytes, "Natal").unwrap();
    assert_eq!(added, background::Added::New("Natal.jpg".into()));
    let again = background::add_image_bytes(&profile, &bytes, "Natal lagi").unwrap();
    assert_eq!(again, background::Added::Existing("Natal.jpg".into()));
    assert!(background::add_image_bytes(&profile, b"bukan gambar", "Rusak").is_err());
    assert_eq!(background::list(&profile), ["Natal.jpg"]);

    // Berkas EasyWorship tidak berubah.
    let mut names: Vec<_> = fs::read_dir(&data)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["BackGrounds.DB", "BackGrounds.MB", "Songs.DB", "Songs.MB"]
    );
    fs::remove_dir_all(root).unwrap();
}

/// EasyWorship 6–8 seperti terpasang: `Default\v6.1\Databases\Data` dan
/// `Default\Resources`.
#[test]
fn easyworship_7_media_themes_and_song_layouts() {
    let root = temp_dir("ew7");
    let default = root.join("Default");
    let data = default.join("v6.1").join("Databases").join("Data");
    let resources = default.join("Resources");
    for dir in [
        &data,
        &resources.join("Videos"),
        &resources.join("SharedMedia"),
    ] {
        fs::create_dir_all(dir).unwrap();
    }
    fs::write(resources.join("Videos").join("Promo.mp4"), b"promo").unwrap();
    fs::write(
        resources.join("SharedMedia").join("b08fnn.JPG"),
        jpeg(32, 18, 5),
    )
    .unwrap();
    fs::write(
        resources.join("SharedMedia").join("1ed5.JPG"),
        jpeg(32, 18, 9),
    )
    .unwrap();
    let loop_video = root.join("Background Loop").join("Salib.mpg");
    fs::create_dir_all(loop_video.parent().unwrap()).unwrap();
    fs::write(&loop_video, b"salib").unwrap();
    let loop_video = loop_video.to_string_lossy().into_owned();

    let media = Connection::open(data.join("Media.db")).unwrap();
    media
        .execute_batch(
            "CREATE TABLE media (rowid INTEGER PRIMARY KEY, media_type INT, title TEXT,
                 path TEXT, filename TEXT, filesize INT);
             INSERT INTO media VALUES
                 (1, 1, 'Promo', '<videos>', 'Promo.mp4', 5),
                 (2, 2, 'Pengumuman', 'C:\\Users\\Gereja\\Downloads\\', 'Info.png', 10),
                 (3, 5, 'Lagu', '<audio>', 'Lagu.mp3', 99),
                 (4, 3, 'Kamera', NULL, NULL, NULL);",
        )
        .unwrap();
    drop(media);
    let layouts = Connection::open(data.join("PresentationLayouts.db")).unwrap();
    layouts
        .execute_batch(
            "CREATE TABLE file (rowid INTEGER PRIMARY KEY, file_hash TEXT, filename TEXT,
                 shared_filename TEXT);
             CREATE TABLE resource_image (rowid INTEGER PRIMARY KEY, resource_id INT,
                 file_id INT, original_filename TEXT);
             CREATE TABLE resource_video (rowid INTEGER PRIMARY KEY, resource_id INT,
                 file_id INT, original_filename TEXT);
             CREATE TABLE presentation (rowid INTEGER PRIMARY KEY, presentation_type INT,
                 title TEXT);
             CREATE TABLE slide (rowid INTEGER PRIMARY KEY, presentation_id INT,
                 order_index INT);
             CREATE TABLE element (rowid INTEGER PRIMARY KEY, slide_id INT,
                 element_type INT, order_index INT, foreground_resource_id INT,
                 background_resource_id INT);
             INSERT INTO file VALUES (1, 'x', 'b08fnn.JPG', ''), (2, 'y', '1ed5.JPG', '');
             INSERT INTO resource_image VALUES (1, 10, 1, 'C:\\lama\\b08fnn.JPG'),
                 (2, 11, 2, ''), (3, 12, NULL, 'C:\\Users\\Gereja\\Hilang.jpg');
             INSERT INTO resource_video VALUES (1, 20, NULL, 'LOOP');
             -- 1–2 tema, 3 tata letak lagu, 4 presentasi khotbah, 5 tema warna.
             INSERT INTO presentation VALUES (1, 13, 'Video'), (2, 14, 'Image'),
                 (3, 6, 'Kasih'), (4, 10, 'Khotbah'), (5, 13, 'Warna');
             INSERT INTO slide VALUES (1, 1, 0), (2, 2, 0), (3, 3, 0), (4, 4, 0), (5, 5, 0),
                 (6, 3, 1);
             -- Elemen teks (jenis 1) diabaikan; latar adalah elemen jenis 0.
             INSERT INTO element VALUES (1, 1, 1, 0, 11, NULL), (2, 1, 0, 1, 20, NULL),
                 (3, 2, 0, 0, 10, NULL), (4, 3, 0, 0, 12, NULL), (5, 6, 0, 0, 10, NULL),
                 (6, 4, 2, 0, 11, NULL), (7, 5, 0, 0, 99, NULL);",
        )
        .unwrap();
    layouts
        .execute(
            "UPDATE resource_video SET original_filename = ?1",
            [&loop_video],
        )
        .unwrap();
    drop(layouts);
    let songs = Connection::open(data.join("Songs.db")).unwrap();
    songs
        .execute_batch(
            "CREATE TABLE song (rowid INTEGER PRIMARY KEY, title TEXT NOT NULL,
                 presentation_id INT);
             INSERT INTO song VALUES (1, 'Kasih', 3), (2, 'Biasa', NULL);",
        )
        .unwrap();
    drop(songs);
    let words = Connection::open(data.join("SongWords.db")).unwrap();
    words
        .execute_batch(
            "CREATE TABLE word (rowid INTEGER PRIMARY KEY, song_id INTEGER, words rtf);
             INSERT INTO word VALUES (1, 1, 'Kasih Tuhan'), (2, 2, 'Biasa');",
        )
        .unwrap();
    drop(words);

    let scan = scan_backgrounds(&root).unwrap();
    assert_eq!(scan.databases.len(), 3, "{:?}", scan.problems);
    assert_eq!(scan.resources, std::slice::from_ref(&resources));
    let refs: Vec<(Origin, bool, &str)> = scan
        .references
        .iter()
        .map(|r| (r.origin, r.video, r.file_name()))
        .collect();
    assert_eq!(
        refs,
        [
            (Origin::Song, false, "Hilang.jpg"),
            (Origin::Media, true, "Promo.mp4"),
            (Origin::Media, false, "Info.png"),
            (Origin::Theme, true, "Salib.mpg"),
            (Origin::Theme, false, "b08fnn.JPG"),
        ]
    );
    // Tema warna saja tidak membawa berkas; presentasi khotbah tidak ikut.
    assert_eq!(scan.plain, 1);
    assert_eq!(
        scan.references[1].path,
        resources.join("Videos").join("Promo.mp4").to_string_lossy()
    );
    assert_eq!(scan.references[1].size, Some(5));

    let lib = library(&[("Kasih", "Kasih Tuhan")]);
    let plan = plan_backgrounds(&scan, &SearchIndex::default(), &lib, true);
    let stems: Vec<&str> = plan.files.iter().map(|f| f.stem.as_str()).collect();
    assert_eq!(stems, ["Promo", "Salib", "b08fnn"]);
    let missing: Vec<&str> = plan.missing.iter().map(|m| file_name(&m.path)).collect();
    assert_eq!(missing, ["Hilang.jpg", "Info.png"]);
    assert_eq!(plan.songs.missing_file, 1);
    assert!(plan.links.is_empty());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn no_databases_and_search_preferences() {
    let root = temp_dir("kosong");
    assert!(
        scan_backgrounds(&root)
            .unwrap_err()
            .contains("tidak berisi")
    );

    let a = root.join("a");
    let b = root.join("b").join("dalam");
    fs::create_dir_all(&a).unwrap();
    fs::create_dir_all(&b).unwrap();
    fs::write(a.join("Salib.mp4"), b"12345").unwrap();
    fs::write(b.join("SALIB.mp4"), b"123").unwrap();
    fs::write(b.join("catatan.txt"), b"bukan latar").unwrap();
    let mut search = SearchIndex::default();
    assert_eq!(search.add_folder(&root), 2);
    assert_eq!(search.folders(), std::slice::from_ref(&root));
    assert_eq!(search.find("salib.MP4", Some(3)).unwrap().1, 3);
    assert_eq!(search.find("salib.mp4", Some(5)).unwrap().1, 5);
    assert!(search.find("salib.mp4", None).is_some());
    assert!(search.find("catatan.txt", None).is_none());

    // Salinan yang namanya dirapikan: spasi ganda dirapatkan dan nama
    // panjang dipotong.
    let long = "cross background loop  HD free motion graphics  Background loop video";
    let cut = "cross background loop HD free motion graphics Back";
    fs::write(a.join(format!("{cut}.wmv")), b"salib").unwrap();
    fs::write(a.join("Awan Putih.mpg"), b"awan").unwrap();
    let mut search = SearchIndex::default();
    assert_eq!(search.add_folder(&a), 3);
    let hit = |name: &str| search.find(name, None).map(|(p, _)| p.to_path_buf());
    assert_eq!(
        hit(&format!("{long}.WMV")),
        Some(a.join(format!("{cut}.wmv")))
    );
    assert_eq!(hit("awan  putih .mpg"), Some(a.join("Awan Putih.mpg")));
    // Potongan yang terlalu pendek atau ekstensinya lain tidak dipakai.
    assert_eq!(hit("Awan Putih Bersih.mpg"), None);
    assert_eq!(hit(&format!("{long}.mp4")), None);

    // Jenis berkas menurut ekstensinya; EasyWorship kadang mencatat PNG
    // sebagai video.
    assert!(!is_video_path(r"C:\Unduhan\Pengumuman.png", true));
    assert!(is_video_path(r"D:\Latar\Laut.MKV", false));
    assert!(is_video_path(r"C:\Unduhan\mandarin 3", true));

    // Video di atas batas ditolak walaupun ketemu.
    let big = root.join("Besar.mp4");
    fs::File::create(&big)
        .unwrap()
        .set_len(background::MAX_VIDEO_BYTES + 1)
        .unwrap();
    let scan = Scan {
        databases: vec![root.clone()],
        references: vec![Reference {
            origin: Origin::Media,
            video: true,
            path: big.to_string_lossy().into_owned(),
            size: None,
            embedded: None,
            song: None,
        }],
        ..Scan::default()
    };
    let plan = plan_backgrounds(&scan, &SearchIndex::default(), &Library::default(), true);
    assert!(plan.files.is_empty());
    assert_eq!(plan.rejected[0].reason, "lebih besar dari 500 MB");
    fs::remove_dir_all(root).unwrap();
}

/// Data EasyWorship sungguhan, hanya dibaca:
///
/// ```text
/// LENTERA_EW_DIR=<folder EasyWorship> LENTERA_EW_SEARCH=<folder>;<folder>
/// LENTERA_EW_LIBRARY=<profil>\library.db
/// cargo test -p lentera-core real_easyworship_backgrounds -- --ignored --nocapture
/// ```
#[test]
#[ignore]
fn real_easyworship_backgrounds() {
    let dir = std::env::var_os("LENTERA_EW_DIR").expect("LENTERA_EW_DIR");
    let started = std::time::Instant::now();
    let scan = scan_backgrounds(Path::new(&dir)).unwrap();
    println!("baca database: {:?}", started.elapsed());
    for db in &scan.databases {
        println!("  {}", db.display());
    }
    for problem in &scan.problems {
        println!("  masalah: {problem}");
    }
    let mut origins: Vec<(Origin, usize)> = Vec::new();
    for r in &scan.references {
        match origins.iter_mut().find(|(o, _)| *o == r.origin) {
            Some(entry) => entry.1 += 1,
            None => origins.push((r.origin, 1)),
        }
    }
    println!(
        "rujukan {:?}, warna/gradien {}, lagu tanpa lirik {}",
        origins, scan.plain, scan.empty_songs
    );
    let mut search = SearchIndex::default();
    let started = std::time::Instant::now();
    for folder in scan.resources.iter().cloned().chain(
        std::env::var("LENTERA_EW_SEARCH")
            .unwrap_or_default()
            .split(';')
            .filter(|f| !f.is_empty())
            .map(PathBuf::from),
    ) {
        println!(
            "cari di {}: {} berkas",
            folder.display(),
            search.add_folder(&folder)
        );
    }
    println!("folder pencarian: {:?}", started.elapsed());
    let mut library = Library::default();
    library.items.clear();
    if let Some(db) = std::env::var_os("LENTERA_EW_LIBRARY") {
        let conn = open_sqlite(Path::new(&db)).unwrap();
        let mut statement = conn
            .prepare("SELECT title, content, background FROM items WHERE kind = 'song' AND deleted_at IS NULL")
            .unwrap();
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                ))
            })
            .unwrap();
        for row in rows {
            let (title, content, bg) = row.unwrap();
            let id = library.add(Kind::Song, title, content);
            library.set_item_background(id, bg);
        }
    }
    let plan = plan_backgrounds(&scan, &search, &library, true);
    println!(
        "berkas: {} gambar + {} video = {:.2} GiB",
        plan.images(),
        plan.videos(),
        plan.bytes() as f64 / (1u64 << 30) as f64
    );
    println!(
        "dari database: {}",
        plan.files
            .iter()
            .filter(|f| matches!(f.source, Source::Embedded(_)))
            .count()
    );
    println!(
        "lagu ({} di pustaka): {:?}",
        library.items.len(),
        plan.songs
    );
    println!("tidak ketemu: {} berkas", plan.missing.len());
    for (folder, files, songs) in plan.missing_folders().iter().take(8) {
        println!("  {folder}: {files} berkas, {songs} lagu");
    }
    println!("ditolak: {}", plan.rejected.len());
    for r in &plan.rejected {
        println!("  {} — {} ({} lagu)", r.path, r.reason, r.songs);
    }
}
