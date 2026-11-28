package library_test

import (
	"context"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"strings"
	"testing"

	"github.com/jackc/pgx/v5/pgxpool"

	"github.com/jefthah/lentera/server/internal/library"
)

func ref(name string) library.Ref { return library.Ref{Set: true, Value: &name} }

func refName(r library.Ref) string {
	if r.Value == nil {
		return "<kosong>"
	}
	return *r.Value
}

func shaOf(text string) string {
	sum := sha256.Sum256([]byte(text))
	return hex.EncodeToString(sum[:])
}

// uploaded records a complete upload, as package storage does when the last chunk arrives.
func uploaded(t *testing.T, pool *pgxpool.Pool, accountID int64, sha string, size int64) {
	t.Helper()
	_, err := pool.Exec(context.Background(), `
		INSERT INTO blobs (account_id, sha256, size, kind, complete_at) VALUES ($1, $2, $3, 'image', now())`, accountID, sha, size)
	if err != nil {
		t.Fatal(err)
	}
}

func picture(name, sha string, size, created, updated int64) library.Background {
	return library.Background{Name: name, SHA256: sha, Size: size, CreatedAt: created, UpdatedAt: updated}
}

func TestBackgroundReferencesFollowItemsAndSettings(t *testing.T) {
	store, pool := setup(t)
	budi := account(t, pool, "budi@gereja.org")
	createProfile(t, store, budi, uid(100), "Ibadah Umum")

	withPicture := song(1, "Satu", ms(-100))
	withPicture.Background = ref("Salib senja.jpg")
	plain := song(2, "Dua", ms(-100))
	plain.Background = library.Ref{Set: true}
	a := sync(t, store, budi, uid(100), library.SyncRequest{
		Items:    []library.Item{withPicture, plain},
		Settings: &library.Settings{Background: 2, BackgroundImage: ref("Natal.mp4"), UpdatedAt: ms(-100)},
	})
	if a.Accepted != 3 || len(a.Backgrounds) != 0 || a.Backgrounds == nil {
		t.Fatalf("push = %+v", a)
	}

	b := sync(t, store, budi, uid(100), library.SyncRequest{})
	if refName(b.Items[0].Background) != "Salib senja.jpg" || b.Items[1].Background.Value != nil {
		t.Fatalf("pull items = %+v", b.Items)
	}
	if b.Settings == nil || refName(b.Settings.BackgroundImage) != "Natal.mp4" || b.Settings.Background != 2 {
		t.Fatalf("pull settings = %+v", b.Settings)
	}

	// An app before 0.9 edits the lyrics and the color: it knows nothing of backgrounds, so the
	// server keeps them.
	older := song(1, "Satu (baru)", ms(-50))
	sync(t, store, budi, uid(100), library.SyncRequest{
		Cursor:   b.Cursor,
		Items:    []library.Item{older},
		Settings: &library.Settings{Background: 5, UpdatedAt: ms(-50)},
	})
	b = sync(t, store, budi, uid(100), library.SyncRequest{Cursor: b.Cursor})
	if len(b.Items) != 1 || b.Items[0].Title != "Satu (baru)" || refName(b.Items[0].Background) != "Salib senja.jpg" {
		t.Fatalf("after older app = %+v", b.Items)
	}
	if b.Settings == nil || b.Settings.Background != 5 || refName(b.Settings.BackgroundImage) != "Natal.mp4" {
		t.Fatalf("settings after older app = %+v", b.Settings)
	}

	// An older losing push from such an app does not bring back the server's background as a
	// difference; a losing push from a newer app with another background does.
	stale := song(1, "Satu (baru)", ms(-60))
	if r := sync(t, store, budi, uid(100), library.SyncRequest{Cursor: b.Cursor, Items: []library.Item{stale}}); len(r.Items) != 1 {
		// The times differ, so the device still learns the newer version.
		t.Fatalf("stale older push = %+v", r)
	}
	stale.UpdatedAt = ms(-50)
	if r := sync(t, store, budi, uid(100), library.SyncRequest{Cursor: b.Cursor, Items: []library.Item{stale}}); len(r.Items) != 0 {
		t.Fatalf("same version from older app = %+v", r.Items)
	}
	stale.Background = ref("Lain.jpg")
	if r := sync(t, store, budi, uid(100), library.SyncRequest{Cursor: b.Cursor, Items: []library.Item{stale}}); len(r.Items) != 1 || refName(r.Items[0].Background) != "Salib senja.jpg" {
		t.Fatalf("losing push with another background = %+v", r.Items)
	}

	// A newer app removes the background.
	cleared := song(1, "Satu (baru)", ms(-10))
	cleared.Background = library.Ref{Set: true}
	sync(t, store, budi, uid(100), library.SyncRequest{Cursor: b.Cursor, Items: []library.Item{cleared}})
	b = sync(t, store, budi, uid(100), library.SyncRequest{Cursor: b.Cursor})
	if len(b.Items) != 1 || b.Items[0].Background.Value != nil {
		t.Fatalf("cleared = %+v", b.Items)
	}

	bad := song(3, "Tiga", ms(-10))
	bad.Background = ref("../rahasia.jpg")
	_, err := store.Sync(context.Background(), budi, uid(100), library.SyncRequest{Items: []library.Item{bad}})
	failure(t, err, "validation_failed")
	_, err = store.Sync(context.Background(), budi, uid(100), library.SyncRequest{Settings: &library.Settings{BackgroundImage: ref("gambar.png"), UpdatedAt: ms(0)}})
	failure(t, err, "validation_failed")
}

func TestBackgroundRefJSON(t *testing.T) {
	var request library.SyncRequest
	err := json.Unmarshal([]byte(`{"items":[{"id":"a"},{"id":"b","background":null},{"id":"c","background":"Salib.jpg"}],
		"settings":{"background":1,"updated_at":5}}`), &request)
	if err != nil {
		t.Fatal(err)
	}
	items := request.Items
	if items[0].Background.Set || !items[1].Background.Set || items[1].Background.Value != nil || refName(items[2].Background) != "Salib.jpg" {
		t.Fatalf("items = %+v", items)
	}
	if request.Settings.BackgroundImage.Set {
		t.Fatalf("settings = %+v", request.Settings)
	}

	out, err := json.Marshal(library.Item{ID: "a"})
	if err != nil || !strings.Contains(string(out), `"background":null`) {
		t.Fatalf("marshal = %s, %v", out, err)
	}
	out, _ = json.Marshal(library.Settings{BackgroundImage: ref("Natal.mp4")})
	if !strings.Contains(string(out), `"background_image":"Natal.mp4"`) {
		t.Fatalf("marshal settings = %s", out)
	}
}

func TestGalleryBackgroundsNeedTheirFileAndTravel(t *testing.T) {
	ctx := context.Background()
	store, pool := setup(t)
	budi := account(t, pool, "budi@gereja.org")
	ani := account(t, pool, "ani@gereja.org")
	createProfile(t, store, budi, uid(100), "Ibadah Umum")
	salib := shaOf("salib")

	// Registering a background before its file is uploaded fails, and takes the whole request
	// back with it.
	_, err := store.Sync(ctx, budi, uid(100), library.SyncRequest{
		Items:       []library.Item{song(1, "Satu", ms(-100))},
		Backgrounds: []library.Background{picture("Salib.jpg", salib, 5, ms(-100), ms(-100))},
	})
	failure(t, err, "blob_missing")
	if r := sync(t, store, budi, uid(100), library.SyncRequest{}); len(r.Items) != 0 {
		t.Fatalf("rolled back = %+v", r.Items)
	}

	// Ani's upload does not count for Budi, and the size must match.
	uploaded(t, pool, ani, salib, 5)
	_, err = store.Sync(ctx, budi, uid(100), library.SyncRequest{Backgrounds: []library.Background{picture("Salib.jpg", salib, 5, ms(-100), ms(-100))}})
	failure(t, err, "blob_missing")
	uploaded(t, pool, budi, salib, 5)
	_, err = store.Sync(ctx, budi, uid(100), library.SyncRequest{Backgrounds: []library.Background{picture("Salib.jpg", salib, 6, ms(-100), ms(-100))}})
	failure(t, err, "blob_missing")

	a := sync(t, store, budi, uid(100), library.SyncRequest{Backgrounds: []library.Background{picture("Salib.jpg", strings.ToUpper(salib), 5, ms(-100), ms(-100))}})
	if a.Accepted != 1 || len(a.Backgrounds) != 0 {
		t.Fatalf("register = %+v", a)
	}

	b := sync(t, store, budi, uid(100), library.SyncRequest{})
	if len(b.Backgrounds) != 1 || b.Backgrounds[0] != picture("Salib.jpg", salib, 5, ms(-100), ms(-100)) {
		t.Fatalf("pull = %+v", b.Backgrounds)
	}

	// Members may download it; others may not.
	if owner, err := store.BackgroundFile(ctx, budi, uid(100), salib); err != nil || owner != budi {
		t.Fatalf("BackgroundFile = %d, %v", owner, err)
	}
	_, err = store.BackgroundFile(ctx, ani, uid(100), salib)
	failure(t, err, "background_not_found")
	member(t, pool, uid(100), ani, library.RoleViewer)
	if owner, err := store.BackgroundFile(ctx, ani, uid(100), salib); err != nil || owner != budi {
		t.Fatalf("BackgroundFile(viewer) = %d, %v", owner, err)
	}

	// The same background with another file: the newer one wins, and needs its upload.
	baru := shaOf("salib baru")
	uploaded(t, pool, budi, baru, 10)
	a = sync(t, store, budi, uid(100), library.SyncRequest{Cursor: a.Cursor, Backgrounds: []library.Background{picture("Salib.jpg", baru, 10, ms(-100), ms(-50))}})
	if a.Accepted != 1 {
		t.Fatalf("edit = %+v", a)
	}
	// A device with the older version learns the newer one.
	r := sync(t, store, budi, uid(100), library.SyncRequest{Cursor: a.Cursor, Backgrounds: []library.Background{picture("Salib.jpg", salib, 5, ms(-100), ms(-80))}})
	if r.Accepted != 0 || len(r.Backgrounds) != 1 || r.Backgrounds[0].SHA256 != baru {
		t.Fatalf("older edit = %+v", r)
	}

	// Deleting keeps the last file on the server and tells the device which one that is.
	deleted := ms(-20)
	tombstone := picture("Salib.jpg", salib, 5, ms(-100), deleted)
	tombstone.DeletedAt = &deleted
	a = sync(t, store, budi, uid(100), library.SyncRequest{Cursor: a.Cursor, Backgrounds: []library.Background{tombstone}})
	if a.Accepted != 1 || len(a.Backgrounds) != 1 || a.Backgrounds[0].SHA256 != baru || a.Backgrounds[0].DeletedAt == nil {
		t.Fatalf("delete = %+v", a)
	}
	_, err = store.BackgroundFile(ctx, budi, uid(100), baru)
	failure(t, err, "background_not_found")
	b = sync(t, store, budi, uid(100), library.SyncRequest{Cursor: b.Cursor})
	if len(b.Backgrounds) != 1 || b.Backgrounds[0].DeletedAt == nil {
		t.Fatalf("pull delete = %+v", b.Backgrounds)
	}

	// Viewers may not change the gallery.
	_, err = store.Sync(ctx, ani, uid(100), library.SyncRequest{Backgrounds: []library.Background{picture("Lain.jpg", salib, 5, ms(0), ms(0))}})
	failure(t, err, "read_only")
}

func TestBackgroundsWithTheSameName(t *testing.T) {
	ctx := context.Background()
	store, pool := setup(t)
	budi := account(t, pool, "budi@gereja.org")
	createProfile(t, store, budi, uid(100), "Ibadah Umum")
	x, y := shaOf("x"), shaOf("y")
	uploaded(t, pool, budi, x, 5)
	uploaded(t, pool, budi, y, 7)

	// Laptop A adds Natal.jpg.
	a := sync(t, store, budi, uid(100), library.SyncRequest{Backgrounds: []library.Background{picture("Natal.jpg", x, 5, ms(-100), ms(-100))}})

	// PC B added another picture with the same name (in another letter case) without knowing.
	_, err := store.Sync(ctx, budi, uid(100), library.SyncRequest{Backgrounds: []library.Background{picture("natal.jpg", y, 7, ms(-90), ms(-90))}})
	failure(t, err, "background_name_taken")

	// The same file under the same name is the same background: B takes A's.
	r := sync(t, store, budi, uid(100), library.SyncRequest{Backgrounds: []library.Background{picture("Natal.jpg", x, 5, ms(-90), ms(-90))}})
	if r.Accepted != 0 || len(r.Backgrounds) != 1 || r.Backgrounds[0].CreatedAt != ms(-100) {
		t.Fatalf("same file = %+v", r)
	}

	// B deleting its own earlier Natal.jpg does not delete A's.
	deleted := ms(-80)
	old := picture("Natal.jpg", y, 7, ms(-300), deleted)
	old.DeletedAt = &deleted
	r = sync(t, store, budi, uid(100), library.SyncRequest{Backgrounds: []library.Background{old}})
	if r.Accepted != 0 || len(r.Backgrounds) != 1 || r.Backgrounds[0].DeletedAt != nil {
		t.Fatalf("delete of another background = %+v", r)
	}

	// Once A's is deleted, B's may take the name.
	gone := picture("Natal.jpg", x, 5, ms(-100), ms(-70))
	gone.DeletedAt = &gone.UpdatedAt
	sync(t, store, budi, uid(100), library.SyncRequest{Cursor: a.Cursor, Backgrounds: []library.Background{gone}})
	r = sync(t, store, budi, uid(100), library.SyncRequest{Backgrounds: []library.Background{picture("natal.jpg", y, 7, ms(-90), ms(-90))}})
	if r.Accepted != 1 {
		t.Fatalf("replace deleted = %+v", r)
	}
	a = sync(t, store, budi, uid(100), library.SyncRequest{Cursor: a.Cursor})
	if len(a.Backgrounds) != 1 || a.Backgrounds[0].Name != "natal.jpg" || a.Backgrounds[0].SHA256 != y || a.Backgrounds[0].DeletedAt != nil {
		t.Fatalf("A pull = %+v", a.Backgrounds)
	}
}

func TestInvalidBackgroundsAreRejected(t *testing.T) {
	ctx := context.Background()
	store, pool := setup(t)
	budi := account(t, pool, "budi@gereja.org")
	createProfile(t, store, budi, uid(100), "Ibadah Umum")
	x := shaOf("x")

	cases := []library.Background{
		picture("Natal.png", x, 5, ms(0), ms(0)),
		picture("Natal.JPG", x, 5, ms(0), ms(0)),
		picture(".jpg", x, 5, ms(0), ms(0)),
		picture("a/b.jpg", x, 5, ms(0), ms(0)),
		picture(" .jpg", x, 5, ms(0), ms(0)),
		picture(strings.Repeat("a", 69)+".jpg", x, 5, ms(0), ms(0)),
		picture("Natal.jpg", "abc", 5, ms(0), ms(0)),
		picture("Natal.jpg", x, 0, ms(0), ms(0)),
		picture("Natal.jpg", x, library.ImageMaxBytes+1, ms(0), ms(0)),
		picture("Natal.mp4", x, library.VideoMaxBytes+1, ms(0), ms(0)),
		picture("Natal.jpg", x, 5, 0, ms(0)),
	}
	for _, background := range cases {
		_, err := store.Sync(ctx, budi, uid(100), library.SyncRequest{Backgrounds: []library.Background{background}})
		failure(t, err, "validation_failed")
	}

	twice := []library.Background{picture("Natal.jpg", x, 5, ms(0), ms(0)), picture("NATAL.jpg", x, 5, ms(0), ms(0))}
	_, err := store.Sync(ctx, budi, uid(100), library.SyncRequest{Backgrounds: twice})
	failure(t, err, "validation_failed")

	many := make([]library.Background, library.BackgroundPushMax+1)
	_, err = store.Sync(ctx, budi, uid(100), library.SyncRequest{Backgrounds: many})
	failure(t, err, "validation_failed")

	for _, name := range []string{"Salib senja.jpg", "Natal (2).mp4", "Ibadah 1.1.mov", "Kidung ✓.mpeg", strings.Repeat("a", 68) + ".avi"} {
		if !library.ValidBackgroundName(name) {
			t.Errorf("ValidBackgroundName(%q) = false", name)
		}
	}
}
