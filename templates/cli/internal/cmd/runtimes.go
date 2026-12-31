//go:build !browser

package cmd

import (
	"fmt"
	"io"
	"strings"

	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/app"
	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/client"
	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/config"
	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/jsonx"
	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/output"
	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/prompt"
)

const runtimeStageSupported = "supported"

// runtimeVersion is one entry of `GET /functions/runtimes` or `/sites/runtimes`.
// A server without lifecycle stages sends no stage or dates, which reads as
// supported.
type runtimeVersion struct {
	ID           string `json:"$id"`
	Name         string `json:"name"`
	Stage        string `json:"stage"`
	DeprecatedAt string `json:"deprecatedAt"`
	FrozenAt     string `json:"frozenAt"`
	MigratedAt   string `json:"migratedAt"`
	RemovedAt    string `json:"removedAt"`
	Replacement  string `json:"replacement"`
}

func (r runtimeVersion) stage() string {
	if r.Stage == "" {
		return runtimeStageSupported
	}

	return r.Stage
}

// lifecycle is the stage with its scheduled dates, or "" for a version that is
// supported with nothing scheduled.
func (r runtimeVersion) lifecycle() string {
	migrated := "migrated"
	if r.Replacement != "" {
		migrated += " to " + r.Replacement
	}

	var dates []string
	for _, date := range [][2]string{
		{"deprecated", r.DeprecatedAt},
		{"frozen", r.FrozenAt},
		{migrated, r.MigratedAt},
		{"removed", r.RemovedAt},
	} {
		if date[1] == "" {
			continue
		}
		day, _, _ := strings.Cut(date[1], "T")
		dates = append(dates, date[0]+" on "+day)
	}

	if len(dates) == 0 {
		if r.stage() == runtimeStageSupported {
			return ""
		}

		return r.stage()
	}

	return r.stage() + " (" + strings.Join(dates, ", ") + ")"
}

func listRuntimeVersions(api *client.Client, path string) ([]runtimeVersion, error) {
	var response struct {
		Runtimes []runtimeVersion `json:"runtimes"`
	}
	if err := api.Call("GET", path, nil, &response); err != nil {
		return nil, err
	}

	return response.Runtimes, nil
}

func findRuntimeVersion(versions []runtimeVersion, id string) (runtimeVersion, bool) {
	for _, version := range versions {
		if version.ID == id {
			return version, true
		}
	}

	return runtimeVersion{}, false
}

// supersedes reports whether remote is where a resource on local was moved:
// local's replacement, or a supported version of the same runtime once local
// is past supported or no longer listed. Pushing local back over it would undo
// Appwrite's migration, or fail once the server refuses retired versions.
func supersedes(versions []runtimeVersion, local, remote string) bool {
	if versions == nil || remote == "" || local == remote {
		return false
	}

	target, listed := findRuntimeVersion(versions, remote)
	if !listed {
		return false
	}

	current, known := findRuntimeVersion(versions, local)
	if known && current.stage() == runtimeStageSupported {
		return false
	}
	if known && current.Replacement == remote {
		return true
	}

	return target.stage() == runtimeStageSupported &&
		config.Function{Runtime: local}.RuntimeName() == config.Function{Runtime: remote}.RuntimeName()
}

// reconcileRuntimes checks every entry's runtime against the server's list
// before anything is sent. A resource Appwrite moved to a newer runtime is not
// pushed back to the old one: the user is offered the new one for the config,
// and a refusal keeps the server's runtime for this push.
//
// It returns the remotes it fetched, keyed by id, for the change table.
func (c *pushContext) reconcileRuntimes(
	out io.Writer,
	resource deployable,
	entries []*jsonx.Object,
) (map[string]*jsonx.Object, error) {
	remotes := map[string]*jsonx.Object{}

	// A server that predates the list (sites) or fails to answer leaves the
	// runtime to the API to validate, as before.
	versions, err := listRuntimeVersions(c.api, resource.RuntimesPath)
	if err != nil {
		versions = nil
	}

	changed := false
	for _, entry := range entries {
		id := entry.GetString("$id")
		name := entry.GetString("name")
		if name == "" {
			name = id
		}
		label := capitalizeFirst(resource.Singular) + " " + name

		local := entry.GetString(resource.RuntimeKey)
		remoteRuntime := ""
		if remote, err := c.fetchResource(resource, id); err == nil {
			remotes[id] = remote
			remoteRuntime = remote.GetString(resource.RuntimeKey)
		}

		if supersedes(versions, local, remoteRuntime) {
			reason := "which this server no longer offers"
			if version, known := findRuntimeVersion(versions, local); known {
				reason = "which is " + version.lifecycle()
			}
			output.Warn(out, "%s runs %s, but %s has %s, %s.",
				label, remoteRuntime, config.LocalFileName, local, reason)

			adopt, err := c.prompter.Confirm(prompt.Question{
				Message: fmt.Sprintf("Update %s of %s to %s in %s?",
					resource.RuntimeKey, name, remoteRuntime, config.LocalFileName),
				Default: true,
				Flag:    "--force",
			})
			if err != nil {
				return nil, err
			}

			if adopt {
				entry.Set(resource.RuntimeKey, remoteRuntime)
				c.local.UpsertByID(resource.ConfigKey, entry)
				changed = true
			} else {
				if c.heldRuntimes == nil {
					c.heldRuntimes = map[string]bool{}
				}
				c.heldRuntimes[id] = true
				remotes[id].Set(resource.RuntimeKey, local)
				output.Warn(out, "%s keeps %s on the server. This push does not change its %s.",
					label, remoteRuntime, resource.RuntimeKey)
			}
			local = remoteRuntime
		}

		if versions == nil || local == "" {
			continue
		}

		version, listed := findRuntimeVersion(versions, local)
		switch {
		case !listed && local == remoteRuntime:
			output.Warn(out, "%s uses %s, which this server no longer offers.", label, local)
		case !listed:
			return nil, fmt.Errorf("%s: %s %s is not available on this server. "+
				"Run '%s %s list-runtimes' to see the ones that are",
				label, resource.RuntimeKey, local, app.ExecutableName, resource.ConfigKey)
		case version.lifecycle() != "":
			output.Warn(out, "%s uses %s, which is %s.", label, local, version.lifecycle())
		}
	}

	if !changed {
		return remotes, nil
	}

	return remotes, c.local.Write()
}

// runtimeOptionLabel names a version in a runtime prompt, with its stage when
// it is past supported.
func runtimeOptionLabel(version runtimeVersion) string {
	label := fmt.Sprintf("%s (%s)", version.Name, version.ID)
	if version.stage() != runtimeStageSupported {
		label += " - " + version.stage()
	}

	return label
}
