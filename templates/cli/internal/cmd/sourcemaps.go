//go:build !browser

package cmd

import (
	"bytes"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"net/url"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"sync"

	"github.com/spf13/cobra"

	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/client"
	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/config"
	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/jsonx"
	"github.com/{{ sdk.gitUserName }}/{{ sdk.gitRepoName | caseDash }}/internal/output"
)

const (
	// The API refuses a larger artifact.
	sourceMapSizeLimit   = 12 << 20
	sourceMapConcurrency = 4
	uuidPattern          = `[0-9A-Fa-f]{8}-?[0-9A-Fa-f]{4}-?[0-9A-Fa-f]{4}-?[0-9A-Fa-f]{4}-?[0-9A-Fa-f]{12}`
)

var (
	// The ID is written into a JavaScript string, so only a UUID is read from either file.
	debugIDPattern = regexp.MustCompile(`^` + uuidPattern + `$`)
	debugIDComment = regexp.MustCompile(`(?m)^//# debugId=(` + uuidPattern + `)[ \t]*\r?$`)
	// Only a comment on the last line: the Debug ID goes above it, where it moves no mapped line.
	trailingSourceMappingURL = regexp.MustCompile(`(?m)^//[#@] sourceMappingURL=[^\n]*\s*\z`)
)

// debugIDSnippet registers the file's Debug ID under its stack, the convention
// SDKs read to send debug_meta.images.
const debugIDSnippet = `;!function(){try{var e="undefined"!=typeof globalThis?globalThis:"undefined"!=typeof self?self:{},n=(new e.Error).stack;n&&(e._debugIds=e._debugIds||{},e._debugIds[n]="%s")}catch(e){}}();
`

type injection int

const (
	injectionNoMap injection = iota
	injectionPresent
	injectionAdded
)

type sourceMapFile struct {
	path string
	name string
	size int64
}

type sourceMapUploads struct {
	uploaded  int
	unchanged int
	tooLarge  int
	failed    int
}

// registerErrorsCommands puts `sourcemaps` under the generated `errors`
// service command when the spec has one.
func registerErrorsCommands(root *cobra.Command) {
	var parent *cobra.Command
	for _, child := range root.Commands() {
		if child.Name() == "errors" {
			parent = child
		}
	}
	if parent == nil {
		parent = &cobra.Command{Use: "errors", Short: "Track errors and upload source maps"}
		root.AddCommand(parent)
	}

	sourcemaps := &cobra.Command{
		Use:   "sourcemaps",
		Short: "Map minified JavaScript stack traces to their source",
	}
	sourcemaps.AddCommand(newSourceMapsInjectCommand(), newSourceMapsUploadCommand())
	parent.AddCommand(sourcemaps)
}

func newSourceMapsInjectCommand() *cobra.Command {
	return &cobra.Command{
		Use:   "inject <directory>",
		Short: "Add Debug IDs to built JavaScript files and their source maps",
		Args:  RequiredArgument("<directory>", "The build output directory"),
		RunE: func(command *cobra.Command, args []string) error {
			added, present := 0, 0
			err := filepath.WalkDir(args[0], func(path string, entry fs.DirEntry, err error) error {
				if err != nil {
					return err
				}
				if entry.IsDir() || !strings.HasSuffix(path, ".js") && !strings.HasSuffix(path, ".mjs") {
					return nil
				}

				result, err := injectDebugID(path)
				switch result {
				case injectionAdded:
					added++
				case injectionPresent:
					present++
				}

				return err
			})
			if err != nil {
				return err
			}

			if added+present == 0 {
				output.Warn(command.ErrOrStderr(),
					"No JavaScript file in %s has a source map next to it.", args[0])
				return nil
			}
			output.Success(command.OutOrStdout(),
				"Injected Debug IDs into %d files, %d already had one.", added, present)

			return nil
		},
	}
}

// injectDebugID gives script and its sibling map the same Debug ID. An ID
// already in either file is kept, so a second run changes nothing.
func injectDebugID(script string) (injection, error) {
	mapPath := script + ".map"
	mapContent, err := os.ReadFile(mapPath)
	if errors.Is(err, fs.ErrNotExist) {
		return injectionNoMap, nil
	}
	if err != nil {
		return injectionNoMap, err
	}
	code, err := os.ReadFile(script)
	if err != nil {
		return injectionNoMap, err
	}

	sourceMap := jsonx.NewObject()
	if err := sourceMap.UnmarshalJSON(mapContent); err != nil {
		return injectionNoMap, fmt.Errorf("%s is not a source map: %w", mapPath, err)
	}

	id := sourceMap.GetString("debugId")
	match := debugIDComment.FindSubmatchIndex(code)
	if match != nil {
		id = string(code[match[2]:match[3]])
	}
	if !debugIDPattern.MatchString(id) {
		id = debugIDFor(mapContent)
	}

	if sourceMap.GetString("debugId") != id {
		sourceMap.Set("debugId", id)
		encoded, err := sourceMap.MarshalJSON()
		if err != nil {
			return injectionNoMap, err
		}
		if err := os.WriteFile(mapPath, encoded, 0o644); err != nil {
			return injectionNoMap, err
		}
	}
	registration := fmt.Sprintf(debugIDSnippet, id)
	if match != nil && bytes.Contains(code, []byte(registration)) {
		return injectionPresent, nil
	}

	// The registration goes above an existing ID comment, or else with a new one above the trailing sourceMappingURL.
	body, tail := code, []byte(nil)
	if match != nil {
		body, tail = code[:match[0]], code[match[0]:]
	} else if location := trailingSourceMappingURL.FindIndex(code); location != nil {
		body, tail = code[:location[0]], code[location[0]:]
	}
	var injected bytes.Buffer
	injected.Write(body)
	if len(body) > 0 && body[len(body)-1] != '\n' {
		injected.WriteByte('\n')
	}
	injected.WriteString(registration)
	if match == nil {
		injected.WriteString("//# debugId=" + id + "\n")
	}
	injected.Write(tail)

	return injectionAdded, os.WriteFile(script, injected.Bytes(), 0o644)
}

// debugIDFor derives a version 4 UUID from the map, so rebuilding the same
// output yields the same ID.
func debugIDFor(content []byte) string {
	sum := sha256.Sum256(content)
	sum[6] = sum[6]&0x0f | 0x40
	sum[8] = sum[8]&0x3f | 0x80

	return fmt.Sprintf("%x-%x-%x-%x-%x", sum[0:4], sum[4:6], sum[6:8], sum[8:10], sum[10:16])
}

func newSourceMapsUploadCommand() *cobra.Command {
	var (
		release       string
		urlPrefix     string
		environment   string
		createRelease bool
	)

	command := &cobra.Command{
		Use:   "upload <directory>",
		Short: "Upload the source maps in a build directory to a release",
		Args:  RequiredArgument("<directory>", "The build output directory"),
		RunE: func(command *cobra.Command, args []string) error {
			if release == "" {
				return fmt.Errorf("missing --release -- the release version your events send")
			}

			files, err := collectSourceMaps(args[0], urlPrefix)
			if err != nil {
				return err
			}
			if len(files) == 0 {
				output.Warn(command.ErrOrStderr(), "No source maps found in %s.", args[0])
				return nil
			}

			global, err := preferences()
			if err != nil {
				return err
			}
			local, err := config.LoadOrCreateLocal(config.FindLocalPath())
			if err != nil {
				return err
			}
			api, err := projectAPI(global, local)
			if err != nil {
				return err
			}

			releaseID, err := resolveRelease(api, release, environment, createRelease)
			if err != nil {
				return err
			}

			result, err := uploadSourceMaps(
				output.Synchronized(command.OutOrStdout()), output.Synchronized(command.ErrOrStderr()),
				api, releaseID, files)
			if err != nil {
				return err
			}

			output.Success(command.OutOrStdout(),
				"Release %s: %d uploaded, %d unchanged, %d too large.",
				release, result.uploaded, result.unchanged, result.tooLarge)
			if result.failed > 0 {
				return fmt.Errorf("%d source maps failed to upload", result.failed)
			}

			return nil
		},
	}

	command.Flags().StringVar(&release, "release", "",
		"The release version your events send")
	command.Flags().StringVar(&urlPrefix, "url-prefix", "~/",
		"Prefix of each map's path in the directory: the minified files' URL, or ~/ for any origin")
	command.Flags().StringVar(&environment, "environment", "",
		"The release's environment, when the version exists in more than one")
	command.Flags().BoolVar(&createRelease, "create-release", false,
		"Create the release when it does not exist")

	return command
}

// collectSourceMaps lists the maps under directory with the name each is
// matched by: urlPrefix joined to its path in the directory.
func collectSourceMaps(directory, urlPrefix string) ([]sourceMapFile, error) {
	var files []sourceMapFile
	err := filepath.WalkDir(directory, func(path string, entry fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		if entry.IsDir() || !strings.HasSuffix(path, ".map") {
			return nil
		}
		relative, err := filepath.Rel(directory, path)
		if err != nil {
			return err
		}
		info, err := entry.Info()
		if err != nil {
			return err
		}

		name := filepath.ToSlash(relative)
		if urlPrefix != "" && !strings.HasSuffix(urlPrefix, "/") {
			name = "/" + name
		}
		files = append(files, sourceMapFile{path: path, name: urlPrefix + name, size: info.Size()})

		return nil
	})

	return files, err
}

// resolveRelease finds the release document a version names. Artifacts belong
// to its ID, not to the version events send.
func resolveRelease(api *client.Client, version, environment string, create bool) (string, error) {
	encoded, err := json.Marshal(version)
	if err != nil {
		return "", err
	}
	queries := []string{fmt.Sprintf(`{"method":"equal","attribute":"version","values":[%s]}`, encoded)}
	if environment != "" {
		encoded, err := json.Marshal(environment)
		if err != nil {
			return "", err
		}
		queries = append(queries, fmt.Sprintf(`{"method":"equal","attribute":"environment","values":[%s]}`, encoded))
	}

	releases, err := api.List("/errors/releases", "releases", queries)
	if err != nil {
		return "", err
	}
	switch {
	case len(releases) == 1:
		return releases[0].GetString("$id"), nil
	case len(releases) > 1:
		return "", fmt.Errorf(
			"release %s exists in more than one environment. Pass --environment to pick one", version)
	case !create:
		return "", fmt.Errorf(
			"release %s not found. Pass --create-release to create it", version)
	}

	var created jsonx.Object
	err = api.Call("POST", "/errors/releases", map[string]string{
		"releaseId":   "unique()",
		"version":     version,
		"environment": environment,
	}, &created)
	if err != nil {
		return "", err
	}

	return created.GetString("$id"), nil
}

// uploadSourceMaps uploads each file whose checksum differs from the artifact
// of the same name already in the release.
func uploadSourceMaps(
	out, errOut io.Writer,
	api *client.Client,
	releaseID string,
	files []sourceMapFile,
) (sourceMapUploads, error) {
	path := "/errors/releases/" + url.PathEscape(releaseID) + "/artifacts"

	existing, err := api.List(path, "artifacts", nil)
	if err != nil {
		return sourceMapUploads{}, err
	}
	checksums := make(map[string]string, len(existing))
	for _, artifact := range existing {
		checksums[artifact.GetString("name")] = artifact.GetString("checksum")
	}

	var (
		result sourceMapUploads
		mutex  sync.Mutex
		group  sync.WaitGroup
		slots  = make(chan struct{}, sourceMapConcurrency)
	)
	count := func(counter *int) {
		mutex.Lock()
		*counter++
		mutex.Unlock()
	}

	for _, file := range files {
		if file.size > sourceMapSizeLimit {
			output.Warn(errOut, "Skipped %s: %d bytes is over the 12MB limit.", file.name, file.size)
			result.tooLarge++
			continue
		}

		group.Add(1)
		slots <- struct{}{}
		go func(file sourceMapFile) {
			defer func() {
				<-slots
				group.Done()
			}()

			content, err := os.ReadFile(file.path)
			if err != nil {
				output.Warn(errOut, "Failed to read %s: %s", file.path, err)
				count(&result.failed)
				return
			}
			sum := sha256.Sum256(content)
			if checksums[file.name] == hex.EncodeToString(sum[:]) {
				count(&result.unchanged)
				return
			}

			err = api.Upload(client.UploadPart{
				Path: path,
				Fields: []client.FormField{
					{Name: "name", Value: file.name},
				},
				FileField:     "file",
				FileName:      filepath.Base(file.path),
				ContentType:   "application/json",
				Content:       bytes.NewReader(content),
				ContentLength: int64(len(content)),
			}, nil)
			if err != nil {
				output.Warn(errOut, "Failed to upload %s: %s", file.name, err)
				count(&result.failed)
				return
			}
			output.Log(out, "Uploaded %s", file.name)
			count(&result.uploaded)
		}(file)
	}
	group.Wait()

	return result, nil
}
