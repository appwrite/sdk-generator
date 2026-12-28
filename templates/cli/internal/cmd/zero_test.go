//go:build !browser

package cmd

import (
	"bytes"
	"context"
	"crypto/tls"
	"encoding/json"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/app"
	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/config"
	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/prompt"
	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/sdk"
)

// zeroServer answers the Zero endpoints the way the API does and records what
// the CLI sent.
func zeroServer(t *testing.T, requests *[]*http.Request, status string) *httptest.Server {
	t.Helper()

	var server *httptest.Server
	server = httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		*requests = append(*requests, r)

		switch {
		case r.Method == http.MethodPost && r.URL.Path == "/zero":
			// The body is gone once the handler returns, so what the CLI sent is kept on the recorded request
			sent, _ := io.ReadAll(r.Body)
			r.Header.Set("X-Test-Body", string(sent))
			json.NewEncoder(w).Encode(map[string]any{
				"$id":            "zero-project",
				"secret":         "claim-secret",
				"projectId":      "zero-project",
				"organizationId": "zero-org",
				"endpoint":       server.URL,
				"apiKey":         "standard_zero-api-key",
				"accessToken":    "owner-token",
				"consoleUrl":     "https://console.example/project",
				"claimUrl":       "https://console.example/claim/code",
				"expiresAt":      "2099-01-01T00:00:00Z",
				"claimBy":        "2099-01-02T00:00:00Z",
			})
		case r.Method == http.MethodDelete && r.URL.Path == "/zero/zero-project" && status == zeroNotFound:
			w.WriteHeader(http.StatusNotFound)
			w.Write([]byte(`{"message":"Zero project not found","code":404,"type":"zero_not_found"}`))
		case r.Method == http.MethodDelete && r.URL.Path == "/zero/zero-project":
			body, _ := io.ReadAll(r.Body)
			r.Body = io.NopCloser(bytes.NewReader(body))
			w.WriteHeader(http.StatusNoContent)
		case r.URL.Path == "/zero/zero-project/extensions" && status == zeroNotFound:
			w.WriteHeader(http.StatusNotFound)
			w.Write([]byte(`{"message":"Zero project not found","code":404,"type":"zero_not_found"}`))
		case r.URL.Path == "/zero/zero-project/extensions" && status == zeroExtensionLimit:
			w.WriteHeader(http.StatusForbidden)
			w.Write([]byte(`{"message":"This Appwrite Zero project has no build window extensions left.","code":403,"type":"zero_extension_limit_exceeded"}`))
		case r.Method == http.MethodPost && r.URL.Path == "/zero/zero-project/extensions":
			body, _ := io.ReadAll(r.Body)
			r.Body = io.NopCloser(bytes.NewReader(body))
			w.WriteHeader(http.StatusCreated)
			json.NewEncoder(w).Encode(map[string]any{
				"$id":                 "zero-project",
				"projectId":           "zero-project",
				"status":              zeroActive,
				"endpoint":            server.URL,
				"expiresAt":           "2099-01-01T01:00:00Z",
				"claimBy":             "2099-01-02T00:00:00Z",
				"extensionsRemaining": 2,
			})
		case r.URL.Path == "/zero/zero-project/tokens" && status == zeroNotFound:
			w.WriteHeader(http.StatusNotFound)
			w.Write([]byte(`{"message":"Zero project not found","code":404,"type":"zero_not_found"}`))
		case r.Method == http.MethodPost && r.URL.Path == "/zero/zero-project/tokens":
			body, _ := io.ReadAll(r.Body)
			r.Body = io.NopCloser(bytes.NewReader(body))
			w.WriteHeader(http.StatusCreated)
			json.NewEncoder(w).Encode(map[string]any{
				"userId": "zero-owner",
				"secret": "sign-in-secret",
				"expire": time.Now().Add(5 * time.Minute).UTC().Format(time.RFC3339),
				"url":    "https://console.example/sign-in?secret=sign-in-secret",
			})
		case r.Method == http.MethodGet && r.URL.Path == "/zero/zero-project" && status == zeroNotFound:
			w.WriteHeader(http.StatusNotFound)
			w.Write([]byte(`{"message":"Zero project not found","code":404,"type":"zero_not_found"}`))
		case r.Method == http.MethodGet && r.URL.Path == "/zero/zero-project":
			json.NewEncoder(w).Encode(map[string]any{
				"projectId":  "zero-project",
				"status":     status,
				"endpoint":   server.URL,
				"consoleUrl": "https://console.example/project",
				"expiresAt":  "2099-01-01T00:00:00Z",
				"claimBy":    "2099-01-02T00:00:00Z",
			})
		case r.Method == http.MethodGet && r.URL.Path == "/proxy/rules" && status == zeroExpired:
			w.WriteHeader(http.StatusForbidden)
			w.Write([]byte(`{"message":"Build window over","code":403,"type":"zero_expired"}`))
		case r.Method == http.MethodGet && r.URL.Path == "/proxy/rules":
			w.Write([]byte(`{"total":1,"rules":[{"domain":"app.example"}]}`))
		default:
			w.WriteHeader(http.StatusNotFound)
		}
	}))
	t.Cleanup(server.Close)

	return server
}

// regionalZeroServer answers POST /zero for any host: every host dials the
// test server, so a regional name is never resolved. It records the host and
// path the CLI called.
func regionalZeroServer(t *testing.T, endpoint string, host, path, region *string, locale ...map[string]any) {
	t.Helper()

	server := httptest.NewTLSServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if strings.HasSuffix(r.URL.Path, "/locale") && len(locale) > 0 {
			json.NewEncoder(w).Encode(locale[0])
			return
		}
		var body struct {
			Region string `json:"region"`
		}
		json.NewDecoder(r.Body).Decode(&body)
		*host, *path, *region = r.Host, r.URL.Path, body.Region
		json.NewEncoder(w).Encode(map[string]any{
			"$id":         "zero-row",
			"projectId":   "zero-project",
			"endpoint":    endpoint,
			"apiKey":      "standard_zero-api-key",
			"accessToken": "owner-token",
		})
	}))
	t.Cleanup(server.Close)

	previous := http.DefaultTransport
	transport := previous.(*http.Transport).Clone()
	transport.DialContext = func(ctx context.Context, network, _ string) (net.Conn, error) {
		return (&net.Dialer{}).DialContext(ctx, network, server.Listener.Addr().String())
	}
	transport.TLSClientConfig = &tls.Config{InsecureSkipVerify: true}
	http.DefaultTransport = transport
	t.Cleanup(func() { http.DefaultTransport = previous })
}

func withZeroFlags(t *testing.T, json, showSecrets bool) {
	t.Helper()

	previousJSON, previousSecrets := app.Flags().JSON, app.Flags().ShowSecrets
	app.Flags().JSON, app.Flags().ShowSecrets = json, showSecrets
	t.Cleanup(func() {
		app.Flags().JSON, app.Flags().ShowSecrets = previousJSON, previousSecrets
	})
}

// `zero` leaves a directory every project command can use without login: the
// API key is the session's credential, and the claim secret stays in the
// private prefs file rather than in appwrite.config.json, which is committed.
func TestZeroLinksTheDirectoryAndStoresTheKeyAsASession(t *testing.T) {
	preferencesWith(t, `{}`)
	directory := t.TempDir()
	inDirectory(t, directory)
	withZeroFlags(t, false, false)
	// A name left from an earlier link, which push would send to the new project
	if err := os.WriteFile(config.LocalPath(directory), []byte(`{"projectName":"Old App"}`), 0o644); err != nil {
		t.Fatal(err)
	}

	var requests []*http.Request
	server := zeroServer(t, &requests, zeroActive)

	command, out := captureCommand()
	if err := runZero(command, server.URL, "", "", ""); err != nil {
		t.Fatal(err)
	}

	if len(requests) != 1 || requests[0].Header.Get("X-Appwrite-Key") != "" {
		t.Fatalf("expected one unauthenticated POST /zero, got %d requests", len(requests))
	}
	// No --name: the server picks the default, so none is sent
	var sent map[string]any
	if err := json.Unmarshal([]byte(requests[0].Header.Get("X-Test-Body")), &sent); err != nil {
		t.Fatal(err)
	}
	if _, named := sent["name"]; named || sent["source"] != "cli" {
		t.Errorf("POST /zero sent %v, want the source and no name", sent)
	}

	global, err := preferences()
	if err != nil {
		t.Fatal(err)
	}
	session := global.SessionData(zeroSessionPrefix + "zero-project")
	if session == nil {
		t.Fatal("no session stored for the Zero project")
	}
	if global.CurrentSessionID() != zeroSessionPrefix+"zero-project" {
		t.Errorf("current session = %q, want the Zero session", global.CurrentSessionID())
	}
	if got := session.GetString(config.PreferenceKey); got != "standard_zero-api-key" {
		t.Errorf("session key = %q", got)
	}
	if got := session.GetString(config.PreferenceEndpoint); got != server.URL {
		t.Errorf("session endpoint = %q", got)
	}
	if got := session.GetObject(preferenceZero).GetString("secret"); got != "claim-secret" {
		t.Errorf("stored claim secret = %q", got)
	}

	local, err := config.LoadLocal(config.FindLocalPath())
	if err != nil {
		t.Fatal(err)
	}
	if got := local.Data.GetString("projectId"); got != "zero-project" {
		t.Errorf("linked project = %q", got)
	}
	// The claimer may rename the project, so push must not carry a name to it
	if got := local.Data.GetString("projectName"); got != "" {
		t.Errorf("projectName = %q, want none", got)
	}
	contents, err := os.ReadFile(local.Path())
	if err != nil {
		t.Fatal(err)
	}
	for _, secret := range []string{"claim-secret", "standard_zero-api-key", "owner-token"} {
		if strings.Contains(string(contents), secret) {
			t.Errorf("%s leaked into %s:\n%s", secret, config.LocalFileName, contents)
		}
	}

	if !strings.Contains(out.String(), "https://console.example/claim/code") {
		t.Errorf("welcome does not print the claim link:\n%s", out)
	}
	// The console URL opens nothing for an owner with no session, so the
	// welcome points at the command that signs the browser in instead.
	if strings.Contains(out.String(), "https://console.example/project") {
		t.Errorf("welcome prints the console URL, which needs a session:\n%s", out)
	}
	if !strings.Contains(out.String(), "zero console") {
		t.Errorf("welcome does not point at zero console:\n%s", out)
	}
	// A new project has no sites or functions, so there is no owner link to
	// print: `zero status` lists one per domain once they exist.
	if strings.Contains(out.String(), zeroOwnerPath) || strings.Contains(out.String(), "owner-token") {
		t.Errorf("welcome prints an owner link:\n%s", out)
	}
}

// stdout captures what the renderer writes, which goes to os.Stdout rather
// than to the command's writer.
func stdout(t *testing.T, run func()) string {
	t.Helper()

	reader, writer, err := os.Pipe()
	if err != nil {
		t.Fatal(err)
	}
	previous := os.Stdout
	os.Stdout = writer
	defer func() { os.Stdout = previous }()

	run()
	writer.Close()
	contents, err := io.ReadAll(reader)
	if err != nil {
		t.Fatal(err)
	}

	return string(contents)
}

// `zero status` keeps consoleUrl in --json, whose schema agents read, but a
// person is pointed at `zero console`: the URL alone opens nothing until the
// project is claimed.
func TestZeroStatusPointsAtZeroConsole(t *testing.T) {
	for _, test := range []struct {
		name string
		json bool
	}{
		{"table", false},
		{"json", true},
	} {
		t.Run(test.name, func(t *testing.T) {
			preferencesWith(t, `{}`)
			inDirectory(t, t.TempDir())
			withZeroFlags(t, false, false)

			var requests []*http.Request
			server := zeroServer(t, &requests, zeroActive)

			command, out := captureCommand()
			if err := runZero(command, server.URL, "", "", ""); err != nil {
				t.Fatal(err)
			}

			withZeroFlags(t, test.json, false)
			out.Reset()
			var err error
			rendered := stdout(t, func() { err = runZeroStatus(command) })
			if err != nil {
				t.Fatal(err)
			}
			printed := rendered + out.String()

			if got := strings.Contains(printed, "https://console.example/project"); got != test.json {
				t.Errorf("console URL printed = %v, want %v:\n%s", got, test.json, printed)
			}
			if got := strings.Contains(printed, "zero console"); got == test.json {
				t.Errorf("zero console hint printed = %v, want %v:\n%s", got, !test.json, printed)
			}
		})
	}
}

// `zero console` signs the browser in as the project's owner with the stored
// claim secret, the same unauthenticated way `zero status` reads the project,
// and opens the link it gets back.
func TestZeroConsoleOpensASignInLink(t *testing.T) {
	preferencesWith(t, `{}`)
	inDirectory(t, t.TempDir())
	withZeroFlags(t, false, false)

	var requests []*http.Request
	server := zeroServer(t, &requests, zeroActive)

	command, out := captureCommand()
	if err := runZero(command, server.URL, "", "", ""); err != nil {
		t.Fatal(err)
	}

	requests = requests[:0]
	out.Reset()
	var opened []string
	if err := runZeroConsole(command, func(link string) { opened = append(opened, link) }); err != nil {
		t.Fatal(err)
	}

	const link = "https://console.example/sign-in?secret=sign-in-secret"
	if len(requests) != 1 {
		t.Fatalf("expected one request, got %d", len(requests))
	}
	request := requests[0]
	if request.Method != http.MethodPost || request.URL.Path != "/zero/zero-project/tokens" {
		t.Errorf("called %s %s", request.Method, request.URL.Path)
	}
	if got := request.Header.Get("X-Appwrite-Project"); got != "console" {
		t.Errorf("project header = %q, want console", got)
	}
	if got := request.Header.Get("X-Appwrite-Key"); got != "" {
		t.Errorf("sent the API key %q to an unauthenticated endpoint", got)
	}
	var body map[string]any
	if err := json.NewDecoder(request.Body).Decode(&body); err != nil || body["secret"] != "claim-secret" {
		t.Errorf("body = %v (%v), want the stored claim secret", body, err)
	}

	if len(opened) != 1 || opened[0] != link {
		t.Errorf("opened %v, want the sign-in link", opened)
	}
	if !strings.Contains(out.String(), link) {
		t.Errorf("does not print the link for a browser that did not open:\n%s", out)
	}
}

// At a terminal, `zero` offers the console and asks for the claim link to be
// saved. The test runs without one, which is how an agent sees it: no question.
func TestZeroOnboardsAPersonAtATerminal(t *testing.T) {
	for _, console := range []bool{true, false} {
		preferencesWith(t, `{}`)
		inDirectory(t, t.TempDir())
		withZeroFlags(t, false, false)

		var requests []*http.Request
		server := zeroServer(t, &requests, zeroActive)

		command, out := captureCommand()
		if err := runZero(command, server.URL, "", "", ""); err != nil {
			t.Fatal(err)
		}
		if strings.Contains(out.String(), "Save your claim link") {
			t.Fatalf("asked without a terminal:\n%s", out)
		}

		global, err := preferences()
		if err != nil {
			t.Fatal(err)
		}
		out.Reset()
		const (
			open  = "Open the project in the console now?"
			saved = "Have you saved the claim link?"
		)
		prompter := &prompt.Scripted{Confirms: map[string]bool{open: console, saved: false}}
		var opened []string
		session := global.SessionData(zeroSessionPrefix + "zero-project")
		if err := onboardZero(command, prompter, session, func(link string) { opened = append(opened, link) }); err != nil {
			t.Fatal(err)
		}

		if strings.Join(prompter.Asked, "|") != open+"|"+saved {
			t.Errorf("asked %v", prompter.Asked)
		}
		if console != (len(opened) == 1) {
			t.Errorf("console %v, opened %v", console, opened)
		}
		if !strings.Contains(out.String(), "https://console.example/claim/code") || !strings.Contains(out.String(), "zero list") {
			t.Errorf("does not show the claim link and where to find it again:\n%s", out)
		}
	}
}

// The link signs in once, so --json hands it back unopened: a browser opening
// it would spend it. The session secret behind it stays out without
// --show-secrets.
func TestZeroConsoleJSONPrintsTheLinkUnopened(t *testing.T) {
	preferencesWith(t, `{}`)
	inDirectory(t, t.TempDir())
	withZeroFlags(t, false, false)

	var requests []*http.Request
	server := zeroServer(t, &requests, zeroActive)

	command, out := captureCommand()
	if err := runZero(command, server.URL, "", "", ""); err != nil {
		t.Fatal(err)
	}

	withZeroFlags(t, true, false)
	out.Reset()
	opened := false
	if err := runZeroConsole(command, func(string) { opened = true }); err != nil {
		t.Fatal(err)
	}

	if opened {
		t.Error("opened the single-use link with --json")
	}
	var token map[string]any
	if err := json.Unmarshal(out.Bytes(), &token); err != nil {
		t.Fatalf("output is not JSON: %v\n%s", err, out)
	}
	if token["url"] != "https://console.example/sign-in?secret=sign-in-secret" {
		t.Errorf("url = %v", token["url"])
	}
	if secret, present := token["secret"]; present {
		t.Errorf("secret = %v printed without --show-secrets", secret)
	}
}

// Once the project is claimed or deleted the API answers zero_not_found, and
// `zero console` says so the way `zero status` does rather than echo the API.
func TestZeroConsoleReportsAProjectNoLongerUnclaimed(t *testing.T) {
	preferencesWith(t, `{}`)
	inDirectory(t, t.TempDir())
	withZeroFlags(t, false, false)

	var requests []*http.Request
	server := zeroServer(t, &requests, zeroNotFound)

	command, _ := captureCommand()
	if err := runZero(command, server.URL, "", "", ""); err != nil {
		t.Fatal(err)
	}

	opened := false
	err := runZeroConsole(command, func(string) { opened = true })
	if err == nil {
		t.Fatal("zero console succeeded for a project the API no longer knows")
	}
	for _, want := range []string{"zero-project", "claimed or deleted", "https://console.example/project"} {
		if !strings.Contains(err.Error(), want) {
			t.Errorf("message %q does not mention %q", err, want)
		}
	}
	if opened {
		t.Error("opened a browser for a project it could not sign in to")
	}
}

// The --json manifest is what an agent hands back, so the owner token it
// exists to carry must survive redaction. The API key and claim secret are the
// CLI's own and stay out of it unless --show-secrets asks for them.
func TestZeroJSONManifestCarriesTheOwnerToken(t *testing.T) {
	for _, test := range []struct {
		name        string
		showSecrets bool
	}{
		{"default", false},
		{"show secrets", true},
	} {
		t.Run(test.name, func(t *testing.T) {
			preferencesWith(t, `{}`)
			inDirectory(t, t.TempDir())
			withZeroFlags(t, true, test.showSecrets)

			var requests []*http.Request
			server := zeroServer(t, &requests, zeroActive)

			command, out := captureCommand()
			if err := runZero(command, server.URL, "", "", ""); err != nil {
				t.Fatal(err)
			}

			var manifest map[string]any
			if err := json.Unmarshal(out.Bytes(), &manifest); err != nil {
				t.Fatalf("manifest is not JSON: %v\n%s", err, out)
			}
			if manifest["accessToken"] != "owner-token" {
				t.Errorf("accessToken = %v, want the owner token", manifest["accessToken"])
			}
			if manifest["claimUrl"] != "https://console.example/claim/code" {
				t.Errorf("claimUrl = %v", manifest["claimUrl"])
			}

			for key, value := range map[string]string{"apiKey": "standard_zero-api-key", "secret": "claim-secret"} {
				got, present := manifest[key]
				if test.showSecrets && got != value {
					t.Errorf("%s = %v with --show-secrets, want %s", key, got, value)
				}
				if !test.showSecrets && present {
					t.Errorf("%s = %v printed without --show-secrets", key, got)
				}
			}
		})
	}
}

// `zero status` reads the project with the stored claim secret and lists an
// owner link per domain, fetched with the stored API key.
func TestZeroStatusUsesTheStoredSession(t *testing.T) {
	preferencesWith(t, `{}`)
	inDirectory(t, t.TempDir())
	withZeroFlags(t, false, false)

	var requests []*http.Request
	server := zeroServer(t, &requests, zeroActive)

	command, _ := captureCommand()
	if err := runZero(command, server.URL, "", "", ""); err != nil {
		t.Fatal(err)
	}

	global, err := preferences()
	if err != nil {
		t.Fatal(err)
	}
	session := zeroSession(global)
	if session == nil {
		t.Fatal("zero status cannot find the session zero stored")
	}

	links, err := zeroOwnerLinks(session, "zero-project", "owner-token")
	if err != nil {
		t.Fatal(err)
	}
	if len(links) != 1 || links[0] != "https://app.example"+zeroOwnerPath+"owner-token" {
		t.Errorf("owner links = %v", links)
	}

	rules := requests[len(requests)-1]
	if got := rules.Header.Get("X-Appwrite-Key"); got != "standard_zero-api-key" {
		t.Errorf("rules were listed with key %q", got)
	}
	if got := rules.Header.Get("X-Appwrite-Project"); got != "zero-project" {
		t.Errorf("rules were listed for project %q", got)
	}

	requests = requests[:0]
	if err := runZeroStatus(command); err != nil {
		t.Fatal(err)
	}
	if len(requests) == 0 || requests[0].URL.Query().Get("secret") != "claim-secret" {
		t.Error("status did not read the project with the stored claim secret")
	}
}

// After the build window the project refuses API calls with zero_expired, but
// `zero status` is how the user learns the claim deadline, so it must still
// answer without asking the project for its domains.
func TestZeroStatusReportsAnExpiredProject(t *testing.T) {
	preferencesWith(t, `{}`)
	inDirectory(t, t.TempDir())
	withZeroFlags(t, false, false)

	var requests []*http.Request
	server := zeroServer(t, &requests, zeroExpired)

	command, _ := captureCommand()
	if err := runZero(command, server.URL, "", "", ""); err != nil {
		t.Fatal(err)
	}

	requests = requests[:0]
	if err := runZeroStatus(command); err != nil {
		t.Fatalf("status failed for an expired project: %v", err)
	}
	for _, request := range requests {
		if request.URL.Path == "/proxy/rules" {
			t.Error("asked an expired project for its rules")
		}
	}
}

// Cloud creates Zero projects through its base host only, so a regional endpoint
// has to become the region of the request, and the endpoint the manifest returns
// is the one every later command uses.
func TestZeroSendsARegionalEndpointAsItsRegion(t *testing.T) {
	preferencesWith(t, `{}`)
	inDirectory(t, t.TempDir())
	withZeroFlags(t, false, false)

	const regional = "https://nyc.cloud.appwrite.io/v1"

	var host, path, region string
	regionalZeroServer(t, regional, &host, &path, &region)

	command, _ := captureCommand()
	if err := runZero(command, regional, "", "", ""); err != nil {
		t.Fatal(err)
	}

	if host != "cloud.appwrite.io" || path != "/v1/zero" || region != "nyc" {
		t.Errorf("created the project through %s%s in %q, want cloud.appwrite.io/v1/zero in nyc", host, path, region)
	}

	global, err := preferences()
	if err != nil {
		t.Fatal(err)
	}
	session := global.SessionData(zeroSessionPrefix + "zero-project")
	if session == nil || session.GetString(config.PreferenceEndpoint) != regional {
		t.Errorf("session endpoint is not the regional one the manifest returned")
	}
}

// Once a project is claimed or deleted the API answers zero_not_found, the same
// as for a wrong secret. status has to say what that means rather than echo the
// API. It keeps the session, because the CLI cannot tell the cases apart and a
// still-unclaimed project's claim link must not be thrown away.
func TestZeroStatusReportsAProjectNoLongerUnclaimed(t *testing.T) {
	preferencesWith(t, `{}`)
	inDirectory(t, t.TempDir())
	withZeroFlags(t, false, false)

	var requests []*http.Request
	server := zeroServer(t, &requests, zeroNotFound)

	command, _ := captureCommand()
	if err := runZero(command, server.URL, "", "", ""); err != nil {
		t.Fatal(err)
	}

	err := runZeroStatus(command)
	if err == nil {
		t.Fatal("status succeeded for a project the API no longer knows")
	}
	for _, want := range []string{"zero-project", "claimed or deleted", "https://console.example/project"} {
		if !strings.Contains(err.Error(), want) {
			t.Errorf("message %q does not mention %q", err, want)
		}
	}

	global, err := preferences()
	if err != nil {
		t.Fatal(err)
	}
	session := global.SessionData(zeroSessionPrefix + "zero-project")
	if session == nil || session.GetString(config.PreferenceKey) != "standard_zero-api-key" {
		t.Fatal("dropped the API key session")
	}
	if got := session.GetObject(preferenceZero).GetString("claimUrl"); got != "https://console.example/claim/code" {
		t.Errorf("claim link = %q, want it kept", got)
	}
}

// --region is sent to the base host, and the session keeps the regional endpoint
// the manifest returns for every later command.
func TestZeroRegionIsSentToTheBaseHost(t *testing.T) {
	preferencesWith(t, `{}`)
	inDirectory(t, t.TempDir())
	withZeroFlags(t, false, false)
	t.Setenv(sdk.EnvEndpoint, "")

	const regional = "https://syd.cloud.appwrite.io/v1"

	var host, path, region string
	regionalZeroServer(t, regional, &host, &path, &region)

	command, _ := captureCommand()
	if err := runZero(command, "", "syd", "", ""); err != nil {
		t.Fatal(err)
	}

	if host != "cloud.appwrite.io" || path != "/v1/zero" || region != "syd" {
		t.Errorf("created the project through %s%s in %q, want cloud.appwrite.io/v1/zero in syd", host, path, region)
	}

	global, err := preferences()
	if err != nil {
		t.Fatal(err)
	}
	session := global.SessionData(zeroSessionPrefix + "zero-project")
	if session == nil || session.GetString(config.PreferenceEndpoint) != regional {
		t.Errorf("session endpoint is not %s", regional)
	}
}

// --region and --endpoint both say where the project goes. Honouring either one
// silently would create it somewhere the user did not ask for, and spend one of
// the network's few Zero projects doing so.
func TestZeroRefusesARegionOrEndpointItCannotUse(t *testing.T) {
	cases := map[string]struct{ endpoint, region, want string }{
		"region with endpoint": {"https://fra.cloud.appwrite.io/v1", "nyc", "--region and --endpoint"},
		"unknown region":       {"", "mars", `unknown region "mars"`},
		"upper-case region":    {"", "FRA", `unknown region "FRA"`},
	}

	for name, test := range cases {
		t.Run(name, func(t *testing.T) {
			preferencesWith(t, `{}`)
			directory := t.TempDir()
			inDirectory(t, directory)
			withZeroFlags(t, false, false)
			t.Setenv(sdk.EnvEndpoint, "")

			var host, path, region string
			regionalZeroServer(t, "", &host, &path, &region)

			command, _ := captureCommand()
			err := runZero(command, test.endpoint, test.region, "", "")
			if err == nil || !strings.Contains(err.Error(), test.want) {
				t.Fatalf("error = %v, want one mentioning %s", err, test.want)
			}

			if host != "" {
				t.Errorf("called %s%s before refusing", host, path)
			}
			global, err := preferences()
			if err != nil {
				t.Fatal(err)
			}
			if ids := global.SessionIDs(); len(ids) != 0 {
				t.Errorf("stored sessions %v before refusing", ids)
			}
			if _, err := os.Stat(config.LocalPath(directory)); !os.IsNotExist(err) {
				t.Errorf("wrote %s before refusing", config.LocalPath(directory))
			}
		})
	}
}

// Without --region or --endpoint the project goes to the region nearest the user,
// and the session keeps that region's endpoint.
func TestZeroCreatesInTheNearestRegion(t *testing.T) {
	preferencesWith(t, `{}`)
	inDirectory(t, t.TempDir())
	withZeroFlags(t, false, false)
	t.Setenv(sdk.EnvEndpoint, "")
	t.Setenv("TZ", "Asia/Singapore")

	const regional = "https://sgp.cloud.appwrite.io/v1"

	var host, path, region string
	regionalZeroServer(t, regional, &host, &path, &region)

	command, _ := captureCommand()
	if err := runZero(command, "", "", "", ""); err != nil {
		t.Fatal(err)
	}

	if host != "cloud.appwrite.io" || path != "/v1/zero" || region != "sgp" {
		t.Errorf("created the project through %s%s in %q, want cloud.appwrite.io/v1/zero in sgp", host, path, region)
	}

	global, err := preferences()
	if err != nil {
		t.Fatal(err)
	}
	session := global.SessionData(zeroSessionPrefix + "zero-project")
	if session == nil || session.GetString(config.PreferenceEndpoint) != regional {
		t.Errorf("session endpoint is not %s", regional)
	}
}

// A remote machine often runs on UTC, so the time zone Cloud reads from the
// caller's IP places a US user on the right coast before the local one does.
func TestZeroPrefersCloudsTimeZoneOverTheMachines(t *testing.T) {
	preferencesWith(t, `{}`)
	inDirectory(t, t.TempDir())
	withZeroFlags(t, false, false)
	t.Setenv(sdk.EnvEndpoint, "")
	t.Setenv("TZ", "UTC")

	var host, path, region string
	regionalZeroServer(t, "https://sfo.cloud.appwrite.io/v1", &host, &path, &region, map[string]any{
		"countryCode":   "US",
		"continentCode": "NA",
		"timeZone":      "America/Los_Angeles",
	})

	command, _ := captureCommand()
	if err := runZero(command, "", "", "", ""); err != nil {
		t.Fatal(err)
	}

	if host != "cloud.appwrite.io" || region != "sfo" {
		t.Errorf("created the project through %s in %q, want cloud.appwrite.io in sfo", host, region)
	}
}

// Every deployment adds a preview rule, so the rules come back over several
// pages and each one gets an owner link.
func TestZeroOwnerLinksCoverEveryPageOfRules(t *testing.T) {
	const total = 101
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		// Appwrite's default page when no limit is sent
		limit, offset := 25, 0
		for _, query := range r.URL.Query()["queries[]"] {
			var parsed struct {
				Method string `json:"method"`
				Values []int  `json:"values"`
			}
			if json.Unmarshal([]byte(query), &parsed) == nil && len(parsed.Values) == 1 {
				switch parsed.Method {
				case "limit":
					limit = parsed.Values[0]
				case "offset":
					offset = parsed.Values[0]
				}
			}
		}
		rules := []map[string]any{}
		for i := offset; i < total && i < offset+limit; i++ {
			rules = append(rules, map[string]any{"domain": fmt.Sprintf("rule-%d.example", i)})
		}
		json.NewEncoder(w).Encode(map[string]any{"total": total, "rules": rules})
	}))
	t.Cleanup(server.Close)

	session := config.NewObject()
	session.Set(config.PreferenceEndpoint, server.URL)
	session.Set(config.PreferenceKey, "standard_zero-api-key")

	links, err := zeroOwnerLinks(session, "zero-project", "owner-token")
	if err != nil {
		t.Fatal(err)
	}
	if len(links) != total || links[total-1] != "https://rule-100.example"+zeroOwnerPath+"owner-token" {
		t.Errorf("got %d owner links, want %d ending with rule-100", len(links), total)
	}
}

func withForce(t *testing.T) {
	t.Helper()

	previous := app.Flags().Force
	app.Flags().Force = true
	t.Cleanup(func() { app.Flags().Force = previous })
}

// `zero delete` sends the claim code the project was created with, then
// forgets the session and unlinks the directory so the next `zero` starts clean.
func TestZeroDeleteRemovesTheProjectAndForgetsIt(t *testing.T) {
	preferencesWith(t, `{}`)
	directory := t.TempDir()
	inDirectory(t, directory)
	withZeroFlags(t, false, false)

	var requests []*http.Request
	server := zeroServer(t, &requests, zeroActive)

	command, out := captureCommand()
	if err := runZero(command, server.URL, "", "", ""); err != nil {
		t.Fatal(err)
	}

	withForce(t)
	if err := runZeroDelete(command); err != nil {
		t.Fatal(err)
	}

	request := requests[len(requests)-1]
	if request.Method != http.MethodDelete || request.URL.Path != "/zero/zero-project" {
		t.Fatalf("last request = %s %s, want DELETE /zero/zero-project", request.Method, request.URL.Path)
	}
	body, _ := io.ReadAll(request.Body)
	var sent map[string]any
	if err := json.Unmarshal(body, &sent); err != nil || sent["secret"] != "claim-secret" {
		t.Errorf("sent %s, want the claim secret", body)
	}

	global, err := preferences()
	if err != nil {
		t.Fatal(err)
	}
	if global.SessionData(zeroSessionPrefix+"zero-project") != nil {
		t.Error("the deleted project's session is still stored")
	}
	local, err := config.LoadLocal(config.LocalPath(directory))
	if err != nil {
		t.Fatal(err)
	}
	if got := local.Data.GetString("projectId"); got != "" {
		t.Errorf("the directory is still linked to %s", got)
	}
	if !strings.Contains(out.String(), "Deleted Appwrite Zero project zero-project") {
		t.Errorf("output:\n%s", out)
	}
}

// Without a terminal to ask on, delete refuses unless --force answers for it,
// so an agent cannot delete a project by accident.
func TestZeroDeleteAsksBeforeDeleting(t *testing.T) {
	preferencesWith(t, `{}`)
	inDirectory(t, t.TempDir())
	withZeroFlags(t, false, false)

	var requests []*http.Request
	server := zeroServer(t, &requests, zeroActive)

	command, _ := captureCommand()
	if err := runZero(command, server.URL, "", "", ""); err != nil {
		t.Fatal(err)
	}

	err := runZeroDelete(command)
	if err == nil || !strings.Contains(err.Error(), "--force") {
		t.Fatalf("err = %v, want one naming --force", err)
	}
	for _, request := range requests {
		if request.Method == http.MethodDelete {
			t.Fatal("deleted without being told to")
		}
	}
}

// A project the API no longer answers for keeps its session, as `zero status`
// leaves it: the CLI cannot tell a claimed project from a deleted one.
func TestZeroDeleteReportsAProjectNoLongerUnclaimed(t *testing.T) {
	preferencesWith(t, `{}`)
	inDirectory(t, t.TempDir())
	withZeroFlags(t, false, false)

	var requests []*http.Request
	server := zeroServer(t, &requests, zeroNotFound)

	command, _ := captureCommand()
	if err := runZero(command, server.URL, "", "", ""); err != nil {
		t.Fatal(err)
	}

	withForce(t)
	err := runZeroDelete(command)
	if err == nil || !strings.Contains(err.Error(), "no longer unclaimed") {
		t.Fatalf("err = %v, want the claimed-or-deleted explanation", err)
	}

	global, _ := preferences()
	if global.SessionData(zeroSessionPrefix+"zero-project") == nil {
		t.Error("the session was dropped for a project that may still be claimable")
	}
}

// `zero extend` sends the claim code and stores the moved deadline, so `zero
// list` shows it without asking the API.
func TestZeroExtendStoresTheNewDeadline(t *testing.T) {
	preferencesWith(t, `{}`)
	inDirectory(t, t.TempDir())
	withZeroFlags(t, false, false)

	var requests []*http.Request
	server := zeroServer(t, &requests, zeroActive)

	command, out := captureCommand()
	if err := runZero(command, server.URL, "", "", ""); err != nil {
		t.Fatal(err)
	}
	out.Reset()

	if err := runZeroExtend(command); err != nil {
		t.Fatal(err)
	}

	request := requests[len(requests)-1]
	if request.Method != http.MethodPost || request.URL.Path != "/zero/zero-project/extensions" {
		t.Fatalf("last request = %s %s, want POST /zero/zero-project/extensions", request.Method, request.URL.Path)
	}
	body, _ := io.ReadAll(request.Body)
	var sent map[string]any
	if err := json.Unmarshal(body, &sent); err != nil || sent["secret"] != "claim-secret" {
		t.Errorf("sent %s, want the claim secret", body)
	}

	global, err := preferences()
	if err != nil {
		t.Fatal(err)
	}
	stored := global.SessionData(zeroSessionPrefix + "zero-project").GetObject(preferenceZero)
	if got := stored.GetString("expiresAt"); got != "2099-01-01T01:00:00Z" {
		t.Errorf("stored expiresAt = %q, want the extended one", got)
	}
	if got := stored.GetString("claimBy"); got != "2099-01-02T00:00:00Z" {
		t.Errorf("stored claimBy = %q, want it unchanged", got)
	}
	for _, want := range []string{"Extended Appwrite Zero project zero-project", "Extensions left  2", "https://console.example/claim/code"} {
		if !strings.Contains(out.String(), want) {
			t.Errorf("output is missing %q:\n%s", want, out)
		}
	}

	// The extension response carries no claim link, so --json takes the stored one
	withZeroFlags(t, true, false)
	out.Reset()
	if err := runZeroExtend(command); err != nil {
		t.Fatal(err)
	}
	var manifest map[string]any
	if err := json.Unmarshal(out.Bytes(), &manifest); err != nil {
		t.Fatalf("--json printed %q: %v", out, err)
	}
	if manifest["claimUrl"] != "https://console.example/claim/code" {
		t.Errorf("claimUrl = %v, want the stored claim link", manifest["claimUrl"])
	}

	// Rounded down, so it agrees with the "in 3h" a timestamp prints next to it
	if got := timeLeft("2026-11-16T21:22:18Z", time.Date(2026, 11, 16, 17, 25, 0, 0, time.UTC)); got != "3h 57m" {
		t.Errorf("time left = %q, want 3h 57m", got)
	}
}

// With no extension left, the error points at the claim link and the stored
// deadline stays as it was.
func TestZeroExtendPointsAtTheClaimLinkWhenNoExtensionIsLeft(t *testing.T) {
	preferencesWith(t, `{}`)
	inDirectory(t, t.TempDir())
	withZeroFlags(t, false, false)

	var requests []*http.Request
	server := zeroServer(t, &requests, zeroExtensionLimit)

	command, _ := captureCommand()
	if err := runZero(command, server.URL, "", "", ""); err != nil {
		t.Fatal(err)
	}

	err := runZeroExtend(command)
	if err == nil || !strings.Contains(err.Error(), "no build window extensions left") || !strings.Contains(err.Error(), "https://console.example/claim/code") {
		t.Fatalf("err = %v, want the API's reason and the claim link", err)
	}

	global, _ := preferences()
	if got := global.SessionData(zeroSessionPrefix + "zero-project").GetObject(preferenceZero).GetString("expiresAt"); got != "2099-01-01T00:00:00Z" {
		t.Errorf("stored expiresAt = %q, want it unchanged", got)
	}
}

// `zero list` reads the stored sessions alone, so it works offline and for a
// project the API no longer answers for.
func TestZeroListShowsTheStoredProjects(t *testing.T) {
	preferencesWith(t, `{}`)
	inDirectory(t, t.TempDir())
	withZeroFlags(t, false, false)

	var requests []*http.Request
	server := zeroServer(t, &requests, zeroActive)

	command, _ := captureCommand()
	if err := runZero(command, server.URL, "", "", ""); err != nil {
		t.Fatal(err)
	}
	sent := len(requests)

	withZeroFlags(t, true, false)
	var err error
	rendered := stdout(t, func() { err = runZeroList(command) })
	if err != nil {
		t.Fatal(err)
	}

	var list struct {
		Total    int              `json:"total"`
		Projects []map[string]any `json:"projects"`
	}
	if err := json.Unmarshal([]byte(rendered), &list); err != nil {
		t.Fatalf("not a JSON list: %v\n%s", err, rendered)
	}
	projects := list.Projects
	if len(projects) != 1 {
		t.Fatalf("got %d projects, want 1:\n%s", len(projects), rendered)
	}
	project := projects[0]
	if project["projectId"] != "zero-project" || project["status"] != zeroActive || project["linked"] != true {
		t.Errorf("project = %v", project)
	}
	if project["claimUrl"] != "https://console.example/claim/code" {
		t.Errorf("claimUrl = %v", project["claimUrl"])
	}
	if len(requests) != sent {
		t.Error("list called the API")
	}
}

// `zero my-app` creates the directory and links it, the way `npm create vite
// my-app` does, so a new project never lands in an unrelated directory.
func TestZeroCreatesTheDirectoryItIsGiven(t *testing.T) {
	preferencesWith(t, `{}`)
	parent := t.TempDir()
	inDirectory(t, parent)
	withZeroFlags(t, false, false)

	var requests []*http.Request
	server := zeroServer(t, &requests, zeroActive)

	command, out := captureCommand()
	if err := runZero(command, server.URL, "", " Recipe Box ", "my app"); err != nil {
		t.Fatal(err)
	}

	var sent map[string]any
	if err := json.Unmarshal([]byte(requests[0].Header.Get("X-Test-Body")), &sent); err != nil {
		t.Fatal(err)
	}
	if sent["name"] != "Recipe Box" || sent["source"] != "cli" {
		t.Errorf("POST /zero sent %v, want the trimmed name and source cli", sent)
	}

	local, err := config.LoadLocal(config.LocalPath(filepath.Join(parent, "my app")))
	if err != nil {
		t.Fatal(err)
	}
	if got := local.Data.GetString("projectId"); got != "zero-project" {
		t.Errorf("my app is linked to %q, want zero-project", got)
	}
	if _, err := os.Stat(config.LocalPath(parent)); err == nil {
		t.Error("the current directory was linked too")
	}
	// Quoted, so the printed command can be pasted as is
	if !strings.Contains(out.String(), `cd "my app"`) {
		t.Errorf("welcome does not say to cd into it:\n%s", out)
	}
}

// Past its claim window a stored project may have been claimed rather than
// deleted, so the list says only that the window closed.
func TestZeroListDoesNotCallAClosedProjectDeleted(t *testing.T) {
	preferencesWith(t, `{}`)
	inDirectory(t, t.TempDir())
	withZeroFlags(t, false, false)

	var requests []*http.Request
	server := zeroServer(t, &requests, zeroActive)

	command, _ := captureCommand()
	if err := runZero(command, server.URL, "", "", ""); err != nil {
		t.Fatal(err)
	}
	global, err := preferences()
	if err != nil {
		t.Fatal(err)
	}
	stored := global.SessionData(zeroSessionPrefix + "zero-project").GetObject(preferenceZero)
	stored.Set("expiresAt", "2000-01-01T00:00:00Z")
	stored.Set("claimBy", "2000-01-02T00:00:00Z")
	if err := global.Write(); err != nil {
		t.Fatal(err)
	}

	withZeroFlags(t, true, false)
	rendered := stdout(t, func() { err = runZeroList(command) })
	if err != nil {
		t.Fatal(err)
	}
	var list struct {
		Projects []map[string]any `json:"projects"`
	}
	if err := json.Unmarshal([]byte(rendered), &list); err != nil || len(list.Projects) != 1 {
		t.Fatalf("not a one-project list: %v\n%s", err, rendered)
	}
	projects := list.Projects
	if projects[0]["status"] != "closed" {
		t.Errorf("status = %v, want closed", projects[0]["status"])
	}
}

// In a directory linked to another project, delete refuses rather than fall
// back to the active Zero session and delete a project nobody pointed at.
func TestZeroDeleteLeavesAProjectThisDirectoryIsNotLinkedTo(t *testing.T) {
	preferencesWith(t, `{}`)
	inDirectory(t, t.TempDir())
	withZeroFlags(t, false, false)

	var requests []*http.Request
	server := zeroServer(t, &requests, zeroActive)

	command, _ := captureCommand()
	if err := runZero(command, server.URL, "", "", ""); err != nil {
		t.Fatal(err)
	}

	other := t.TempDir()
	if err := os.WriteFile(config.LocalPath(other), []byte(`{"projectId":"other-project"}`), 0o644); err != nil {
		t.Fatal(err)
	}
	inDirectory(t, other)

	withForce(t)
	if err := runZeroDelete(command); err == nil {
		t.Fatal("deleted the active Zero project from a directory linked to another")
	}
	for _, request := range requests {
		if request.Method == http.MethodDelete {
			t.Fatal("sent a delete")
		}
	}
}

// When the session cannot be saved, the claim link and key the API returned
// are the only copy, so they are printed before the error.
func TestZeroShowsTheClaimLinkWhenItCannotSaveTheSession(t *testing.T) {
	global := preferencesWith(t, `{}`)
	inDirectory(t, t.TempDir())
	withZeroFlags(t, false, false)

	var requests []*http.Request
	zero := zeroServer(t, &requests, zeroActive)
	// The prefs file turns into a directory once the project exists, so
	// loading it worked and saving it cannot
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Method == http.MethodPost && r.URL.Path == "/zero" {
			os.Remove(global.Path())
			os.MkdirAll(filepath.Join(global.Path(), "taken"), 0o755)
		}
		proxy, _ := http.NewRequest(r.Method, zero.URL+r.URL.RequestURI(), r.Body)
		proxy.Header = r.Header
		response, err := http.DefaultClient.Do(proxy)
		if err != nil {
			w.WriteHeader(http.StatusBadGateway)
			return
		}
		defer response.Body.Close()
		w.WriteHeader(response.StatusCode)
		io.Copy(w, response.Body)
	}))
	t.Cleanup(server.Close)

	command, out := captureCommand()
	if err := runZero(command, server.URL, "", "", ""); err == nil {
		t.Fatal("saving over a directory succeeded")
	}
	for _, want := range []string{"https://console.example/claim/code", "standard_zero-api-key"} {
		if !strings.Contains(out.String(), want) {
			t.Errorf("output lacks %s:\n%s", want, out)
		}
	}
}

// The `cd` hint is pasted into whichever shell the user runs, so it is only
// printed when one line reads the same in all of them.
func TestZeroCdHintReadsTheSameInEveryShell(t *testing.T) {
	for _, test := range []struct{ directory, want string }{
		{"my-app", "cd my-app"},
		// Double quotes, which every shell reads alike
		{"my app", `cd "my app"`},
		{"O'Neil", `cd "O'Neil"`},
		// No one line works everywhere: a shell expands these inside double
		// quotes, and a line break would make two commands
		{"$HOME app", ""},
		{"50% off", ""},
		{"safe\nexit", ""},
		{"-app", ""},
		{"-my app", ""},
	} {
		if got := cdCommand(test.directory); got != test.want {
			t.Errorf("cdCommand(%q) = %q, want %q", test.directory, got, test.want)
		}
	}
}

// Without --json, the list is a readable table, not Go's print of its rows.
func TestZeroListRendersATable(t *testing.T) {
	preferencesWith(t, `{}`)
	inDirectory(t, t.TempDir())
	withZeroFlags(t, false, false)

	var requests []*http.Request
	server := zeroServer(t, &requests, zeroActive)

	command, _ := captureCommand()
	if err := runZero(command, server.URL, "", "", ""); err != nil {
		t.Fatal(err)
	}

	var err error
	rendered := stdout(t, func() { err = runZeroList(command) })
	if err != nil {
		t.Fatal(err)
	}
	for _, want := range []string{"zero-project", "active", "https://console.example/claim/code"} {
		if !strings.Contains(rendered, want) {
			t.Errorf("table lacks %s:\n%s", want, rendered)
		}
	}
	if strings.Contains(rendered, "map[") || strings.Contains(rendered, "&{") {
		t.Errorf("printed Go values:\n%s", rendered)
	}
}

// A create the API refuses says what to do next, and spends nothing: no session
// is stored and no directory is linked to a project that does not exist.
func TestZeroExplainsARefusedCreate(t *testing.T) {
	cases := map[string]struct {
		status int
		body   string
		want   []string
	}{
		"capacity full": {http.StatusServiceUnavailable,
			`{"message":"Appwrite Zero is at capacity.","code":503,"type":"zero_unavailable"}`,
			[]string{"busy", "/console/register"}},
		"network limit": {http.StatusTooManyRequests,
			`{"message":"Rate limit for the current endpoint has been exceeded.","code":429,"type":"general_rate_limit_exceeded"}`,
			[]string{"daily limit", "/console/register"}},
		"region disabled": {http.StatusNotFound,
			`{"message":"Appwrite Zero is not available in this region.","code":404,"type":"zero_disabled"}`,
			[]string{"--region", "fra", "syd"}},
		"no zero route": {http.StatusNotFound,
			`{"message":"Route not found.","code":404,"type":"general_route_not_found"}`,
			[]string{"not available on"}},
	}

	for name, test := range cases {
		t.Run(name, func(t *testing.T) {
			preferencesWith(t, `{}`)
			directory := t.TempDir()
			inDirectory(t, directory)
			withZeroFlags(t, false, false)

			server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
				w.WriteHeader(test.status)
				w.Write([]byte(test.body))
			}))
			t.Cleanup(server.Close)

			command, _ := captureCommand()
			err := runZero(command, server.URL, "", "", "")
			if err == nil {
				t.Fatal("create succeeded although the API refused it")
			}
			for _, want := range test.want {
				if !strings.Contains(err.Error(), want) {
					t.Errorf("message %q does not mention %q", err, want)
				}
			}

			global, err := preferences()
			if err != nil {
				t.Fatal(err)
			}
			if ids := global.SessionIDs(); len(ids) != 0 {
				t.Errorf("stored sessions %v for a refused create", ids)
			}
			if _, err := os.Stat(config.LocalPath(directory)); !os.IsNotExist(err) {
				t.Errorf("linked %s to a project that was never created", config.LocalPath(directory))
			}
		})
	}
}

// `zero status` sends the claim code in the query. When the request cannot
// reach the server, Go's error quotes the URL, and the claim code, which claims
// the project into any organization, must not be printed with it.
func TestZeroStatusKeepsTheClaimCodeOutOfAFailedRequest(t *testing.T) {
	preferencesWith(t, `{}`)
	inDirectory(t, t.TempDir())
	withZeroFlags(t, false, false)

	var requests []*http.Request
	server := zeroServer(t, &requests, zeroActive)

	command, _ := captureCommand()
	if err := runZero(command, server.URL, "", "", ""); err != nil {
		t.Fatal(err)
	}
	server.Close()

	err := runZeroStatus(command)
	if err == nil {
		t.Fatal("status succeeded against a server that is down")
	}
	if strings.Contains(err.Error(), "claim-secret") {
		t.Errorf("error %q prints the claim code", err)
	}
	if !strings.Contains(err.Error(), "/zero/zero-project") {
		t.Errorf("error %q no longer says which request failed", err)
	}
}
