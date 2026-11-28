package storage_test

import (
	"bytes"
	"context"
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"io"
	"os"
	"path/filepath"
	"strconv"
	"testing"

	"github.com/jackc/pgx/v5/pgxpool"

	"github.com/jefthah/lentera/server/internal/storage"
	"github.com/jefthah/lentera/server/internal/testdb"
)

func setup(t *testing.T) (*storage.Store, *pgxpool.Pool, string) {
	t.Helper()
	pool := testdb.New(t)
	dir := t.TempDir()
	store, err := storage.New(pool, dir)
	if err != nil {
		t.Fatal(err)
	}
	store.FreeSpace = func(string) (int64, error) { return 100 << 30, nil }
	return store, pool, dir
}

func account(t *testing.T, pool *pgxpool.Pool, email string) int64 {
	t.Helper()
	var id int64
	if err := pool.QueryRow(context.Background(), `INSERT INTO accounts (email) VALUES ($1) RETURNING id`, email).Scan(&id); err != nil {
		t.Fatal(err)
	}
	return id
}

func shaOf(data []byte) string {
	sum := sha256.Sum256(data)
	return hex.EncodeToString(sum[:])
}

// jpeg is a file that starts like a JPEG picture.
func jpeg(size int) []byte {
	data := bytes.Repeat([]byte{0x42}, size)
	copy(data, []byte{0xFF, 0xD8, 0xFF, 0xE0})
	return data
}

func failure(t *testing.T, err error, status int, code string) {
	t.Helper()
	var e *storage.Error
	if !errors.As(err, &e) || e.Status != status || e.Code != code {
		t.Fatalf("err = %v (%+v), want %d %q", err, e, status, code)
	}
}

func TestUploadInChunksResumeAndOpen(t *testing.T) {
	ctx := context.Background()
	store, pool, dir := setup(t)
	budi := account(t, pool, "budi@gereja.org")
	data := jpeg(1000)
	sha := shaOf(data)

	status, err := store.Begin(ctx, budi, sha, int64(len(data)), storage.KindImage)
	if err != nil || status != (storage.Status{}) {
		t.Fatalf("Begin = %+v, %v", status, err)
	}
	if status, err := store.Write(ctx, budi, sha, 0, data[:400]); err != nil || status.Received != 400 || status.Complete {
		t.Fatalf("Write 1 = %+v, %v", status, err)
	}

	// The app restarts and asks where to continue.
	if status, err := store.Begin(ctx, budi, sha, int64(len(data)), storage.KindImage); err != nil || status.Received != 400 {
		t.Fatalf("Begin again = %+v, %v", status, err)
	}
	_, err = store.Write(ctx, budi, sha, 300, data[300:])
	failure(t, err, 409, "offset_mismatch")
	_, err = store.Write(ctx, budi, sha, 400, append(bytes.Clone(data[400:]), 1))
	failure(t, err, 422, "validation_failed")

	status, err = store.Write(ctx, budi, sha, 400, data[400:])
	if err != nil || status != (storage.Status{Received: 1000, Complete: true}) {
		t.Fatalf("Write 2 = %+v, %v", status, err)
	}
	if _, err := os.Stat(filepath.Join(dir, "uploads", strconv.FormatInt(budi, 10), sha+".part")); !errors.Is(err, os.ErrNotExist) {
		t.Fatalf("part file left: %v", err)
	}

	// Once complete, both calls only report it.
	if status, err := store.Begin(ctx, budi, sha, int64(len(data)), storage.KindImage); err != nil || !status.Complete || status.Received != 1000 {
		t.Fatalf("Begin complete = %+v, %v", status, err)
	}
	if status, err := store.Write(ctx, budi, sha, 0, data); err != nil || !status.Complete {
		t.Fatalf("Write complete = %+v, %v", status, err)
	}

	file, err := store.Open(budi, sha)
	if err != nil {
		t.Fatal(err)
	}
	stored, _ := io.ReadAll(file)
	file.Close()
	if !bytes.Equal(stored, data) {
		t.Fatal("stored file differs")
	}
	if _, err := store.Open(budi+1, sha); !errors.Is(err, os.ErrNotExist) {
		t.Fatalf("Open other account = %v", err)
	}
	if used, err := store.Usage(ctx, budi); err != nil || used != 1000 {
		t.Fatalf("Usage = %d, %v", used, err)
	}
}

func TestUploadsAreChecked(t *testing.T) {
	ctx := context.Background()
	store, pool, _ := setup(t)
	budi := account(t, pool, "budi@gereja.org")
	data := jpeg(100)
	sha := shaOf(data)

	_, err := store.Begin(ctx, budi, "bukan-sha", 100, storage.KindImage)
	failure(t, err, 422, "validation_failed")
	_, err = store.Begin(ctx, budi, sha, 100, "audio")
	failure(t, err, 422, "validation_failed")
	_, err = store.Begin(ctx, budi, sha, 40<<20+1, storage.KindImage)
	failure(t, err, 413, "file_too_large")
	_, err = store.Begin(ctx, budi, sha, 500<<20+1, storage.KindVideo)
	failure(t, err, 413, "file_too_large")
	_, err = store.Write(ctx, budi, sha, 0, data)
	failure(t, err, 404, "blob_not_found")

	// The first chunk must look like what was announced.
	if _, err := store.Begin(ctx, budi, sha, 100, storage.KindVideo); err != nil {
		t.Fatal(err)
	}
	_, err = store.Write(ctx, budi, sha, 0, data)
	failure(t, err, 422, "validation_failed")

	// Announcing it as a picture starts again.
	if status, err := store.Begin(ctx, budi, sha, 100, storage.KindImage); err != nil || status.Received != 0 {
		t.Fatalf("Begin image = %+v, %v", status, err)
	}

	// Content that does not match its SHA-256 is thrown away.
	other := jpeg(100)
	other[50] = 7
	if status, err := store.Write(ctx, budi, sha, 0, other[:60]); err != nil || status.Received != 60 {
		t.Fatalf("Write = %+v, %v", status, err)
	}
	_, err = store.Write(ctx, budi, sha, 60, other[60:])
	var e *storage.Error
	if !errors.As(err, &e) || e.Code != "validation_failed" || e.Field != "sha256" {
		t.Fatalf("mismatch = %v", err)
	}
	if status, err := store.Begin(ctx, budi, sha, 100, storage.KindImage); err != nil || status.Received != 0 {
		t.Fatalf("after mismatch = %+v, %v", status, err)
	}

	videos := map[string][]byte{
		"mp4": append([]byte{0, 0, 0, 0x20}, []byte("ftypisom00000000")...),
		"mov": append([]byte{0, 0, 0, 0x08}, []byte("wide000000000000")...),
		"wmv": {0x30, 0x26, 0xB2, 0x75, 0x8E, 0x66, 0xCF, 0x11, 0xA6, 0xD9, 0, 0xAA, 0, 0x62, 0xCE, 0x6C},
		"mpg": {0, 0, 1, 0xBA, 0x44, 0, 4, 0, 4, 1, 1, 0x89, 0xC3, 0xF8, 0, 0},
		"avi": []byte("RIFF\x10\x00\x00\x00AVI LIST"),
	}
	for name, start := range videos {
		video := append(bytes.Clone(start), bytes.Repeat([]byte{1}, 50)...)
		sha := shaOf(video)
		if _, err := store.Begin(ctx, budi, sha, int64(len(video)), storage.KindVideo); err != nil {
			t.Fatal(err)
		}
		if status, err := store.Write(ctx, budi, sha, 0, video); err != nil || !status.Complete {
			t.Errorf("%s: %+v, %v", name, status, err)
		}
	}
}

func TestQuotaAndDiskSpace(t *testing.T) {
	ctx := context.Background()
	store, pool, _ := setup(t)
	budi := account(t, pool, "budi@gereja.org")
	ani := account(t, pool, "ani@gereja.org")
	store.Quota = 250

	first := jpeg(200)
	if _, err := store.Begin(ctx, budi, shaOf(first), 200, storage.KindImage); err != nil {
		t.Fatal(err)
	}
	// An unfinished upload counts, so a second one does not fit.
	_, err := store.Begin(ctx, budi, shaOf(jpeg(100)), 100, storage.KindImage)
	failure(t, err, 422, "storage_full")
	// Asking again about the same file does not count it twice.
	if _, err := store.Begin(ctx, budi, shaOf(first), 200, storage.KindImage); err != nil {
		t.Fatal(err)
	}
	// Other accounts have their own quota.
	if _, err := store.Begin(ctx, ani, shaOf(jpeg(100)), 100, storage.KindImage); err != nil {
		t.Fatal(err)
	}

	store.FreeSpace = func(string) (int64, error) { return store.MinimumFree + 50, nil }
	_, err = store.Begin(ctx, ani, shaOf(jpeg(120)), 120, storage.KindImage)
	failure(t, err, 507, "server_full")

	if got := storage.Bytes(10 << 30); got != "10 GB" {
		t.Errorf("Bytes = %q", got)
	}
	if got := storage.Bytes(1536 << 20); got != "1,5 GB" {
		t.Errorf("Bytes = %q", got)
	}
}

func TestCollectRemovesUnusedFiles(t *testing.T) {
	ctx := context.Background()
	store, pool, dir := setup(t)
	budi := account(t, pool, "budi@gereja.org")
	profile := "0190d2a0-0000-7000-8000-000000000100"
	_, err := pool.Exec(ctx, `INSERT INTO profiles (id, name, name_updated_at, created_at) VALUES ($1::uuid, 'Ibadah', 1, 1)`, profile)
	if err != nil {
		t.Fatal(err)
	}

	upload := func(size int) string {
		data := jpeg(size)
		sha := shaOf(data)
		if _, err := store.Begin(ctx, budi, sha, int64(size), storage.KindImage); err != nil {
			t.Fatal(err)
		}
		if _, err := store.Write(ctx, budi, sha, 0, data); err != nil {
			t.Fatal(err)
		}
		return sha
	}
	used, unused, recent, deletedLately, deletedLong := upload(100), upload(101), upload(102), upload(103), upload(104)
	unfinished := shaOf(jpeg(105))
	if _, err := store.Begin(ctx, budi, unfinished, 105, storage.KindImage); err != nil {
		t.Fatal(err)
	}
	if _, err := store.Write(ctx, budi, unfinished, 0, jpeg(105)[:50]); err != nil {
		t.Fatal(err)
	}

	background := func(name, sha string, deleted bool, changedDaysAgo int) {
		var deletedAt *int64
		if deleted {
			one := int64(1)
			deletedAt = &one
		}
		_, err := pool.Exec(ctx, `
			INSERT INTO backgrounds (profile_id, name_key, name, sha256, size, blob_account, created_at, updated_at, deleted_at, revision, changed_at)
			VALUES ($1::uuid, lower($2), $2, $3, 1, $4, 1, 1, $5, 1, now() - make_interval(days => $6))`,
			profile, name, sha, budi, deletedAt, changedDaysAgo)
		if err != nil {
			t.Fatal(err)
		}
	}
	background("Dipakai.jpg", used, false, 90)
	background("Baru dihapus.jpg", deletedLately, true, 10)
	background("Lama dihapus.jpg", deletedLong, true, 40)

	// Everything except the recent upload was last used three days ago.
	_, err = pool.Exec(ctx, `UPDATE blobs SET used_at = now() - interval '3 days' WHERE sha256 <> $1`, recent)
	if err != nil {
		t.Fatal(err)
	}

	removed, freed, err := store.Collect(ctx)
	if err != nil || removed != 3 || freed != 101+104+105 {
		t.Fatalf("Collect = %d, %d, %v", removed, freed, err)
	}
	for sha, want := range map[string]bool{used: true, unused: false, recent: true, deletedLately: true, deletedLong: false} {
		file, err := store.Open(budi, sha)
		if (err == nil) != want {
			t.Errorf("%s kept = %v, want %v", sha[:8], err == nil, want)
		}
		if file != nil {
			file.Close()
		}
	}
	if _, err := os.Stat(filepath.Join(dir, "uploads", strconv.FormatInt(budi, 10), unfinished+".part")); !errors.Is(err, os.ErrNotExist) {
		t.Fatalf("unfinished upload kept: %v", err)
	}
	if _, err := store.Write(ctx, budi, unfinished, 50, jpeg(105)[50:]); err == nil {
		t.Fatal("resumed a collected upload")
	}

	// Files of deleted backgrounds no longer count toward the quota.
	if used, err := store.Usage(ctx, budi); err != nil || used != 100+102 {
		t.Fatalf("Usage = %d, %v", used, err)
	}
}
