//go:build !browser

package cmd

import (
	"archive/tar"
	"bytes"
	"compress/gzip"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"

	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/config"
	"github.com/spf13/cobra"
)

func TestSafeDirectoryNameIsASingleDirectory(t *testing.T) {
	tests := []struct {
		name     string
		fallback string
		want     string
	}{
		{"", "..", "unnamed"},
		{"", ".", "unnamed"},
		{"", "../../x", "x"},
		{"", "", "unnamed"},
		{"!!!", "a/b", "a-b"},
		{"", "my-function", "my-function"},
		{"My Function", "abc", "my-function"},
		{"Cafe\u0301 Menu", "abc", "cafe-menu"},
		{"../../site", "abc", "site"},
		{"Hello___World!!", "abc", "hello-world"},
		{"", "MyFunc_1", "MyFunc_1"},
		{"", "myfunc-1", "myfunc-1"},
		{"", "a.b-c_D", "a.b-c_D"},
		{"", ".hidden", "hidden"},
		{"", "../../other", "other"},
		{"", "a/b", "a-b"},
	}

	for _, test := range tests {
		got := SafeDirectoryName(test.name, test.fallback)
		if got != test.want {
			t.Errorf("SafeDirectoryName(%q, %q) = %q, want %q", test.name, test.fallback, got, test.want)
		}
		if got == "" || got == "." || got == ".." || strings.ContainsAny(got, `/\`) {
			t.Errorf("SafeDirectoryName(%q, %q) = %q, which is not a single directory name", test.name, test.fallback, got)
		}
	}

	if SafeDirectoryName("", "MyFunc_1") == SafeDirectoryName("", "myfunc-1") {
		t.Error("two distinct valid ids share a directory")
	}
}

func TestPullCodeKeepsDistinctIDsInDistinctDirectories(t *testing.T) {
	for _, resource := range codeResources {
		t.Run(resource.Name, func(t *testing.T) {
			rows := `[
				{"$id":"MyFunc_1","name":"","vars":[{"key":"TOKEN","value":"first"}]},
				{"$id":"myfunc-1","name":"","vars":[{"key":"TOKEN","value":"second"}]}
			]`
			server := deploymentServer(t, resource.ConfigKey, rows)
			_, project := pullCodeProject(t, server.URL, `{}`)

			runPullCodeQuietly(t, resource, true)

			for directory, token := range map[string]string{"MyFunc_1": "first", "myfunc-1": "second"} {
				destination := filepath.Join(project, resource.Directory, directory)
				assertFileContains(t, filepath.Join(destination, ".env"), "TOKEN="+token)
				assertFileContains(t, filepath.Join(destination, "index.js"), "deployed")
			}
			assertSavedPaths(t, project, resource.ConfigKey, map[string]string{
				"MyFunc_1": resource.Directory + "/MyFunc_1",
				"myfunc-1": resource.Directory + "/myfunc-1",
			})
		})
	}
}

func TestPullCodeKeepsDerivedDirectoriesInsideTheProject(t *testing.T) {
	unnamed := `[
		{"$id":"..","name":"","vars":[{"key":"TOKEN","value":"one"}]},
		{"$id":"../../other","name":"!!!","vars":[{"key":"TOKEN","value":"two"}]}
	]`

	for _, resource := range codeResources {
		for _, code := range []bool{false, true} {
			t.Run(resource.Name+codeSuffix(code), func(t *testing.T) {
				server := deploymentServer(t, resource.ConfigKey, unnamed)
				root, project := pullCodeProject(t, server.URL, `{}`)

				out := runPullCodeQuietly(t, resource, code)
				if want := "Successfully pulled 2 " + resource.Label; !strings.Contains(out, want) {
					t.Errorf("output does not report %q:\n%s", want, out)
				}

				entries, err := os.ReadDir(root)
				if err != nil {
					t.Fatal(err)
				}
				if len(entries) != 1 || entries[0].Name() != "project" {
					t.Fatalf("pull wrote %v beside the project, want only the project directory", directoryNames(entries))
				}

				for directory, token := range map[string]string{"unnamed": "one", "other": "two"} {
					destination := filepath.Join(project, resource.Directory, directory)
					assertFileContains(t, filepath.Join(destination, ".env"), "TOKEN="+token)
					if code {
						assertFileContains(t, filepath.Join(destination, "index.js"), "deployed")
					}
				}

				assertSavedPaths(t, project, resource.ConfigKey, map[string]string{
					"..":          resource.Directory + "/unnamed",
					"../../other": resource.Directory + "/other",
				})
			})
		}
	}
}

func TestPullCodeKeepsTheNamedResourceDirectory(t *testing.T) {
	for _, resource := range codeResources {
		t.Run(resource.Name, func(t *testing.T) {
			server := deploymentServer(t, resource.ConfigKey, `[{"$id":"abc","name":"Hello World"}]`)
			_, project := pullCodeProject(t, server.URL, `{}`)

			runPullCodeQuietly(t, resource, true)

			assertFileContains(t, filepath.Join(project, resource.Directory, "hello-world", "index.js"), "deployed")
			assertSavedPaths(t, project, resource.ConfigKey, map[string]string{
				"abc": resource.Directory + "/hello-world",
			})
		})
	}
}

func TestPullCodeWritesWherePushReadsASavedPath(t *testing.T) {
	for _, resource := range codeResources {
		t.Run(resource.Name, func(t *testing.T) {
			rows := `[
				{"$id":"absolute","name":"Absolute","vars":[{"key":"TOKEN","value":"absolute"}]},
				{"$id":"outside","name":"Outside","vars":[{"key":"TOKEN","value":"outside"}]}
			]`
			server := deploymentServer(t, resource.ConfigKey, rows)

			absolute := filepath.Join(t.TempDir(), "sources")
			saved := `{"` + resource.ConfigKey + `":[
				{"$id":"absolute","name":"Absolute","path":` + encodeJSON(t, absolute) + `},
				{"$id":"outside","name":"Outside","path":"../shared/outside"}
			]}`
			root, project := pullCodeProject(t, server.URL, saved)

			runPullCodeQuietly(t, resource, true)

			local, err := config.LoadLocal(filepath.Join(project, config.LocalFileName))
			if err != nil {
				t.Fatal(err)
			}
			for id, want := range map[string]string{
				"absolute": absolute,
				"outside":  filepath.Join(root, "shared", "outside"),
			} {
				read := local.ResolveResourcePath(resource.ConfigKey, existingPath(local, resource.ConfigKey, id))
				if read != want {
					t.Errorf("push reads %s from %q, want %q", id, read, want)
				}
				assertFileContains(t, filepath.Join(want, "index.js"), "deployed")
				assertFileContains(t, filepath.Join(want, ".env"), "TOKEN="+id)
			}

			assertSavedPaths(t, project, resource.ConfigKey, map[string]string{
				"absolute": absolute,
				"outside":  "../shared/outside",
			})
		})
	}
}

func codeSuffix(code bool) string {
	if code {
		return "WithCode"
	}

	return "WithoutCode"
}

// deploymentServer answers the list, latest deployment and download requests
// of a code pull with the given rows and a one-file deployment.
func deploymentServer(t *testing.T, wrapper, rows string) *httptest.Server {
	t.Helper()

	deployment := deploymentArchive(t)
	var parsed []any
	if err := json.Unmarshal([]byte(rows), &parsed); err != nil {
		t.Fatal(err)
	}
	total := strconv.Itoa(len(parsed))
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		path := r.URL.Path
		switch {
		case r.Method != http.MethodGet:
			http.NotFound(w, r)
		case strings.HasSuffix(path, "/download"):
			_, _ = w.Write(deployment)
		case strings.HasSuffix(path, "/deployments"):
			_, _ = w.Write([]byte(`{"total":1,"deployments":[{"$id":"latest"}]}`))
		case strings.HasSuffix(path, "/v1/"+wrapper):
			_, _ = w.Write([]byte(`{"total":` + total + `,"` + wrapper + `":` + rows + `}`))
		default:
			http.NotFound(w, r)
		}
	}))
	t.Cleanup(server.Close)

	return server
}

func deploymentArchive(t *testing.T) []byte {
	t.Helper()

	var buffer bytes.Buffer
	compressed := gzip.NewWriter(&buffer)
	writer := tar.NewWriter(compressed)
	contents := []byte("deployed\n")
	if err := writer.WriteHeader(&tar.Header{
		Name:     "index.js",
		Mode:     0o644,
		Size:     int64(len(contents)),
		Typeflag: tar.TypeReg,
	}); err != nil {
		t.Fatal(err)
	}
	if _, err := writer.Write(contents); err != nil {
		t.Fatal(err)
	}
	if err := writer.Close(); err != nil {
		t.Fatal(err)
	}
	if err := compressed.Close(); err != nil {
		t.Fatal(err)
	}

	return buffer.Bytes()
}

// pullCodeProject writes a session and a project config nested one directory
// below an otherwise empty root, and returns both directories.
func pullCodeProject(t *testing.T, endpoint, resources string) (string, string) {
	t.Helper()

	endpoint += "/v1"
	preferencesWith(t, `{"current":"s","s":{"endpoint":"`+endpoint+`","key":"secret"}}`)

	root := t.TempDir()
	project := filepath.Join(root, "project")
	if err := os.Mkdir(project, 0o755); err != nil {
		t.Fatal(err)
	}

	contents := strings.TrimSuffix(strings.TrimSpace(resources), "}")
	if contents != "{" {
		contents += ","
	}
	contents += `"projectId":"probe","endpoint":"` + endpoint + `"}`

	path := filepath.Join(project, config.LocalFileName)
	if err := os.WriteFile(path, []byte(contents), 0o600); err != nil {
		t.Fatal(err)
	}

	restore := config.LocalFile
	config.LocalFile = path
	t.Cleanup(func() { config.LocalFile = restore })

	return root, project
}

func runPullCodeQuietly(t *testing.T, resource codeResource, code bool) string {
	t.Helper()

	return runAnalytics(t, func(command *cobra.Command) error {
		return runPullCode(command, resource, code, true)
	})
}

func assertFileContains(t *testing.T, path, want string) {
	t.Helper()

	contents, err := os.ReadFile(path)
	if err != nil {
		t.Errorf("expected %s: %v", path, err)

		return
	}
	if !strings.Contains(string(contents), want) {
		t.Errorf("%s = %q, want it to contain %q", path, contents, want)
	}
}

func assertSavedPaths(t *testing.T, project, resource string, want map[string]string) {
	t.Helper()

	local, err := config.LoadLocal(filepath.Join(project, config.LocalFileName))
	if err != nil {
		t.Fatal(err)
	}
	for id, path := range want {
		if got := existingPath(local, resource, id); got != path {
			t.Errorf("saved path for %q = %q, want %q", id, got, path)
		}
	}
}

func encodeJSON(t *testing.T, value any) string {
	t.Helper()

	encoded, err := json.Marshal(value)
	if err != nil {
		t.Fatal(err)
	}

	return string(encoded)
}

func directoryNames(entries []os.DirEntry) []string {
	names := make([]string, 0, len(entries))
	for _, entry := range entries {
		names = append(names, entry.Name())
	}

	return names
}
