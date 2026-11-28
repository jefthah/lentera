package httpapi_test

import (
	"bytes"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"net/http"
	"net/http/httptest"
	"testing"

	"github.com/jefthah/lentera/server/internal/httpapi"
	"github.com/jefthah/lentera/server/internal/storage"
	"github.com/jefthah/lentera/server/internal/testdb"
)

func signIn(t *testing.T, c *client, mailer *captureMailer, email string) {
	t.Helper()
	if status, body := c.do("POST", "/v1/auth/code", map[string]string{"email": email}); status != 200 {
		t.Fatalf("code = %d %v", status, body)
	}
	status, body := c.do("POST", "/v1/auth/verify", map[string]string{"email": email, "code": mailer.codes[email], "device": "Laptop"})
	if status != 200 {
		t.Fatalf("verify = %d %v", status, body)
	}
	c.token = body["token"].(string)
}

// raw sends a request with a raw body and returns the recorder.
func (c *client) raw(method, path string, body []byte, header map[string]string) *httptest.ResponseRecorder {
	c.t.Helper()
	request := httptest.NewRequest(method, path, bytes.NewReader(body))
	request.RemoteAddr = "203.0.113.9:5000"
	request.Header.Set("Authorization", "Bearer "+c.token)
	for name, value := range header {
		request.Header.Set(name, value)
	}
	recorder := httptest.NewRecorder()
	c.handler.ServeHTTP(recorder, request)
	return recorder
}

func TestBackgroundFilesOverHTTP(t *testing.T) {
	pool := testdb.New(t)
	files, err := storage.New(pool, t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	files.FreeSpace = func(string) (int64, error) { return 100 << 30, nil }
	mailer := &captureMailer{}
	api := httpapi.NewServer(pool, quietLogger(), httpapi.Settings{Mailer: mailer, Storage: files})
	handler := httpapi.NewHandler(api)
	budi := &client{t: t, handler: handler}
	signIn(t, budi, mailer, "budi@gereja.org")

	if status, _ := budi.do("PUT", "/v1/profiles/"+profile, map[string]any{"name": "Ibadah Umum", "created_at": 1_800_000_000_000, "updated_at": 1_800_000_000_000}); status != 201 {
		t.Fatalf("create profile = %d", status)
	}

	// A video a little over one chunk.
	video := bytes.Repeat([]byte{7}, storage.ChunkMax+1000)
	copy(video, append([]byte{0, 0, 0, 0x20}, []byte("ftypisom")...))
	sum := sha256.Sum256(video)
	sha := hex.EncodeToString(sum[:])

	status, body := budi.do("POST", "/v1/blobs", map[string]any{"sha256": sha, "size": len(video), "kind": "video"})
	if status != 200 || body["received"] != float64(0) || body["complete"] != false {
		t.Fatalf("begin = %d %v", status, body)
	}
	if r := budi.raw("PUT", "/v1/blobs/"+sha+"?offset=0", video, nil); r.Code != 413 {
		t.Fatalf("chunk too large = %d %s", r.Code, r.Body.String())
	}
	if r := budi.raw("PUT", "/v1/blobs/"+sha+"?offset=x", video[:10], nil); r.Code != 400 {
		t.Fatalf("bad offset = %d", r.Code)
	}
	r := budi.raw("PUT", "/v1/blobs/"+sha+"?offset=0", video[:storage.ChunkMax], nil)
	if r.Code != 200 || !bytes.Contains(r.Body.Bytes(), []byte(fmt.Sprintf(`"received":%d`, storage.ChunkMax))) {
		t.Fatalf("chunk 1 = %d %s", r.Code, r.Body.String())
	}
	if r := budi.raw("PUT", "/v1/blobs/"+sha+"?offset=0", video[:10], nil); r.Code != 409 || !bytes.Contains(r.Body.Bytes(), []byte("offset_mismatch")) {
		t.Fatalf("wrong offset = %d %s", r.Code, r.Body.String())
	}
	r = budi.raw("PUT", fmt.Sprintf("/v1/blobs/%s?offset=%d", sha, storage.ChunkMax), video[storage.ChunkMax:], nil)
	if r.Code != 200 || !bytes.Contains(r.Body.Bytes(), []byte(`"complete":true`)) {
		t.Fatalf("chunk 2 = %d %s", r.Code, r.Body.String())
	}

	// Not downloadable until a background in the profile uses it.
	if r := budi.raw("GET", "/v1/profiles/"+profile+"/backgrounds/"+sha, nil, nil); r.Code != 404 {
		t.Fatalf("download before register = %d", r.Code)
	}
	status, body = budi.do("POST", "/v1/profiles/"+profile+"/sync", map[string]any{
		"cursor": 0,
		"backgrounds": []map[string]any{{
			"name": "Natal.mp4", "sha256": sha, "size": len(video),
			"created_at": 1_700_000_000_000, "updated_at": 1_700_000_000_000, "deleted_at": nil,
		}},
		"settings": map[string]any{"background": 0, "background_image": "Natal.mp4", "updated_at": 1_700_000_000_000},
	})
	if status != 200 || body["accepted"] != float64(2) {
		t.Fatalf("register = %d %v", status, body)
	}

	// Another device pulls the gallery and downloads the video in parts.
	ani := &client{t: t, handler: handler, token: budi.token}
	status, body = ani.do("POST", "/v1/profiles/"+profile+"/sync", map[string]any{"cursor": 0})
	list, _ := body["backgrounds"].([]any)
	settings, _ := body["settings"].(map[string]any)
	if status != 200 || len(list) != 1 || list[0].(map[string]any)["sha256"] != sha || settings["background_image"] != "Natal.mp4" {
		t.Fatalf("pull = %d %v", status, body)
	}

	r = ani.raw("GET", "/v1/profiles/"+profile+"/backgrounds/"+sha, nil, map[string]string{"Range": "bytes=0-99"})
	if r.Code != http.StatusPartialContent || !bytes.Equal(r.Body.Bytes(), video[:100]) || r.Header().Get("Content-Type") != "application/octet-stream" {
		t.Fatalf("range = %d %q", r.Code, r.Header())
	}
	r = ani.raw("GET", "/v1/profiles/"+profile+"/backgrounds/"+sha, nil, nil)
	if r.Code != 200 || !bytes.Equal(r.Body.Bytes(), video) {
		t.Fatalf("full download = %d (%d bytes)", r.Code, r.Body.Len())
	}

	// Other accounts cannot download it.
	other := &client{t: t, handler: handler}
	signIn(t, other, mailer, "lain@gereja.org")
	if r := other.raw("GET", "/v1/profiles/"+profile+"/backgrounds/"+sha, nil, nil); r.Code != 404 {
		t.Fatalf("other account = %d", r.Code)
	}

	// Without storage the endpoints say so instead of failing.
	bare := &client{t: t, handler: httpapi.NewHandler(httpapi.NewServer(pool, quietLogger(), httpapi.Settings{Mailer: mailer})), token: budi.token}
	if status, body := bare.do("POST", "/v1/blobs", map[string]any{"sha256": sha, "size": 1, "kind": "image"}); status != 503 || errorCode(body) != "storage_unavailable" {
		t.Fatalf("no storage = %d %v", status, body)
	}

	var decoded struct {
		Error struct{ Code string } `json:"error"`
	}
	r = budi.raw("POST", "/v1/blobs", []byte(`{"sha256":"`+sha+`","size":1,"kind":"audio"}`), nil)
	if json.Unmarshal(r.Body.Bytes(), &decoded) != nil || r.Code != 422 || decoded.Error.Code != "validation_failed" {
		t.Fatalf("bad kind = %d %s", r.Code, r.Body.String())
	}
}
