//go:build !browser

package cmd

import (
	"fmt"
	"os"
	"strings"

	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/app"
	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/auth"
	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/client"
	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/config"
	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/jsonx"
	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/output"
	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/prompt"
	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/sdk"
	"github.com/spf13/cobra"
)

// `pull bucket|team|topic|webhook|analytics` each list a resource, shape it to the config
// schema, and REPLACE the local array. Replace, not merge: the remote is the
// source of truth, so a resource deleted remotely has to disappear locally --
// which is why a removal is confirmed before the write.
//
// `pull collection` and `pull table` live in pulldatabase.go.

// flatResource describes one list-and-replace pull.
type flatResource struct {
	resourceIdentity
	// Keys is the schema order the entry is written in, or nil to store the
	// API response unfiltered.
	Keys []string
	// Optional resources belong to a service not every server runs. A 404 on
	// the list skips the pull, so `pull all` against a server without the
	// service still pulls everything else.
	Optional bool
}

var flatResources = []flatResource{
	{resourceIdentity: bucketIdentity, Keys: config.BucketKeys},
	{
		resourceIdentity: teamIdentity,
		// No Keys, and that is not an oversight. pullTeams() is the one pull
		// that does NOT call filterBySchema, so a pulled team carries
		// $createdAt, $updatedAt, total and prefs into the config. Confirmed
		// against a real project. It is noise in a code-reviewed file and
		// almost certainly unintended, but `pull` output is the contract, so a
		// config already written this way keeps round-tripping.
	},
	{resourceIdentity: topicIdentity, Keys: config.TopicKeys},
	{resourceIdentity: webhookIdentity, Keys: config.WebhookKeys},
	{resourceIdentity: analyticsIdentity, Keys: config.AnalyticsKeys, Optional: true},
}

func newPullCommand() *cobra.Command {
	command := &cobra.Command{
		Use:   "pull",
		Short: "Pull your Appwrite project resources into appwrite.config.json",
		Args:  cobra.NoArgs,
		RunE: func(command *cobra.Command, args []string) error {
			// A bare `pull` runs the same picker `pull all` reaches -- it does
			// not print help. --all takes the everything path, as it does for
			// `push`.
			return runPull(command, pullActions(), app.Flags().All)
		},
	}

	// See newPushCommand: the -a shorthand is local so it cannot collide with a
	// subcommand's own -a.
	command.Flags().BoolVarP(
		app.Flags().AllPointer(), "all", "a", false,
		"Pull every resource in the project")

	for _, resource := range flatResources {
		command.AddCommand(newPullResourceCommand(resource))
	}
	for _, resource := range databaseResources {
		command.AddCommand(newPullDatabaseCommand(resource))
	}
	command.AddCommand(newPullAllCommand())
	command.AddCommand(newPullSettingsCommand())
	for _, resource := range codeResources {
		command.AddCommand(newPullCodeCommand(resource))
	}

	return command
}

func newPullResourceCommand(resource flatResource) *cobra.Command {
	return &cobra.Command{
		Use:     resource.Name,
		Aliases: resource.Aliases,
		Short:   "Pull " + resource.Label + " from your Appwrite project",
		RunE: func(command *cobra.Command, args []string) error {
			return runPullResource(command, resource)
		},
	}
}

func runPullResource(command *cobra.Command, resource flatResource) error {
	out := command.OutOrStdout()

	context, err := newProjectPull()
	if err != nil {
		return err
	}

	output.Log(out, "Fetching %s ...", resource.Label)

	entries, err := context.list(resource)
	if resource.Optional && isNotFound(err) {
		output.Log(out, "This server does not offer %s. Skipping.", resource.Label)

		return nil
	}
	if err != nil {
		return err
	}

	// A resource present locally and absent remotely is about to be deleted
	// from the user's config. That is the one destructive part of a pull, so
	// it is named and confirmed.
	removed := missingLocally(context.local.ResourceEntries(resource.ConfigKey), entries)
	if len(removed) > 0 {
		output.Warn(out,
			"The following %s exist locally but not remotely and will be removed: %s",
			resource.Label, strings.Join(removed, ", "))

		confirmed, err := prompt.New(app.Flags().Force).Confirm(prompt.Question{
			Message: "Continue?",
			Default: false,
			Flag:    "--force",
		})
		if err != nil {
			return err
		}
		if !confirmed {
			output.Log(out, "Pull cancelled.")

			return nil
		}
	}

	for _, entry := range entries {
		output.Log(out, "Pulling %s %s ...", resource.Singular, entry.GetString("name"))
	}

	context.local.ReplaceResource(resource.ConfigKey, entries)
	if err := context.local.Write(); err != nil {
		return err
	}

	output.Success(out, "Successfully pulled %d %s.", len(entries), resource.Label)

	return nil
}

// projectAPI builds a project-scoped client from internal/client.
//
// internal/sdk is the constructor for everything the generated commands do;
// this exists only because `pull` reads console-shaped list endpoints through
// the raw client, and it deliberately applies the SAME rules -- environment
// variable override, the project environment, the project's own endpoint, and
// the session-endpoint guard.
func projectAPI(global *config.Global, local *config.Local) (*client.Client, error) {
	projectID := linkedProjectID(local)
	if projectID == "" {
		return nil, fmt.Errorf(
			"project is not set. Run `%s init project` first", app.ExecutableName)
	}

	session := global.Current()
	if session == nil {
		return nil, ErrNotLoggedIn
	}

	sessionEndpoint := session.GetString(config.PreferenceEndpoint)
	endpoint := sessionEndpoint
	if value := local.Data.GetString("endpoint"); value != "" {
		endpoint = value
	}
	if value := osGetenv(sdk.EnvEndpoint); value != "" {
		endpoint = value
	}
	if !config.EndpointsMatch(endpoint, sessionEndpoint) {
		return nil, endpointMismatchError(endpoint, sessionEndpoint)
	}

	// WithoutResponseFormat is load bearing: with the header the API answers in
	// the pinned version's shape, and newer fields such as buildSpecification
	// and the project settings arrays are absent rather than wrong -- so the
	// output looks plausible and is quietly incomplete.
	api := client.New(endpoint, app.Version).
		WithoutResponseFormat().
		SetProject(projectID).
		SetLocale("en-US")

	// The console project answers a session without a mode, an environment or a
	// key, exactly as sdk.Context.ForProject sends it.
	console := sdk.IsConsole(projectID)
	if !console {
		api.SetEnvironment(linkedEnvironmentID(local))
	}

	switch {
	case session.GetString(config.PreferenceAccessToken) != "":
		token, err := auth.NewAuthenticator(global, app.Version).AccessToken(false)
		if err != nil {
			return nil, err
		}
		api.SetBearer(token)
		if !console {
			api.SetMode(config.ModeAdmin)
		}
	case session.GetString(config.PreferenceCookie) != "":
		api.SetCookie(session.GetString(config.PreferenceCookie))
		if !console {
			api.SetMode(config.ModeAdmin)
		}
	case console && session.GetString(config.PreferenceKey) != "":
		return nil, fmt.Errorf(
			"the console project needs a signed-in session. Run `%s login`; an API key is scoped to one project",
			app.ExecutableName)
	case session.GetString(config.PreferenceKey) != "":
		api.SetKey(session.GetString(config.PreferenceKey)).SetMode(config.ModeDefault)
	default:
		return nil, fmt.Errorf(
			"authentication not found. Run `%s login` or `%s client --key <API_KEY>`",
			app.ExecutableName, app.ExecutableName)
	}

	return api, nil
}

// linkedProjectID is the project `push` and `pull` act on: APPWRITE_PROJECT_ID,
// else the config's.
func linkedProjectID(local *config.Local) string {
	if value := osGetenv(sdk.EnvProjectID); value != "" {
		return value
	}

	return local.Data.GetString("projectId")
}

// linkedEnvironmentID is the environment of that project they act in, or ""
// for the project itself.
func linkedEnvironmentID(local *config.Local) string {
	return sdk.EnvironmentFor(linkedProjectID(local), local)
}

// osGetenv keeps every environment read in this package greppable.
func osGetenv(name string) string { return os.Getenv(name) }

// projectPull is a project client plus the config it writes into.
type projectPull struct {
	api   *client.Client
	local *config.Local
}

func newProjectPull() (*projectPull, error) {
	global, err := preferences()
	if err != nil {
		return nil, err
	}

	local, err := config.LoadLocal(config.FindLocalPath())
	if err != nil {
		return nil, fmt.Errorf(
			"no %s found. Run `%s init project` first: %w",
			config.LocalFileName, app.ExecutableName, err)
	}

	api, err := projectAPI(global, local)
	if err != nil {
		return nil, err
	}

	return &projectPull{api: api, local: local}, nil
}

// probeEmpty issues the limit(1) request made before paging.
//
// Redundant on its face -- the paginated walk would return the same emptiness
// -- but it is part of the contractual request sequence, because a request trace
// is how they are compared. It also lets an empty resource report "No X found"
// without a full page.
func (p *projectPull) probeEmpty(path, wrapper string) (bool, error) {
	var response jsonx.Object
	err := p.api.Call("GET",
		path+"?"+client.EncodeQueries([]string{`{"method":"limit","values":[1]}`}),
		nil, &response)
	if err != nil {
		return false, err
	}

	items, _ := response.Get(wrapper)
	rows, _ := items.([]any)

	return len(rows) == 0, nil
}

// list pages a resource and shapes each entry to the config schema.
func (p *projectPull) list(resource flatResource) ([]*jsonx.Object, error) {
	empty, err := p.probeEmpty(resource.Path, resource.listKey())
	if err != nil {
		return nil, err
	}
	if empty {
		return nil, nil
	}

	rows, err := p.page(resource.Path, resource.listKey(), nil)
	if err != nil {
		return nil, err
	}

	// A nil Keys means "store the API response unfiltered" -- see the teams
	// entry in flatResources.
	if resource.Keys == nil {
		return rows, nil
	}

	shaped := make([]*jsonx.Object, 0, len(rows))
	for _, row := range rows {
		shaped = append(shaped, config.FilterBySchema(row, resource.Keys))
	}

	return shaped, nil
}

// missingLocally names the local entries the remote no longer has.
//
// Reported by name where there is one, falling back to the id -- an entry with
// no name would otherwise be listed as an empty string.
func missingLocally(local, remote []*jsonx.Object) []string {
	present := make(map[string]bool, len(remote))
	for _, entry := range remote {
		present[entry.GetString("$id")] = true
	}

	var removed []string
	for _, entry := range local {
		id := entry.GetString("$id")
		if present[id] {
			continue
		}

		label := entry.GetString("name")
		if label == "" {
			label = id
		}
		removed = append(removed, label)
	}

	return removed
}
