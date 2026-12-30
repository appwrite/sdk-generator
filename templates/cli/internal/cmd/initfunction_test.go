package cmd

import (
	"bytes"
	"context"
	"crypto/tls"
	"encoding/json"
	"errors"
	"fmt"
	"net"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/client"
	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/config"
	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/jsonx"
	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/prompt"
	"github.com/spf13/cobra"
)

func TestMissingGitHubInstallationOffersConsoleLinkAndLocalFallback(t *testing.T) {
	setupURL := githubInstallationSetupURL(
		"https://sgp.cloud.appwrite.io/v1", "project-id")
	wantURL := "https://appwrite.io/projects/project-id/settings"
	if setupURL != wantURL {
		t.Fatalf("setup URL = %q, want %q", setupURL, wantURL)
	}
	baseURL := githubInstallationSetupURL(
		"https://cloud.appwrite.io/v1", "project-id")
	if baseURL != wantURL {
		t.Fatalf("base Cloud setup URL = %q", baseURL)
	}

	description := githubInstallationDescription(setupURL)
	for _, wanted := range []string{"No GitHub installation", wantURL} {
		if !strings.Contains(description, wanted) {
			t.Errorf("guide does not contain %q:\n%s", wanted, description)
		}
	}

	prompter := &prompt.Scripted{Choices: map[string]string{
		"GitHub connection required": "local",
	}}
	action, err := promptGitHubInstallationFallback(prompter, setupURL)
	if err != nil {
		t.Fatal(err)
	}
	if action != "local" {
		t.Fatalf("action = %q", action)
	}

	server := httptest.NewServer(http.HandlerFunc(func(response http.ResponseWriter, _ *http.Request) {
		response.Header().Set("content-type", "application/json")
		_, _ = response.Write([]byte(`{"installations":[]}`))
	}))
	defer server.Close()
	_, err = configureFunctionVCS(&cobra.Command{}, client.New(server.URL, "test"),
		prompter, "Checkout", initFunctionOptions{})
	if !errors.Is(err, errNoGitHubInstallation) {
		t.Fatalf("error = %v", err)
	}
}

func TestExplicitGitHubRepositoryIsFetchedDirectly(t *testing.T) {
	asked := []string{}
	server := httptest.NewServer(http.HandlerFunc(func(response http.ResponseWriter, request *http.Request) {
		asked = append(asked, request.URL.Path)
		response.Header().Set("content-type", "application/json")
		switch request.URL.Path {
		case "/vcs/installations":
			_, _ = response.Write([]byte(`{"installations":[{"$id":"installation","organization":"team"}]}`))
		case "/vcs/github/installations/installation/providerRepositories/repository":
			_, _ = response.Write([]byte(`{"id":"repository","name":"checkout","organization":"team","defaultBranch":"main"}`))
		default:
			http.NotFound(response, request)
		}
	}))
	defer server.Close()

	prompter := &prompt.Scripted{Confirms: map[string]bool{
		"Enable silent mode for Git comments?": false,
	}}
	vcs, err := configureFunctionVCS(&cobra.Command{}, client.New(server.URL, "test"),
		prompter, "Checkout", initFunctionOptions{
			InstallationID: "installation", RepositoryMode: "existing",
			RepositoryID: "repository", ProviderBranch: "main",
			ProviderRootDirectory: "./",
		})
	if err != nil {
		t.Fatal(err)
	}
	if vcs.RepositoryID != "repository" || len(asked) != 2 {
		t.Fatalf("vcs=%#v requests=%#v", vcs, asked)
	}
}

func TestNewGitHubRepositoryIsCreatedOnlyAfterReview(t *testing.T) {
	posts := 0
	server := httptest.NewServer(http.HandlerFunc(func(response http.ResponseWriter, request *http.Request) {
		response.Header().Set("content-type", "application/json")
		switch request.Method {
		case http.MethodGet:
			_, _ = response.Write([]byte(`{"installations":[{"$id":"installation","organization":"team"}]}`))
		case http.MethodPost:
			posts++
			_, _ = response.Write([]byte(`{"id":"repository","name":"checkout","organization":"team","defaultBranch":"main"}`))
		}
	}))
	defer server.Close()

	prompter := &prompt.Scripted{
		Choices: map[string]string{
			"Select a GitHub installation":            "installation",
			"Which repository would you like to use?": "new",
		},
		Texts: map[string]string{
			"Name the new GitHub repository": "checkout",
			"Function root directory":        "./",
		},
		Confirms: map[string]bool{
			"Keep the repository private?":         true,
			"Enable silent mode for Git comments?": false,
		},
	}
	vcs, err := configureFunctionVCS(&cobra.Command{}, client.New(server.URL, "test"),
		prompter, "Checkout", initFunctionOptions{})
	if err != nil {
		t.Fatal(err)
	}
	if posts != 0 || !vcs.CreateRepository || vcs.RepositoryID != "" {
		t.Fatalf("repository created before review: posts=%d vcs=%#v", posts, vcs)
	}

	path := filepath.Join(t.TempDir(), config.LocalFileName)
	if err := os.WriteFile(path, []byte(`{"functions":[{"$id":"checkout","installationId":"installation","providerRepositoryName":"team/checkout","providerRepositoryPrivate":true,"providerRepositoryPending":true,"providerBranch":"main","providerRootDirectory":"./"}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	local, err := config.LoadLocal(path)
	if err != nil {
		t.Fatal(err)
	}
	context := pushContext{api: client.New(server.URL, "test"), local: local}
	if err := context.materializePendingFunctionRepositories(
		local.ResourceEntries("functions"),
	); err != nil {
		t.Fatal(err)
	}
	reloaded, err := config.LoadLocal(path)
	if err != nil {
		t.Fatal(err)
	}
	entry := reloaded.ResourceEntries("functions")[0]
	if posts != 1 || entry.GetString("providerRepositoryId") != "repository" ||
		entry.GetBool("providerRepositoryPending") {
		t.Fatalf("repository was not materialized: posts=%d entry=%#v", posts, entry)
	}
}

func TestPendingRepositoryIsNotCreatedWithoutDeployment(t *testing.T) {
	vcsPosts := 0
	server := httptest.NewServer(http.HandlerFunc(func(response http.ResponseWriter, request *http.Request) {
		response.Header().Set("content-type", "application/json")
		switch {
		case request.URL.Path == "/functions/runtimes":
			_, _ = response.Write([]byte(`{"runtimes":[{"$id":"node-22"}]}`))
		case strings.Contains(request.URL.Path, "/providerRepositories"):
			vcsPosts++
			response.WriteHeader(http.StatusCreated)
			_, _ = response.Write([]byte(`{"providerRepositoryId":"repository"}`))
		case request.Method == http.MethodGet && request.URL.Path == "/functions/checkout":
			response.WriteHeader(http.StatusNotFound)
			_, _ = response.Write([]byte(`{"message":"not found","code":404}`))
		case request.Method == http.MethodPost && request.URL.Path == "/functions":
			body := jsonx.NewObject()
			if err := json.NewDecoder(request.Body).Decode(body); err != nil {
				t.Errorf("decode settings body: %v", err)
			}
			if _, exists := body.Get("installationId"); exists {
				t.Error("settings-only push sent VCS fields for a pending repository")
			}
			response.WriteHeader(http.StatusCreated)
			_, _ = response.Write([]byte(`{"$id":"checkout"}`))
		case request.Method == http.MethodGet && request.URL.Path == "/proxy/rules":
			_, _ = response.Write([]byte(`{"total":0,"rules":[]}`))
		default:
			t.Errorf("unexpected request: %s %s", request.Method, request.URL.String())
			response.WriteHeader(http.StatusNotFound)
		}
	}))
	defer server.Close()

	preferencesWith(t, fmt.Sprintf(
		`{"current":"test","test":{"endpoint":%q,"key":"secret"}}`, server.URL))
	directory := t.TempDir()
	inDirectory(t, directory)
	path := filepath.Join(directory, config.LocalFileName)
	contents := `{"projectId":"project","functions":[{"$id":"checkout","name":"Checkout","runtime":"node-22","entrypoint":"src/main.js","installationId":"installation","providerRepositoryName":"team/checkout","providerRepositoryPrivate":true,"providerRepositoryPending":true,"providerBranch":"main","providerRootDirectory":"./"}]}`
	if err := os.WriteFile(path, []byte(contents), 0o600); err != nil {
		t.Fatal(err)
	}

	command := &cobra.Command{Use: "push function"}
	command.SetOut(&bytes.Buffer{})
	command.SetErr(&bytes.Buffer{})
	if err := runPushDeployable(command, deployables[0], deployOptions{
		ResourceID: "checkout",
		Code:       false,
	}); err != nil {
		t.Fatal(err)
	}
	if vcsPosts != 0 {
		t.Fatalf("settings-only push created %d repositories", vcsPosts)
	}
	reloaded, err := config.LoadLocal(path)
	if err != nil {
		t.Fatal(err)
	}
	if !reloaded.ResourceEntries("functions")[0].GetBool("providerRepositoryPending") {
		t.Fatal("settings-only push cleared pending repository intent")
	}
}

func TestFunctionPreviewShowsSelectedConfiguration(t *testing.T) {
	buffer := &bytes.Buffer{}
	printFunctionPreview(buffer, functionPreview{
		Name: "Checkout", ID: "checkout", Runtime: "node-22",
		BuildSpecification: "s-2vcpu-2gb", RuntimeSpecification: "s-1vcpu-1gb",
		Public: true, DomainTarget: "edge", Domain: "checkout.appwrite.network",
		Source: "github", InstallationID: "installation", Repository: "team/checkout",
		Branch: "main", RootDirectory: "functions/checkout", SilentMode: true,
		CreateRepository: true, RepositoryPrivate: true,
		Directory: "functions/checkout", EnvironmentFile: ".env",
	})

	for _, wanted := range []string{
		"Function preview", "Checkout", "node-22", "s-2vcpu-2gb", "s-1vcpu-1gb",
		"Public (any)", "Edge network", "https://checkout.appwrite.network",
		"team/checkout (new, private)", "installation", "main", "functions/checkout",
		"Silent", ".env",
	} {
		if !strings.Contains(buffer.String(), wanted) {
			t.Errorf("preview does not contain %q:\n%s", wanted, buffer.String())
		}
	}
}

func TestAvailableFunctionDirectoryAddsNumericSuffix(t *testing.T) {
	parent := t.TempDir()
	for _, name := range []string{"my-function", "my-function-2"} {
		if err := os.Mkdir(filepath.Join(parent, name), 0o755); err != nil {
			t.Fatal(err)
		}
	}

	name, renamed, err := availableFunctionDirectory(parent, "my-function")
	if err != nil {
		t.Fatal(err)
	}
	if name != "my-function-3" || !renamed {
		t.Fatalf("name = %q, renamed = %v", name, renamed)
	}
}

func TestStarterFunctionTemplateKeepsWildcardTagVersion(t *testing.T) {
	server := httptest.NewServer(http.HandlerFunc(func(response http.ResponseWriter, request *http.Request) {
		if request.URL.Path != "/functions/templates/starter" {
			t.Errorf("path = %s", request.URL.Path)
		}
		response.Header().Set("content-type", "application/json")
		_, _ = response.Write([]byte(`{"providerRepositoryId":"templates","providerOwner":"appwrite","providerVersion":"0.3.*","runtimes":[{"name":"bun-1.3","providerRootDirectory":"./bun/starter"}]}`))
	}))
	defer server.Close()

	template, err := getStarterFunctionTemplate(client.New(server.URL, "test"), "bun-1.3")
	if err != nil {
		t.Fatal(err)
	}
	if template.Reference != "0.3.*" || template.ReferenceType != "tag" ||
		template.RootDirectory != "bun/starter" {
		t.Fatalf("template = %#v", template)
	}
}

func TestGitTagFromRemoteOutputSelectsFirstVersionSortedTag(t *testing.T) {
	output := "4eb58cb2\trefs/tags/0.3.1\n7717e63c\trefs/tags/0.3.0\n"
	tag, err := gitTagFromRemoteOutput("0.3.*", output)
	if err != nil {
		t.Fatal(err)
	}
	if tag != "0.3.1" {
		t.Fatalf("tag = %q, want 0.3.1", tag)
	}

	if _, err := gitTagFromRemoteOutput("9.*", ""); err == nil ||
		!strings.Contains(err.Error(), "no git tag matches template version 9.*") {
		t.Fatalf("missing tag error = %v", err)
	}
}

func TestResolveGitTagLeavesConcreteReferenceUnchanged(t *testing.T) {
	tag, err := resolveGitTag(t.TempDir(), "not-a-repository", "0.3.1")
	if err != nil {
		t.Fatal(err)
	}
	if tag != "0.3.1" {
		t.Fatalf("tag = %q, want 0.3.1", tag)
	}
}

func TestRunGitCommandPassesRemoteValuesLiterally(t *testing.T) {
	directory := t.TempDir()
	marker := filepath.Join(directory, "executed")
	value := "0.3.1; touch " + marker
	configPath := filepath.Join(directory, "config")

	if err := runGitCommand(directory, "config", "--file", configPath,
		"template.reference", value); err != nil {
		t.Fatal(err)
	}
	if _, err := os.Stat(marker); !errors.Is(err, os.ErrNotExist) {
		t.Fatalf("shell syntax in argument was executed: %v", err)
	}
	contents, err := os.ReadFile(configPath)
	if err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(string(contents), value) {
		t.Fatalf("config does not contain literal value %q:\n%s", value, contents)
	}
}

func TestValidateRuntimeAndSpecificationChoices(t *testing.T) {
	server := httptest.NewServer(http.HandlerFunc(func(response http.ResponseWriter, request *http.Request) {
		response.Header().Set("content-type", "application/json")
		switch request.URL.Path {
		case "/functions/runtimes":
			_, _ = response.Write([]byte(`{"runtimes":[{"$id":"node-22"}]}`))
		case "/functions/specifications":
			if request.URL.Query().Get("type") != "builds" {
				t.Fatalf("type = %q", request.URL.Query().Get("type"))
			}
			_, _ = response.Write([]byte(`{"specifications":[{"slug":"s-2vcpu-2gb","enabled":true}]}`))
		}
	}))
	defer server.Close()

	api := client.New(server.URL, "test")
	versions, err := listRuntimeVersions(api, "/functions/runtimes")
	if err != nil {
		t.Fatal(err)
	}
	if _, err := validateRuntimeChoice(versions, "node-22"); err != nil {
		t.Fatal(err)
	}
	if _, err := validateRuntimeChoice(versions, "node-26"); err == nil {
		t.Fatal("unavailable runtime accepted")
	}
	if err := validateSpecificationChoice(api, buildSpecifications, "s-2vcpu-2gb"); err != nil {
		t.Fatal(err)
	}
	err = validateSpecificationChoice(api, buildSpecifications, "s-1vcpu-512mb")
	if err == nil {
		t.Fatal("unavailable build specification accepted")
	}
	if !strings.Contains(err.Error(), "Available: s-2vcpu-2gb") {
		t.Errorf("error does not name the available specifications: %v", err)
	}
}

func TestValidatePreviewDomainLabel(t *testing.T) {
	valid := []string{"checkout-api-hl3k", "a", "function-123"}
	for _, value := range valid {
		if err := validatePreviewDomainLabel(value); err != nil {
			t.Errorf("validatePreviewDomainLabel(%q) = %v", value, err)
		}
	}

	invalid := []string{"", "UPPER", "has.dot", "-starts", "ends-", strings.Repeat("a", 64)}
	for _, value := range invalid {
		if err := validatePreviewDomainLabel(value); err == nil {
			t.Errorf("validatePreviewDomainLabel(%q) unexpectedly passed", value)
		}
	}
}

func TestDefaultDomainLabelIsAValidLabelForAKeptID(t *testing.T) {
	directory := SafeDirectoryName("!!!", "MyFunc_1")
	if directory != "MyFunc_1" {
		t.Fatalf("directory = %q, want the id kept as MyFunc_1", directory)
	}

	label := defaultDomainLabel(directory, "ab12")
	if err := validatePreviewDomainLabel(label); err != nil {
		t.Errorf("defaultDomainLabel(%q) = %q, which is rejected: %v", directory, label, err)
	}
	if !strings.HasPrefix(label, "myfunc-1-") {
		t.Errorf("defaultDomainLabel(%q) = %q, want it to start with myfunc-1-", directory, label)
	}
}

func TestDefaultDomainLabelFitsALongName(t *testing.T) {
	for _, directory := range []string{
		strings.Repeat("a", 80),
		strings.Repeat("a", 58) + "-bbbb",
		"",
	} {
		label := defaultDomainLabel(directory, "ab12")
		if err := validatePreviewDomainLabel(label); err != nil {
			t.Errorf("defaultDomainLabel(%q) = %q, which is rejected: %v", directory, label, err)
		}
		if !strings.HasSuffix(label, "-ab12") {
			t.Errorf("defaultDomainLabel(%q) = %q, want the suffix kept", directory, label)
		}
	}
}

func TestFunctionEndpointOptionsShowFullAssignedSuffixes(t *testing.T) {
	options := functionEndpointOptionsFromDomains(
		"https://fra.cloud.appwrite.io/v1",
		[]string{"fra.appwrite.run", "appwrite.network"},
	)
	if len(options) != 2 || options[0].Label != "Region compute (*.fra.appwrite.run)" ||
		options[1].Label != "Edge network (*.appwrite.network)" {
		t.Fatalf("options = %#v", options)
	}
}

func TestRuleDomainsKeepsEdgeGlobalAndRegionalisesCompute(t *testing.T) {
	variables := jsonx.NewObject()
	variables.Set("_APP_DOMAIN_SITES", "stage.appwrite.network")
	variables.Set("_APP_DOMAIN_FUNCTIONS", "ams.stage.appwrite.run")
	context := pushContext{api: client.New("https://fra.cloud.staging.appwrite.io/v1", "test")}

	domains := context.ruleDomains(deployables[0], variables)
	if len(domains) != 2 || domains[0] != "stage.appwrite.network" ||
		domains[1] != "fra.stage.appwrite.run" {
		t.Fatalf("domains = %#v", domains)
	}
}

func TestSelfHostedPushRulesOnTheFunctionsDomain(t *testing.T) {
	domain := ""
	server := httptest.NewServer(http.HandlerFunc(func(response http.ResponseWriter, request *http.Request) {
		response.Header().Set("content-type", "application/json")
		switch {
		case request.Method == http.MethodGet && request.URL.Path == "/functions/runtimes":
			_, _ = response.Write([]byte(`{"runtimes":[{"$id":"node-22"}]}`))
		case request.Method == http.MethodGet && request.URL.Path == "/functions/checkout":
			response.WriteHeader(http.StatusNotFound)
			_, _ = response.Write([]byte(`{"message":"not found","code":404}`))
		case request.Method == http.MethodPost && request.URL.Path == "/functions":
			response.WriteHeader(http.StatusCreated)
			_, _ = response.Write([]byte(`{"$id":"checkout"}`))
		case request.Method == http.MethodGet && request.URL.Path == "/console/variables":
			_, _ = response.Write([]byte(
				`{"_APP_DOMAIN_SITES":"sites.example.com","_APP_DOMAIN_FUNCTIONS":"functions.example.com"}`))
		case request.Method == http.MethodGet && request.URL.Path == "/proxy/rules":
			_, _ = response.Write([]byte(`{"total":0,"rules":[]}`))
		case request.Method == http.MethodPost && request.URL.Path == "/proxy/rules/function":
			body := jsonx.NewObject()
			if err := json.NewDecoder(request.Body).Decode(body); err != nil {
				t.Errorf("decode rule body: %v", err)
			}
			domain = body.GetString("domain")
			response.WriteHeader(http.StatusCreated)
			_, _ = response.Write([]byte(`{"$id":"rule"}`))
		default:
			t.Errorf("unexpected request: %s %s", request.Method, request.URL.String())
			response.WriteHeader(http.StatusNotFound)
		}
	}))
	defer server.Close()

	// A cookie, not a key: ensureDefaultRule reads the domains from the console
	// endpoint, which an API key cannot reach.
	preferencesWith(t, fmt.Sprintf(
		`{"current":"test","test":{"endpoint":%q,"key":"secret","cookie":"a_session_console=session"}}`,
		server.URL))
	directory := t.TempDir()
	inDirectory(t, directory)
	path := filepath.Join(directory, config.LocalFileName)
	contents := `{"projectId":"project","functions":[{"$id":"checkout","name":"Checkout","runtime":"node-22","entrypoint":"src/main.js"}]}`
	if err := os.WriteFile(path, []byte(contents), 0o600); err != nil {
		t.Fatal(err)
	}

	command := &cobra.Command{Use: "push function"}
	command.SetOut(&bytes.Buffer{})
	command.SetErr(&bytes.Buffer{})
	if err := runPushDeployable(command, deployables[0], deployOptions{
		ResourceID: "checkout",
		Code:       false,
	}); err != nil {
		t.Fatal(err)
	}

	if !strings.HasSuffix(domain, ".functions.example.com") {
		t.Fatalf("rule domain = %q", domain)
	}
}

// An API key cannot read /console/variables, which is how a push in CI or on
// an Appwrite Zero project runs. Cloud's domains are fixed, so the site still
// gets its default domain instead of a warning to log in.
func TestCloudPushRulesASiteWithoutAConsoleSession(t *testing.T) {
	domain := ""
	server := httptest.NewTLSServer(http.HandlerFunc(func(response http.ResponseWriter, request *http.Request) {
		response.Header().Set("content-type", "application/json")
		switch {
		case request.Method == http.MethodGet && request.URL.Path == "/v1/sites/runtimes":
			_, _ = response.Write([]byte(`{"runtimes":[{"$id":"node-22"}]}`))
		case request.Method == http.MethodGet && request.URL.Path == "/v1/sites/web":
			response.WriteHeader(http.StatusNotFound)
			_, _ = response.Write([]byte(`{"message":"not found","code":404}`))
		case request.Method == http.MethodPost && request.URL.Path == "/v1/sites":
			response.WriteHeader(http.StatusCreated)
			_, _ = response.Write([]byte(`{"$id":"web"}`))
		case request.Method == http.MethodGet && request.URL.Path == "/v1/console/variables":
			response.WriteHeader(http.StatusUnauthorized)
			_, _ = response.Write([]byte(`{"message":"missing scopes","code":401}`))
		case request.Method == http.MethodGet && request.URL.Path == "/v1/proxy/rules":
			_, _ = response.Write([]byte(`{"total":0,"rules":[]}`))
		case request.Method == http.MethodPost && request.URL.Path == "/v1/proxy/rules/site":
			body := jsonx.NewObject()
			if err := json.NewDecoder(request.Body).Decode(body); err != nil {
				t.Errorf("decode rule body: %v", err)
			}
			domain = body.GetString("domain")
			response.WriteHeader(http.StatusCreated)
			_, _ = response.Write([]byte(`{"$id":"rule"}`))
		default:
			t.Errorf("unexpected request: %s %s", request.Method, request.URL.String())
			response.WriteHeader(http.StatusNotFound)
		}
	}))
	defer server.Close()

	previous := http.DefaultTransport
	transport := previous.(*http.Transport).Clone()
	transport.DialContext = func(ctx context.Context, network, _ string) (net.Conn, error) {
		return (&net.Dialer{}).DialContext(ctx, network, server.Listener.Addr().String())
	}
	transport.TLSClientConfig = &tls.Config{InsecureSkipVerify: true}
	http.DefaultTransport = transport
	t.Cleanup(func() { http.DefaultTransport = previous })

	preferencesWith(t, `{"current":"zero","zero":{"endpoint":"https://fra.cloud.appwrite.io/v1","key":"standard_secret"}}`)
	directory := t.TempDir()
	inDirectory(t, directory)
	path := filepath.Join(directory, config.LocalFileName)
	contents := `{"projectId":"project","endpoint":"https://fra.cloud.appwrite.io/v1","sites":[{"$id":"web","name":"Web","framework":"other","buildRuntime":"node-22","buildCommand":"npm run build","outputDirectory":"dist"}]}`
	if err := os.WriteFile(path, []byte(contents), 0o600); err != nil {
		t.Fatal(err)
	}

	output := &bytes.Buffer{}
	command := &cobra.Command{Use: "push site"}
	command.SetOut(output)
	command.SetErr(output)
	if err := runPushDeployable(command, deployables[1], deployOptions{
		ResourceID: "web",
		Code:       false,
	}); err != nil {
		t.Fatal(err)
	}

	if !strings.HasSuffix(domain, ".appwrite.network") {
		t.Fatalf("rule domain = %q, output:\n%s", domain, output)
	}
}

func TestFunctionDomainForTarget(t *testing.T) {
	domains := []string{"fra.appwrite.run", "appwrite.network"}

	region, err := functionDomainForTarget(domains, "region")
	if err != nil || region != "fra.appwrite.run" {
		t.Fatalf("region = %q, %v", region, err)
	}
	edge, err := functionDomainForTarget(domains, "edge")
	if err != nil || edge != "appwrite.network" {
		t.Fatalf("edge = %q, %v", edge, err)
	}
	if _, err := functionDomainForTarget(domains[:1], "edge"); err == nil {
		t.Fatal("missing edge endpoint unexpectedly passed")
	}
}

func TestPullPreservesPendingTemplateDeploymentState(t *testing.T) {
	path := filepath.Join(t.TempDir(), config.LocalFileName)
	if err := os.WriteFile(path, []byte(`{"functions":[{"$id":"checkout","providerRepositoryName":"team/checkout","providerRepositoryPending":true,"templateRepository":"templates","templateOwner":"appwrite","templateRootDirectory":"node/starter","templateReference":"main","templateReferenceType":"branch"}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	local, err := config.LoadLocal(path)
	if err != nil {
		t.Fatal(err)
	}
	pulled := jsonx.NewObject()
	pulled.Set("$id", "checkout")
	pulled.Set("name", "Checkout")
	preservePendingFunctionTemplate(local, pulled)

	for _, key := range []string{
		"providerRepositoryName", "providerRepositoryPending", "templateRepository",
		"templateOwner", "templateRootDirectory", "templateReference",
		"templateReferenceType",
	} {
		if !pulled.Has(key) {
			t.Errorf("pending key %s was discarded", key)
		}
	}
}

func TestFunctionWriteBodyIncludesVCSButNotDomainIntent(t *testing.T) {
	entry := jsonx.NewObject()
	entry.Set("installationId", "installation")
	entry.Set("providerRepositoryId", "repository")
	entry.Set("providerBranch", "main")
	entry.Set("providerRootDirectory", "functions/api")
	entry.Set("previewDomainTarget", "edge")
	entry.Set("previewDomainLabel", "api")
	entry.Set("providerRepositoryName", "team/api")
	entry.Set("providerRepositoryPending", true)

	body := writeBody(entry, deployables[0].WriteKeys, nil, "functionId", "api")
	if body.GetString("installationId") != "installation" ||
		body.GetString("providerRepositoryId") != "repository" ||
		body.GetString("providerBranch") != "main" {
		t.Fatalf("VCS fields missing from body: %#v", body)
	}
	for _, key := range []string{
		"previewDomainTarget", "providerRepositoryName", "providerRepositoryPending",
	} {
		if _, exists := body.Get(key); exists {
			t.Fatalf("local intent %s leaked into Function API body", key)
		}
	}
}

// A config written before intervals has no `interval`, so it must not be sent:
// the server keeps the interval set elsewhere only when the field is absent.
func TestFunctionWriteBodySendsIntervalOnlyWhenConfigured(t *testing.T) {
	entry := jsonx.NewObject()
	entry.Set("name", "Sync")
	entry.Set("schedule", "")

	body := writeBody(entry, deployables[0].WriteKeys, nil, "", "")
	if _, exists := body.Get("interval"); exists {
		t.Fatalf("interval sent for a config without one: %#v", body)
	}

	entry.Set("interval", 60)
	body = writeBody(entry, deployables[0].WriteKeys, nil, "", "")
	if value, _ := body.Get("interval"); value != 60 {
		t.Fatalf("interval = %#v, want 60", value)
	}
}

func TestPullInfersEdgePreviewDomainAndIgnoresCustomDomain(t *testing.T) {
	server := httptest.NewServer(http.HandlerFunc(func(response http.ResponseWriter, request *http.Request) {
		response.Header().Set("content-type", "application/json")
		_, _ = response.Write([]byte(`{"total":2,"rules":[{"$id":"custom","domain":"api.example.com"},{"$id":"edge","domain":"checkout.appwrite.network"}]}`))
	}))
	defer server.Close()

	function := jsonx.NewObject()
	function.Set("$id", "checkout")
	pull := projectPull{api: client.New(server.URL, "test")}
	pull.addPreviewDomain(function)

	if function.GetString("previewDomainTarget") != "edge" ||
		function.GetString("previewDomainLabel") != "checkout" {
		t.Fatalf("preview domain = %#v", function)
	}
}

func TestPullDoesNotInferIntentFromMultipleManagedDomains(t *testing.T) {
	server := httptest.NewServer(http.HandlerFunc(func(response http.ResponseWriter, _ *http.Request) {
		response.Header().Set("content-type", "application/json")
		_, _ = response.Write([]byte(`{"total":2,"rules":[{"$id":"edge","domain":"checkout.appwrite.network"},{"$id":"region","domain":"checkout.fra.appwrite.run"}]}`))
	}))
	defer server.Close()

	function := jsonx.NewObject()
	function.Set("$id", "checkout")
	pull := projectPull{api: client.New(server.URL, "test")}
	pull.addPreviewDomain(function)
	if function.GetString("previewDomainTarget") != "" ||
		function.GetString("previewDomainLabel") != "" {
		t.Fatalf("ambiguous domain intent was inferred: %#v", function)
	}
}

func TestRemoveOtherPreviewRulesPreservesCustomDomain(t *testing.T) {
	deleted := []string{}
	server := httptest.NewServer(http.HandlerFunc(func(response http.ResponseWriter, request *http.Request) {
		if request.Method == http.MethodDelete {
			deleted = append(deleted, request.URL.Path)
		}
		response.WriteHeader(http.StatusNoContent)
	}))
	defer server.Close()

	custom := jsonx.NewObject()
	custom.Set("$id", "custom")
	custom.Set("domain", "api.example.com")
	old := jsonx.NewObject()
	old.Set("$id", "old-edge")
	old.Set("domain", "old.appwrite.network")
	keep := jsonx.NewObject()
	keep.Set("$id", "keep-region")
	keep.Set("domain", "new.fra.appwrite.run")

	context := pushContext{api: client.New(server.URL, "test")}
	if err := context.removeOtherPreviewRules(
		[]any{custom, old, keep}, "new.fra.appwrite.run",
	); err != nil {
		t.Fatal(err)
	}
	if len(deleted) != 1 || deleted[0] != "/proxy/rules/old-edge" {
		t.Fatalf("deleted = %#v", deleted)
	}
}

func TestCreateGitFunctionDeploymentSeedsTemplateOnce(t *testing.T) {
	path := filepath.Join(t.TempDir(), config.LocalFileName)
	var body map[string]any
	server := httptest.NewServer(http.HandlerFunc(func(response http.ResponseWriter, request *http.Request) {
		if request.URL.Path != "/functions/checkout/deployments/template" {
			t.Errorf("path = %s", request.URL.Path)
		}
		if err := json.NewDecoder(request.Body).Decode(&body); err != nil {
			t.Errorf("decode body: %v", err)
		}
		persisted, err := config.LoadLocal(path)
		if err != nil {
			t.Errorf("load config during request: %v", err)
		} else if persisted.ResourceEntries("functions")[0].GetString("templateRepository") != "" {
			t.Error("template coordinates were not consumed before the request")
		}
		response.Header().Set("content-type", "application/json")
		response.WriteHeader(http.StatusAccepted)
		_, _ = response.Write([]byte(`{"$id":"deployment-1","status":"waiting"}`))
	}))
	defer server.Close()

	contents := `{"projectId":"project","functions":[{"$id":"checkout","templateRepository":"templates","templateOwner":"appwrite","templateRootDirectory":"node/starter","templateReference":"1.0.1","templateReferenceType":"tag"}]}`
	if err := os.WriteFile(path, []byte(contents), 0o600); err != nil {
		t.Fatal(err)
	}
	local, err := config.LoadLocal(path)
	if err != nil {
		t.Fatal(err)
	}
	entry := local.ResourceEntries("functions")[0]
	context := pushContext{api: client.New(server.URL, "test"), local: local}

	deployment, err := context.createGitFunctionDeployment(entry, true)
	if err != nil {
		t.Fatal(err)
	}
	if deployment.GetString("$id") != "deployment-1" {
		t.Fatalf("deployment = %#v", deployment)
	}
	if body["repository"] != "templates" || body["type"] != "tag" || body["activate"] != true {
		t.Fatalf("body = %#v", body)
	}

	reloaded, err := config.LoadLocal(path)
	if err != nil {
		t.Fatal(err)
	}
	persisted := reloaded.ResourceEntries("functions")[0]
	if _, exists := persisted.Get("templateRepository"); exists {
		t.Fatal("one-shot template metadata was not removed")
	}
}

func TestCreateGitFunctionDeploymentUsesBranchAfterSeed(t *testing.T) {
	server := httptest.NewServer(http.HandlerFunc(func(response http.ResponseWriter, request *http.Request) {
		if request.URL.Path != "/functions/checkout/deployments/vcs" {
			t.Errorf("path = %s", request.URL.Path)
		}
		body := jsonx.NewObject()
		if err := json.NewDecoder(request.Body).Decode(body); err != nil {
			t.Errorf("decode body: %v", err)
		}
		if body.GetString("type") != "branch" || body.GetString("reference") != "main" {
			t.Errorf("body = %#v", body)
		}
		response.Header().Set("content-type", "application/json")
		response.WriteHeader(http.StatusAccepted)
		_, _ = response.Write([]byte(`{"$id":"deployment-2","status":"waiting"}`))
	}))
	defer server.Close()

	path := filepath.Join(t.TempDir(), config.LocalFileName)
	if err := os.WriteFile(path, []byte(`{"projectId":"project","functions":[]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	local, err := config.LoadLocal(path)
	if err != nil {
		t.Fatal(err)
	}
	entry := jsonx.NewObject()
	entry.Set("$id", "checkout")
	entry.Set("providerBranch", "main")
	context := pushContext{api: client.New(server.URL, "test"), local: local}

	if _, err := context.createGitFunctionDeployment(entry, true); err != nil {
		t.Fatal(err)
	}
}

func TestTypeScriptNodeRuntimeUsesTypeScriptStarter(t *testing.T) {
	choice := newRuntimeChoice("node-22", "typescript")

	if choice.ID != "node-22" || choice.Directory != "node-typescript" || choice.Language != "node-typescript" ||
		choice.Entrypoint != "dist/main.js" || choice.Commands != "npm install && npm run build" {
		t.Fatalf("unexpected TypeScript runtime choice: %+v", choice)
	}
}
