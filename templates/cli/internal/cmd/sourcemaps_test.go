//go:build !browser

package cmd

import (
	"crypto/sha256"
	"encoding/hex"
	"io"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"testing"

	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/client"
	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/jsonx"
)

const testSourceMap = `{"version":3,"sources":["a.ts"],"names":[],"mappings":"AAAA"}`

func writeBuild(t *testing.T, script string) (string, string) {
	t.Helper()
	directory := t.TempDir()
	path := filepath.Join(directory, "main.js")
	if err := os.WriteFile(path, []byte(script), 0o644); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(path+".map", []byte(testSourceMap), 0o644); err != nil {
		t.Fatal(err)
	}

	return directory, path
}

func readMapDebugID(t *testing.T, path string) string {
	t.Helper()
	content, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	sourceMap := jsonx.NewObject()
	if err := sourceMap.UnmarshalJSON(content); err != nil {
		t.Fatal(err)
	}

	return sourceMap.GetString("debugId")
}

// A build step that runs inject twice must not stack a second snippet or give
// the map an ID the script does not carry.
func TestInjectDebugIDIsIdempotent(t *testing.T) {
	_, script := writeBuild(t, "console.log(1);\n//# sourceMappingURL=main.js.map\n")

	first, err := injectDebugID(script)
	if err != nil {
		t.Fatal(err)
	}
	injected, _ := os.ReadFile(script)

	second, err := injectDebugID(script)
	if err != nil {
		t.Fatal(err)
	}
	again, _ := os.ReadFile(script)

	if first != injectionAdded || second != injectionPresent {
		t.Errorf("results = %v, %v, want added then present", first, second)
	}
	if string(again) != string(injected) {
		t.Errorf("second run changed the script:\n%s", again)
	}
	if count := strings.Count(string(again), "//# debugId="); count != 1 {
		t.Errorf("script carries %d debugId comments, want 1", count)
	}

	id := readMapDebugID(t, script+".map")
	if id != debugIDFor([]byte(testSourceMap)) {
		t.Errorf("map debugId = %q, want the one derived from its content", id)
	}
	if !strings.Contains(string(again), `e._debugIds[n]="`+id+`"`) {
		t.Errorf("snippet does not register %s:\n%s", id, again)
	}
}

// The mappings are left as they are, so every original line must keep its
// number: the snippet goes after the code, and the sourceMappingURL stays last.
func TestInjectDebugIDKeepsLinesAndTheSourceMappingURLLast(t *testing.T) {
	_, script := writeBuild(t, "a();\nb();\n//# sourceMappingURL=main.js.map")

	if _, err := injectDebugID(script); err != nil {
		t.Fatal(err)
	}
	content, _ := os.ReadFile(script)
	lines := strings.Split(strings.TrimRight(string(content), "\n"), "\n")

	if lines[0] != "a();" || lines[1] != "b();" {
		t.Errorf("original lines moved:\n%s", content)
	}
	if last := lines[len(lines)-1]; last != "//# sourceMappingURL=main.js.map" {
		t.Errorf("last line = %q, want the sourceMappingURL comment", last)
	}
	if !strings.HasPrefix(lines[len(lines)-2], "//# debugId=") {
		t.Errorf("debugId comment is not above the sourceMappingURL:\n%s", content)
	}
}

// A bundler that already wrote a Debug ID into the map owns it: the script
// gets the same one rather than a second, derived ID.
func TestInjectDebugIDReusesTheMapsID(t *testing.T) {
	_, script := writeBuild(t, "a();\n")
	existing := "c941d872-b14e-4d8f-9a6a-5c3e2a1b0f00"
	if err := os.WriteFile(script+".map",
		[]byte(`{"version":3,"debugId":"`+existing+`","mappings":""}`), 0o644); err != nil {
		t.Fatal(err)
	}

	if _, err := injectDebugID(script); err != nil {
		t.Fatal(err)
	}
	content, _ := os.ReadFile(script)

	if !strings.Contains(string(content), "//# debugId="+existing) {
		t.Errorf("script does not carry the map's ID:\n%s", content)
	}
}

// The ID is written into a JavaScript string, so a map value that is not a
// UUID must not reach the script.
func TestInjectDebugIDIgnoresAnInvalidMapID(t *testing.T) {
	_, script := writeBuild(t, "a();\n")
	if err := os.WriteFile(script+".map",
		[]byte(`{"version":3,"debugId":"\";alert(1);//","mappings":""}`), 0o644); err != nil {
		t.Fatal(err)
	}

	if _, err := injectDebugID(script); err != nil {
		t.Fatal(err)
	}
	content, _ := os.ReadFile(script)

	if strings.Contains(string(content), "alert") {
		t.Errorf("script carries the map's invalid ID:\n%s", content)
	}
	if id := readMapDebugID(t, script+".map"); !debugIDPattern.MatchString(id) {
		t.Errorf("map debugId = %q, want a derived UUID", id)
	}
}

// An ID comment alone does not populate _debugIds, so a script that has one
// still gets the registration, and only once.
func TestInjectDebugIDRegistersAnExistingComment(t *testing.T) {
	existing := "c941d872-b14e-4d8f-9a6a-5c3e2a1b0f00"
	_, script := writeBuild(t, "a();\n//# debugId="+existing+"\n//# sourceMappingURL=main.js.map\n")

	first, err := injectDebugID(script)
	if err != nil {
		t.Fatal(err)
	}
	second, err := injectDebugID(script)
	if err != nil {
		t.Fatal(err)
	}
	content, _ := os.ReadFile(script)

	if first != injectionAdded || second != injectionPresent {
		t.Errorf("results = %v, %v, want added then present", first, second)
	}
	if count := strings.Count(string(content), `e._debugIds[n]="`+existing+`"`); count != 1 {
		t.Errorf("script registers the ID %d times, want 1:\n%s", count, content)
	}
	if count := strings.Count(string(content), "//# debugId="); count != 1 {
		t.Errorf("script carries %d debugId comments, want 1", count)
	}
}

// A comment that is not a UUID is not ours to reuse; the second run must find
// the comment the first one wrote.
func TestInjectDebugIDIgnoresAnInvalidComment(t *testing.T) {
	_, script := writeBuild(t, "a();\n//# debugId="+strings.Repeat("-", 36)+"\n")

	if _, err := injectDebugID(script); err != nil {
		t.Fatal(err)
	}
	injected, _ := os.ReadFile(script)
	second, err := injectDebugID(script)
	if err != nil {
		t.Fatal(err)
	}
	again, _ := os.ReadFile(script)

	if second != injectionPresent || string(again) != string(injected) {
		t.Errorf("second run = %v and changed the script:\n%s", second, again)
	}
}

func TestInjectDebugIDSkipsScriptsWithoutAMap(t *testing.T) {
	directory := t.TempDir()
	script := filepath.Join(directory, "vendor.js")
	if err := os.WriteFile(script, []byte("a();\n"), 0o644); err != nil {
		t.Fatal(err)
	}

	result, err := injectDebugID(script)
	if err != nil {
		t.Fatal(err)
	}
	content, _ := os.ReadFile(script)

	if result != injectionNoMap || string(content) != "a();\n" {
		t.Errorf("result = %v, script = %q; want it untouched", result, content)
	}
}

// The name is what frames are matched by, so it must use forward slashes and
// exactly one separator after the prefix, on every OS.
func TestSourceMapNames(t *testing.T) {
	directory := t.TempDir()
	if err := os.MkdirAll(filepath.Join(directory, "assets"), 0o755); err != nil {
		t.Fatal(err)
	}
	for _, name := range []string{"assets/main-abc.js.map", "assets/main-abc.js", "app.mjs.map"} {
		if err := os.WriteFile(filepath.Join(directory, name), []byte(testSourceMap), 0o644); err != nil {
			t.Fatal(err)
		}
	}

	cases := map[string][]string{
		"~/":                          {"~/app.mjs.map", "~/assets/main-abc.js.map"},
		"~":                           {"~/app.mjs.map", "~/assets/main-abc.js.map"},
		"https://example.com/static/": {"https://example.com/static/app.mjs.map", "https://example.com/static/assets/main-abc.js.map"},
	}
	for prefix, want := range cases {
		files, err := collectSourceMaps(directory, prefix)
		if err != nil {
			t.Fatal(err)
		}
		var names []string
		for _, file := range files {
			names = append(names, file.name)
		}
		if strings.Join(names, ",") != strings.Join(want, ",") {
			t.Errorf("prefix %q: names = %v, want %v", prefix, names, want)
		}
	}
}

// A map whose checksum matches the release's artifact of the same name is not
// sent again; a changed or new one is.
func TestUploadSkipsUnchangedSourceMaps(t *testing.T) {
	directory := t.TempDir()
	for name, content := range map[string]string{
		"same.js.map":    testSourceMap,
		"changed.js.map": `{"version":3,"mappings":"BBBB"}`,
		"new.js.map":     `{"version":3,"mappings":"CCCC"}`,
	} {
		if err := os.WriteFile(filepath.Join(directory, name), []byte(content), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	sum := sha256.Sum256([]byte(testSourceMap))
	same := hex.EncodeToString(sum[:])

	var (
		mutex    sync.Mutex
		uploaded []string
	)
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path != "/errors/releases/rel/artifacts" {
			t.Errorf("unexpected request to %s", r.URL.Path)
		}
		if r.Method == http.MethodGet {
			w.Write([]byte(`{"total":2,"artifacts":[` +
				`{"name":"~/same.js.map","checksum":"` + same + `"},` +
				`{"name":"~/changed.js.map","checksum":"` + same + `"}]}`))
			return
		}

		reader, err := r.MultipartReader()
		if err != nil {
			t.Error(err)
			return
		}
		fields := map[string]string{}
		for {
			part, err := reader.NextPart()
			if err == io.EOF {
				break
			}
			value, _ := io.ReadAll(part)
			fields[part.FormName()] = string(value)
		}
		mutex.Lock()
		uploaded = append(uploaded, fields["name"])
		mutex.Unlock()
		w.WriteHeader(http.StatusCreated)
		w.Write([]byte(`{}`))
	}))
	defer server.Close()

	files, err := collectSourceMaps(directory, "~/")
	if err != nil {
		t.Fatal(err)
	}
	result, err := uploadSourceMaps(io.Discard, io.Discard, client.New(server.URL, "test"), "rel", files)
	if err != nil {
		t.Fatal(err)
	}

	if result.uploaded != 2 || result.unchanged != 1 || result.failed != 0 {
		t.Errorf("result = %+v, want 2 uploaded and 1 unchanged", result)
	}
	if len(uploaded) != 2 || strings.Contains(strings.Join(uploaded, ","), "same") {
		t.Errorf("uploaded = %v, want the changed and new maps only", uploaded)
	}
}

// The API refuses maps over 12MB, so they are reported rather than sent.
func TestUploadWarnsAboutOversizedSourceMaps(t *testing.T) {
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodGet {
			t.Errorf("uploaded an oversized map")
		}
		w.Write([]byte(`{"total":0,"artifacts":[]}`))
	}))
	defer server.Close()

	warnings := &strings.Builder{}
	files := []sourceMapFile{
		{path: "big.js.map", name: "~/big.js.map", size: sourceMapSizeLimit + 1},
	}
	result, err := uploadSourceMaps(io.Discard, warnings, client.New(server.URL, "test"), "rel", files)
	if err != nil {
		t.Fatal(err)
	}

	if result.tooLarge != 1 || !strings.Contains(warnings.String(), "~/big.js.map") {
		t.Errorf("result = %+v, warnings = %q; want the map reported as too large", result, warnings)
	}
}
