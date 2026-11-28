-- +goose Up

-- Latar gambar dan video (Lentera 0.9). Berkasnya disimpan di disk server (STORAGE_DIR), bukan
-- di database; tabel ini hanya mencatat siapa memiliki berkas apa.

-- Berkas yang diunggah, per akun, dikenali dari SHA-256 isinya. Berkas yang sama di beberapa
-- profil milik satu akun hanya disimpan sekali. complete_at kosong selama unggahan belum selesai.
-- used_at diperbarui setiap berkas diunggah atau dirujuk, supaya pembersihan tidak membuang
-- berkas yang baru saja dipakai.
CREATE TABLE blobs (
    account_id  bigint      NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    sha256      text        NOT NULL CHECK (sha256 ~ '^[0-9a-f]{64}$'),
    size        bigint      NOT NULL CHECK (size > 0),
    kind        text        NOT NULL CHECK (kind IN ('image', 'video')),
    created_at  timestamptz NOT NULL DEFAULT now(),
    used_at     timestamptz NOT NULL DEFAULT now(),
    complete_at timestamptz,
    PRIMARY KEY (account_id, sha256)
);

-- Galeri latar per profil. Seperti materi, latar yang dihapus tetap ada sebagai tanda hapus, dan
-- revision memakai penghitung profiles.revision yang sama. Nama berkas di perangkat adalah
-- kuncinya (tanpa beda huruf besar-kecil, seperti di Windows). created_at menandai asal latar:
-- dua latar bernama sama yang ditambahkan terpisah di dua komputer punya created_at berbeda.
-- blob_account adalah akun yang berkasnya dipakai; changed_at adalah waktu server terakhir latar
-- ini berubah, untuk menyimpan berkas latar yang dihapus selama 30 hari.
CREATE TABLE backgrounds (
    profile_id   uuid        NOT NULL REFERENCES profiles (id) ON DELETE CASCADE,
    name_key     text        NOT NULL,
    name         text        NOT NULL CHECK (char_length(name) BETWEEN 5 AND 80),
    sha256       text        NOT NULL CHECK (sha256 ~ '^[0-9a-f]{64}$'),
    size         bigint      NOT NULL CHECK (size > 0),
    blob_account bigint      REFERENCES accounts (id) ON DELETE SET NULL,
    created_at   bigint      NOT NULL,
    updated_at   bigint      NOT NULL,
    deleted_at   bigint,
    revision     bigint      NOT NULL,
    changed_at   timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (profile_id, name_key)
);
CREATE INDEX backgrounds_profile_revision_idx ON backgrounds (profile_id, revision);
CREATE INDEX backgrounds_blob_idx ON backgrounds (blob_account, sha256);

-- Latar sendiri untuk satu materi (nama berkas di galeri), dan latar umum gambar atau video.
-- Kosong berarti memakai latar umum, atau warna profiles.background.
ALTER TABLE items ADD COLUMN background text CHECK (char_length(background) <= 80);
ALTER TABLE profiles ADD COLUMN background_image text CHECK (char_length(background_image) <= 80);

-- +goose Down
ALTER TABLE profiles DROP COLUMN background_image;
ALTER TABLE items DROP COLUMN background;
DROP TABLE backgrounds;
DROP TABLE blobs;
