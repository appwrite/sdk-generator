package cmd

import (
	"bytes"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"os"
	"strings"
	"testing"

	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/client"
	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/config"
	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/jsonx"
	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/prompt"
	"github.com/spf13/cobra"
)

const runtimeCatalog = `{"total":3,"runtimes":[
	{"$id":"node-18.0","name":"Node.js","stage":"migrated","deprecatedAt":"2026-12-22T00:00:00.000+00:00","frozenAt":"2027-02-28T00:00:00.000+00:00","migratedAt":"2027-04-30T00:00:00.000+00:00","removedAt":null,"replacement":"node-26"},
	{"$id":"node-22","name":"Node.js","stage":"supported","deprecatedAt":"2027-10-01T00:00:00.000+00:00","frozenAt":null,"migratedAt":null,"removedAt":null,"replacement":"node-26"},
	{"$id":"node-26","name":"Node.js","stage":"supported","deprecatedAt":null,"frozenAt":null,"migratedAt":null,"removedAt":null,"replacement":null}
]}`

// runtimeServer answers as a server whose resource `checkout` runs
// remoteRuntime, or does not exist when it is "", and records every PUT body.
func runtimeServer(t *testing.T, resource deployable, remoteRuntime string, puts *[]*jsonx.Object) *httptest.Server {
	t.Helper()

	item := resource.Path + "/checkout"
	server := httptest.NewServer(http.HandlerFunc(func(response http.ResponseWriter, request *http.Request) {
		response.Header().Set("content-type", "application/json")
		switch {
		case request.URL.Path == resource.RuntimesPath:
			_, _ = response.Write([]byte(runtimeCatalog))
		case request.URL.Path == item && request.Method == http.MethodGet && remoteRuntime == "":
			response.WriteHeader(http.StatusNotFound)
			_, _ = response.Write([]byte(`{"message":"not found","code":404}`))
		case request.URL.Path == item && request.Method == http.MethodGet:
			_, _ = response.Write([]byte(`{"$id":"checkout","name":"Checkout","framework":"other","` +
				resource.RuntimeKey + `":"` + remoteRuntime + `"}`))
		case request.URL.Path == item && request.Method == http.MethodPut:
			body := jsonx.NewObject()
			if err := json.NewDecoder(request.Body).Decode(body); err != nil {
				t.Errorf("decode update body: %v", err)
			}
			*puts = append(*puts, body)
			_, _ = response.Write([]byte(`{"$id":"checkout"}`))
		case request.URL.Path == "/proxy/rules":
			_, _ = response.Write([]byte(`{"total":1,"rules":[{"$id":"rule"}]}`))
		default:
			t.Errorf("unexpected request: %s %s", request.Method, request.URL.String())
			response.WriteHeader(http.StatusNotFound)
		}
	}))
	t.Cleanup(server.Close)

	return server
}

func runtimeConfig(t *testing.T, resource deployable, runtime string) *config.Local {
	t.Helper()

	return loadConfig(t, `{"projectId":"project","`+resource.ConfigKey+`":[{"$id":"checkout","name":"Checkout",`+
		`"framework":"other","buildCommand":"npm run build","entrypoint":"src/main.js","`+
		resource.RuntimeKey+`":"`+runtime+`"}]}`)
}

func migrateQuestion(resource deployable) string {
	return "Update " + resource.RuntimeKey + " of Checkout to node-26 in appwrite.config.json?"
}

func TestPushAdoptsTheRuntimeAppwriteMigratedTo(t *testing.T) {
	for _, resource := range deployables {
		t.Run(resource.Name, func(t *testing.T) {
			var puts []*jsonx.Object
			server := runtimeServer(t, resource, "node-26", &puts)
			local := runtimeConfig(t, resource, "node-18.0")
			prompter := &prompt.Scripted{Confirms: map[string]bool{migrateQuestion(resource): true}}
			context := &pushContext{api: client.New(server.URL, "test"), local: local, prompter: prompter}

			var out bytes.Buffer
			entries := local.ResourceEntries(resource.ConfigKey)
			remotes, err := context.reconcileRuntimes(&out, resource, entries)
			if err != nil {
				t.Fatal(err)
			}

			if len(prompter.Asked) != 1 || prompter.Asked[0] != migrateQuestion(resource) {
				t.Fatalf("asked = %v, want the config update offered", prompter.Asked)
			}
			if !strings.Contains(out.String(), capitalizeFirst(resource.Singular)+
				" Checkout runs node-26, but appwrite.config.json has node-18.0, "+
				"which is migrated (deprecated on 2026-12-22, frozen on 2027-02-28, migrated to node-26 on 2027-04-30).") {
				t.Errorf("output does not explain the migration:\n%s", out.String())
			}

			contents, err := os.ReadFile(local.Path())
			if err != nil {
				t.Fatal(err)
			}
			if !strings.Contains(string(contents), `"`+resource.RuntimeKey+`": "node-26"`) {
				t.Errorf("config was not updated:\n%s", contents)
			}
			if changes := fieldChanges(entries[0], remotes["checkout"], []string{resource.RuntimeKey}, nil); len(changes) != 0 {
				t.Errorf("change table still shows %v", changes)
			}
		})
	}
}

func TestPushDeclinedMigrationLeavesTheServerRuntime(t *testing.T) {
	for _, resource := range deployables {
		t.Run(resource.Name, func(t *testing.T) {
			var puts []*jsonx.Object
			server := runtimeServer(t, resource, "node-26", &puts)
			local := runtimeConfig(t, resource, "node-18.0")
			prompter := &prompt.Scripted{Confirms: map[string]bool{migrateQuestion(resource): false}}
			context := &pushContext{api: client.New(server.URL, "test"), local: local, prompter: prompter}

			var out bytes.Buffer
			entries := local.ResourceEntries(resource.ConfigKey)
			remotes, err := context.reconcileRuntimes(&out, resource, entries)
			if err != nil {
				t.Fatal(err)
			}
			if changes := fieldChanges(entries[0], remotes["checkout"], []string{resource.RuntimeKey}, nil); len(changes) != 0 {
				t.Errorf("change table promises a runtime change the push will not make: %v", changes)
			}

			command := &cobra.Command{}
			command.SetOut(&out)
			command.SetErr(&out)
			summary := pushSummary{}
			context.pushDeployable(command, resource, entries[0], deployRun{}, &summary)

			if len(summary.Failed) != 0 {
				t.Fatalf("push failed: %v\n%s", summary.Failed, out.String())
			}
			if len(puts) != 1 {
				t.Fatalf("updates = %d, want 1", len(puts))
			}
			if runtime, sent := puts[0].Get(resource.RuntimeKey); sent {
				t.Errorf("update sent %s %v, reverting the migration", resource.RuntimeKey, runtime)
			}

			contents, err := os.ReadFile(local.Path())
			if err != nil {
				t.Fatal(err)
			}
			if !strings.Contains(string(contents), `"`+resource.RuntimeKey+`":"node-18.0"`) {
				t.Errorf("declined update changed the config:\n%s", contents)
			}
		})
	}
}

// A runtime the user chose to change is pushed: only a move to the version
// Appwrite migrates to is questioned.
func TestPushSendsADeliberateRuntimeChange(t *testing.T) {
	var puts []*jsonx.Object
	server := runtimeServer(t, deployables[0], "node-22", &puts)
	local := runtimeConfig(t, deployables[0], "node-26")
	prompter := &prompt.Scripted{}
	context := &pushContext{api: client.New(server.URL, "test"), local: local, prompter: prompter}

	var out bytes.Buffer
	entries := local.ResourceEntries("functions")
	if _, err := context.reconcileRuntimes(&out, deployables[0], entries); err != nil {
		t.Fatal(err)
	}
	if len(prompter.Asked) != 0 {
		t.Fatalf("asked = %v, want no question", prompter.Asked)
	}

	command := &cobra.Command{}
	command.SetOut(&out)
	summary := pushSummary{}
	context.pushDeployable(command, deployables[0], entries[0], deployRun{}, &summary)

	if len(summary.Failed) != 0 {
		t.Fatalf("push failed: %v\n%s", summary.Failed, out.String())
	}
	if len(puts) != 1 || puts[0].GetString("runtime") != "node-26" {
		t.Errorf("updates = %v, want runtime node-26 sent", puts)
	}
}

func TestPushRefusesARuntimeTheServerDoesNotList(t *testing.T) {
	var puts []*jsonx.Object
	server := runtimeServer(t, deployables[0], "", &puts)
	local := runtimeConfig(t, deployables[0], "node-24")
	context := &pushContext{api: client.New(server.URL, "test"), local: local, prompter: &prompt.Scripted{}}

	var out bytes.Buffer
	_, err := context.reconcileRuntimes(&out, deployables[0], local.ResourceEntries("functions"))
	if err == nil || !strings.Contains(err.Error(), "runtime node-24 is not available on this server") {
		t.Fatalf("err = %v, want the unlisted runtime refused", err)
	}
}

func TestPushShowsTheScheduleOfAnAnnouncedRuntime(t *testing.T) {
	var puts []*jsonx.Object
	server := runtimeServer(t, deployables[0], "node-22", &puts)
	local := runtimeConfig(t, deployables[0], "node-22")
	context := &pushContext{api: client.New(server.URL, "test"), local: local, prompter: &prompt.Scripted{}}

	var out bytes.Buffer
	if _, err := context.reconcileRuntimes(&out, deployables[0], local.ResourceEntries("functions")); err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(out.String(), "Function Checkout uses node-22, which is supported (deprecated on 2027-10-01).") {
		t.Errorf("output does not show the schedule:\n%s", out.String())
	}
}

func TestRuntimeLabelsNameTheStage(t *testing.T) {
	var response struct {
		Runtimes []runtimeVersion `json:"runtimes"`
	}
	if err := json.Unmarshal([]byte(runtimeCatalog), &response); err != nil {
		t.Fatal(err)
	}

	want := []string{"Node.js (node-18.0) - migrated", "Node.js (node-22)", "Node.js (node-26)"}
	for index, version := range response.Runtimes {
		if got := runtimeOptionLabel(version); got != want[index] {
			t.Errorf("label = %q, want %q", got, want[index])
		}
	}
}
