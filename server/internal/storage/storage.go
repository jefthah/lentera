// Package storage keeps the background pictures and videos that apps upload, as files on the
// server's disk. A file belongs to the account that uploaded it and is identified by the SHA-256
// of its content, so the same picture in several profiles of one account is stored once.
//
// Apps upload in chunks that can be resumed: Begin announces the file, Write appends one chunk at
// the offset the server already has, and the last chunk is checked against the SHA-256 before the
// file is kept. Collect removes files that no background has used for a while. See docs/SINKRON.md.
package storage

import (
	"bytes"
	"context"
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"fmt"
	"hash/fnv"
	"io"
	"os"
	"path/filepath"
	"strconv"
	"sync"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgxpool"

	"github.com/jefthah/lentera/server/internal/library"
)

const (
	// ChunkMax is the largest chunk one upload request may carry.
	ChunkMax = 8 << 20
	// DefaultQuota is how many bytes of backgrounds one account may keep.
	DefaultQuota = 10 << 30
	// DefaultMinimumFree is how much disk space must stay free after an upload.
	DefaultMinimumFree = 20 << 30
	// keepUnused is how long an uploaded file stays without a background that uses it, so an app
	// can still register it, and how long an unfinished upload can be resumed.
	keepUnused = 48 * time.Hour
	// keepDeleted is how long the file of a deleted background stays.
	keepDeleted = 30 * 24 * time.Hour
)

// Kinds of file.
const (
	KindImage = "image"
	KindVideo = "video"
)

// Error is a failure the app can show or act on. Message is in Indonesian, for people.
type Error struct {
	Status  int
	Code    string
	Message string
	Field   string
}

func (e *Error) Error() string { return e.Message }

// Status is how much of a file the server has.
type Status struct {
	Received int64 `json:"received"`
	Complete bool  `json:"complete"`
}

// Store keeps uploaded files under Dir: complete files in blobs/<account>/<sha256>, unfinished
// uploads in uploads/<account>/<sha256>.part. It is safe for concurrent use within one process.
type Store struct {
	pool *pgxpool.Pool
	dir  string
	// Quota is how many bytes of backgrounds one account may keep.
	Quota int64
	// MinimumFree is how much disk space must stay free after an upload.
	MinimumFree int64
	// FreeSpace reports the free bytes on the disk that holds Dir; -1 means unknown. Tests
	// replace it.
	FreeSpace func(dir string) (int64, error)

	locks [64]sync.Mutex
}

// New creates the store and its folders.
func New(pool *pgxpool.Pool, dir string) (*Store, error) {
	for _, sub := range []string{"blobs", "uploads"} {
		if err := os.MkdirAll(filepath.Join(dir, sub), 0o700); err != nil {
			return nil, fmt.Errorf("membuat folder penyimpanan latar: %w", err)
		}
	}

	return &Store{pool: pool, dir: dir, Quota: DefaultQuota, MinimumFree: DefaultMinimumFree, FreeSpace: freeSpace}, nil
}

// Begin announces a file the account is about to upload, or asks how much of it the server has.
func (s *Store) Begin(ctx context.Context, accountID int64, rawSHA string, size int64, kind string) (Status, error) {
	sha, ok := library.NormalizeSHA256(rawSHA)
	if !ok {
		return Status{}, invalid("sha256", "SHA-256 berkas tidak valid.")
	}
	limit := int64(0)
	switch kind {
	case KindImage:
		limit = library.ImageMaxBytes
	case KindVideo:
		limit = library.VideoMaxBytes
	default:
		return Status{}, invalid("kind", "Jenis berkas harus image atau video.")
	}
	if size <= 0 || size > limit {
		return Status{}, &Error{Status: 413, Code: "file_too_large", Field: "size",
			Message: fmt.Sprintf("Berkas latar paling besar %d MB.", limit>>20)}
	}

	lock := s.lock(accountID, sha)
	lock.Lock()
	defer lock.Unlock()

	var status Status
	var failure *Error
	err := pgx.BeginFunc(ctx, s.pool, func(tx pgx.Tx) error {
		// One upload at a time per account decides the quota.
		if _, err := tx.Exec(ctx, `SELECT 1 FROM accounts WHERE id = $1 FOR UPDATE`, accountID); err != nil {
			return err
		}
		var (
			known     int64
			knownKind string
			complete  bool
		)
		err := tx.QueryRow(ctx, `
			SELECT size, kind, complete_at IS NOT NULL FROM blobs WHERE account_id = $1 AND sha256 = $2`,
			accountID, sha).Scan(&known, &knownKind, &complete)
		switch {
		case err == nil && complete:
			status = Status{Received: known, Complete: true}
			_, err := tx.Exec(ctx, `UPDATE blobs SET used_at = now() WHERE account_id = $1 AND sha256 = $2`, accountID, sha)
			return err
		case err == nil && known == size && knownKind == kind:
			status = Status{Received: s.received(accountID, sha)}
			_, err := tx.Exec(ctx, `UPDATE blobs SET used_at = now() WHERE account_id = $1 AND sha256 = $2`, accountID, sha)
			return err
		case err == nil:
			// The app announced another size or kind before; start again.
			if err := removeFile(s.partPath(accountID, sha)); err != nil {
				return err
			}
			if failure, err = s.checkSpace(ctx, tx, accountID, sha, size); failure != nil || err != nil {
				return err
			}
			_, err := tx.Exec(ctx, `
				UPDATE blobs SET size = $3, kind = $4, used_at = now() WHERE account_id = $1 AND sha256 = $2`,
				accountID, sha, size, kind)
			return err
		case !errors.Is(err, pgx.ErrNoRows):
			return err
		}

		if failure, err = s.checkSpace(ctx, tx, accountID, sha, size); failure != nil || err != nil {
			return err
		}
		if err := removeFile(s.partPath(accountID, sha)); err != nil {
			return err
		}
		_, err = tx.Exec(ctx, `INSERT INTO blobs (account_id, sha256, size, kind) VALUES ($1, $2, $3, $4)`, accountID, sha, size, kind)
		return err
	})
	if err != nil {
		return Status{}, fmt.Errorf("menyiapkan unggahan latar: %w", err)
	}
	if failure != nil {
		return Status{}, failure
	}

	return status, nil
}

// checkSpace makes sure the account's quota and the disk have room for size more bytes.
func (s *Store) checkSpace(ctx context.Context, tx pgx.Tx, accountID int64, sha string, size int64) (*Error, error) {
	used, err := usage(ctx, tx, accountID, sha)
	if err != nil {
		return nil, err
	}
	if used+size > s.Quota {
		return &Error{Status: 422, Code: "storage_full",
			Message: fmt.Sprintf("Ruang latar akun ini sudah penuh (%s dari %s). Hapus latar yang tidak dipakai lagi.", Bytes(used), Bytes(s.Quota))}, nil
	}
	free, err := s.FreeSpace(s.dir)
	if err != nil {
		return nil, fmt.Errorf("membaca ruang disk: %w", err)
	}
	if free >= 0 && free-size < s.MinimumFree {
		return &Error{Status: 507, Code: "server_full",
			Message: "Ruang penyimpanan server Lentera hampir habis. Latar belum bisa diunggah; coba lagi nanti."}, nil
	}

	return nil, nil
}

// usage is how many bytes the account keeps, without the file sha: files in use by a background,
// unfinished uploads, and files uploaded or used lately. Files of deleted backgrounds stay on disk
// for a while but no longer count.
func usage(ctx context.Context, tx pgx.Tx, accountID int64, except string) (int64, error) {
	var used int64
	err := tx.QueryRow(ctx, `
		SELECT coalesce(sum(b.size), 0)::bigint FROM blobs b
		WHERE b.account_id = $1 AND b.sha256 <> $2 AND (
		    b.complete_at IS NULL OR b.used_at > now() - make_interval(secs => $3) OR EXISTS (
		        SELECT 1 FROM backgrounds g JOIN profiles p ON p.id = g.profile_id
		        WHERE g.blob_account = b.account_id AND g.sha256 = b.sha256
		          AND g.deleted_at IS NULL AND p.deleted_at IS NULL))`,
		accountID, except, keepUnused.Seconds()).Scan(&used)

	return used, err
}

// Usage reports how many bytes of backgrounds the account keeps.
func (s *Store) Usage(ctx context.Context, accountID int64) (int64, error) {
	var used int64
	err := pgx.BeginFunc(ctx, s.pool, func(tx pgx.Tx) error {
		var err error
		used, err = usage(ctx, tx, accountID, "")
		return err
	})
	if err != nil {
		return 0, fmt.Errorf("menghitung ruang latar: %w", err)
	}

	return used, nil
}

// Write appends one chunk at offset, which must be what the server already has. The first chunk
// must look like a JPEG picture or a supported video. When the last chunk arrives the file is
// checked against its SHA-256 and kept.
func (s *Store) Write(ctx context.Context, accountID int64, rawSHA string, offset int64, chunk []byte) (Status, error) {
	sha, ok := library.NormalizeSHA256(rawSHA)
	if !ok {
		return Status{}, &Error{Status: 404, Code: "blob_not_found", Message: "Unggahan latar ini belum dimulai."}
	}
	if len(chunk) > ChunkMax {
		return Status{}, &Error{Status: 413, Code: "request_too_large", Message: "Potongan unggahan terlalu besar."}
	}

	lock := s.lock(accountID, sha)
	lock.Lock()
	defer lock.Unlock()

	var (
		size     int64
		kind     string
		complete bool
	)
	err := s.pool.QueryRow(ctx, `
		UPDATE blobs SET used_at = now() WHERE account_id = $1 AND sha256 = $2
		RETURNING size, kind, complete_at IS NOT NULL`, accountID, sha).Scan(&size, &kind, &complete)
	if errors.Is(err, pgx.ErrNoRows) {
		return Status{}, &Error{Status: 404, Code: "blob_not_found", Message: "Unggahan latar ini belum dimulai."}
	}
	if err != nil {
		return Status{}, fmt.Errorf("membaca unggahan latar: %w", err)
	}
	if complete {
		return Status{Received: size, Complete: true}, nil
	}

	received := s.received(accountID, sha)
	if offset != received {
		return Status{}, &Error{Status: 409, Code: "offset_mismatch", Field: "offset",
			Message: fmt.Sprintf("Server sudah menerima %d byte, bukan %d. Lanjutkan dari situ.", received, offset)}
	}
	if offset+int64(len(chunk)) > size {
		return Status{}, invalid("offset", "Potongan melewati ukuran berkas.")
	}
	if offset == 0 && !looksLike(kind, chunk, size) {
		return Status{}, invalid("kind", "Berkas ini bukan gambar JPEG atau video yang didukung.")
	}

	part := s.partPath(accountID, sha)
	if err := appendChunk(part, chunk, offset+int64(len(chunk)) == size); err != nil {
		return Status{}, fmt.Errorf("menyimpan potongan latar: %w", err)
	}
	received += int64(len(chunk))
	if received < size {
		return Status{Received: received}, nil
	}

	sum, err := fileSHA256(part)
	if err != nil {
		return Status{}, fmt.Errorf("memeriksa berkas latar: %w", err)
	}
	if sum != sha {
		if err := removeFile(part); err != nil {
			return Status{}, err
		}
		return Status{}, invalid("sha256", "Isi berkas tidak cocok dengan SHA-256-nya. Unggah ulang dari awal.")
	}
	final := s.blobPath(accountID, sha)
	if err := os.MkdirAll(filepath.Dir(final), 0o700); err != nil {
		return Status{}, fmt.Errorf("menyimpan berkas latar: %w", err)
	}
	if err := os.Rename(part, final); err != nil {
		return Status{}, fmt.Errorf("menyimpan berkas latar: %w", err)
	}
	tag, err := s.pool.Exec(ctx, `
		UPDATE blobs SET complete_at = now(), used_at = now() WHERE account_id = $1 AND sha256 = $2`, accountID, sha)
	if err != nil {
		return Status{}, fmt.Errorf("menyimpan berkas latar: %w", err)
	}
	if tag.RowsAffected() == 0 {
		// Collect removed the unfinished upload meanwhile.
		_ = removeFile(final)
		return Status{}, &Error{Status: 404, Code: "blob_not_found", Message: "Unggahan latar ini sudah kedaluwarsa. Mulai lagi."}
	}

	return Status{Received: size, Complete: true}, nil
}

// Open opens a complete file of the account.
func (s *Store) Open(accountID int64, rawSHA string) (*os.File, error) {
	sha, ok := library.NormalizeSHA256(rawSHA)
	if !ok {
		return nil, os.ErrNotExist
	}

	return os.Open(s.blobPath(accountID, sha))
}

// Collect removes unfinished uploads and files that no background uses, once they have been left
// alone for two days, and the files of backgrounds deleted more than 30 days ago. It returns how
// many files it removed and how many bytes they had.
func (s *Store) Collect(ctx context.Context) (int, int64, error) {
	rows, err := s.pool.Query(ctx, `
		DELETE FROM blobs b
		WHERE b.used_at < now() - make_interval(secs => $1) AND (b.complete_at IS NULL OR NOT EXISTS (
		    SELECT 1 FROM backgrounds g JOIN profiles p ON p.id = g.profile_id
		    WHERE g.blob_account = b.account_id AND g.sha256 = b.sha256
		      AND (g.deleted_at IS NULL OR g.changed_at > now() - make_interval(secs => $2))
		      AND (p.deleted_at IS NULL OR p.deleted_at > now() - make_interval(secs => $2))))
		RETURNING account_id, sha256, size`, keepUnused.Seconds(), keepDeleted.Seconds())
	if err != nil {
		return 0, 0, fmt.Errorf("membersihkan berkas latar: %w", err)
	}
	type removed struct {
		account int64
		sha     string
		size    int64
	}
	list, err := pgx.CollectRows(rows, func(row pgx.CollectableRow) (removed, error) {
		var r removed
		err := row.Scan(&r.account, &r.sha, &r.size)
		return r, err
	})
	if err != nil {
		return 0, 0, fmt.Errorf("membersihkan berkas latar: %w", err)
	}

	var (
		freed  int64
		failed error
	)
	for _, r := range list {
		lock := s.lock(r.account, r.sha)
		lock.Lock()
		failed = errors.Join(failed, removeFile(s.blobPath(r.account, r.sha)), removeFile(s.partPath(r.account, r.sha)))
		lock.Unlock()
		freed += r.size
	}

	return len(list), freed, failed
}

func (s *Store) lock(accountID int64, sha string) *sync.Mutex {
	h := fnv.New32a()
	_, _ = h.Write([]byte(strconv.FormatInt(accountID, 10) + "/" + sha))
	return &s.locks[h.Sum32()%uint32(len(s.locks))]
}

func (s *Store) blobPath(accountID int64, sha string) string {
	return filepath.Join(s.dir, "blobs", strconv.FormatInt(accountID, 10), sha)
}

func (s *Store) partPath(accountID int64, sha string) string {
	return filepath.Join(s.dir, "uploads", strconv.FormatInt(accountID, 10), sha+".part")
}

// received is the size of the unfinished upload on disk.
func (s *Store) received(accountID int64, sha string) int64 {
	info, err := os.Stat(s.partPath(accountID, sha))
	if err != nil {
		return 0
	}

	return info.Size()
}

func appendChunk(path string, chunk []byte, last bool) error {
	if err := os.MkdirAll(filepath.Dir(path), 0o700); err != nil {
		return err
	}
	file, err := os.OpenFile(path, os.O_CREATE|os.O_WRONLY|os.O_APPEND, 0o600)
	if err != nil {
		return err
	}
	_, err = file.Write(chunk)
	if err == nil && last {
		err = file.Sync()
	}

	return errors.Join(err, file.Close())
}

func fileSHA256(path string) (string, error) {
	file, err := os.Open(path)
	if err != nil {
		return "", err
	}
	defer file.Close()
	hash := sha256.New()
	if _, err := io.Copy(hash, file); err != nil {
		return "", err
	}

	return hex.EncodeToString(hash.Sum(nil)), nil
}

func removeFile(path string) error {
	if err := os.Remove(path); err != nil && !errors.Is(err, os.ErrNotExist) {
		return err
	}

	return nil
}

// looksLike checks the start of a file: JPEG for pictures; MP4, MOV, WMV, MPEG, or AVI for videos.
func looksLike(kind string, start []byte, size int64) bool {
	if int64(len(start)) < min(size, 16) {
		return false
	}
	if kind == KindImage {
		return bytes.HasPrefix(start, []byte{0xFF, 0xD8, 0xFF})
	}
	switch {
	case len(start) >= 8 && isAtom(start[4:8]):
		return true // MP4, M4V, MOV
	case bytes.HasPrefix(start, []byte{0x30, 0x26, 0xB2, 0x75, 0x8E, 0x66, 0xCF, 0x11}):
		return true // WMV (ASF)
	case bytes.HasPrefix(start, []byte{0x00, 0x00, 0x01, 0xBA}), bytes.HasPrefix(start, []byte{0x00, 0x00, 0x01, 0xB3}):
		return true // MPEG program or video stream
	case start[0] == 0x47 && (len(start) <= 188 || start[188] == 0x47):
		return true // MPEG transport stream
	case len(start) >= 12 && bytes.HasPrefix(start, []byte("RIFF")) && string(start[8:12]) == "AVI ":
		return true
	}

	return false
}

func isAtom(name []byte) bool {
	switch string(name) {
	case "ftyp", "moov", "mdat", "wide", "free", "skip", "pnot":
		return true
	}

	return false
}

func invalid(field, message string) *Error {
	return &Error{Status: 422, Code: "validation_failed", Field: field, Message: message}
}

// Bytes formats a size for people, such as "1,5 GB".
func Bytes(n int64) string {
	units := []string{"byte", "KB", "MB", "GB", "TB"}
	value := float64(n)
	unit := 0
	for value >= 1024 && unit < len(units)-1 {
		value /= 1024
		unit++
	}
	if unit == 0 {
		return fmt.Sprintf("%d byte", n)
	}
	text := strconv.FormatFloat(value, 'f', 1, 64)
	if text[len(text)-2:] == ".0" {
		text = text[:len(text)-2]
	}

	return string(bytes.ReplaceAll([]byte(text), []byte("."), []byte(","))) + " " + units[unit]
}
