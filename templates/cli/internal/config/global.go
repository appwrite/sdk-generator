package config

import (
	"net/url"
	"os"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
)

// Preference keys stored in prefs.json. The names are contractual: the same
// file is read and written by any installed build.
const (
	PreferenceCurrent      = "current"
	PreferenceEndpoint     = "endpoint"
	PreferenceEmail        = "email"
	PreferenceSelfSigned   = "selfSigned"
	PreferenceCookie       = "cookie"
	PreferenceProject      = "project"
	PreferenceKey          = "key"
	PreferenceLocale       = "locale"
	PreferenceMode         = "mode"
	PreferenceAccessToken  = "accessToken"
	PreferenceRefreshToken = "refreshToken"
	PreferenceTokenExpiry  = "tokenExpiry"
	PreferenceClientID     = "clientId"
)

// DefaultEndpoint is used when a session records none.
const DefaultEndpoint = "https://cloud.appwrite.io/v1"

const (
	ModeAdmin      = "admin"
	ModeDefault    = "default"
	ProjectConsole = "console"
)

// ignoredAttributes are top-level keys in prefs.json that are settings rather
// than sessions. Everything else at the top level is a session ID.
var ignoredAttributes = map[string]bool{
	PreferenceCurrent:      true,
	PreferenceSelfSigned:   true,
	PreferenceEndpoint:     true,
	PreferenceCookie:       true,
	PreferenceProject:      true,
	PreferenceKey:          true,
	PreferenceLocale:       true,
	PreferenceMode:         true,
	PreferenceAccessToken:  true,
	PreferenceRefreshToken: true,
	PreferenceTokenExpiry:  true,
	PreferenceClientID:     true,
}

// Global is the user-level preferences file, `prefs.json` in GlobalDirectory.
type Global struct {
	path string
	data *Object
}

// Session is one stored login.
type Session struct {
	ID       string
	Endpoint string
	Email    string
}

// GlobalPath returns the default preferences path for the current user.
func GlobalPath(executableName string) (string, error) {
	directory, err := GlobalDirectory(executableName)
	if err != nil {
		return "", err
	}

	return filepath.Join(directory, "prefs.json"), nil
}

func GlobalDirectory(executableName string) (string, error) {
	home, err := homeDir()
	if err != nil {
		return "", err
	}

	legacy := filepath.Join(home, "."+executableName)
	if info, err := os.Stat(legacy); err == nil && info.IsDir() {
		return legacy, nil
	}

	if xdg := os.Getenv("XDG_CONFIG_HOME"); filepath.IsAbs(xdg) {
		return filepath.Join(xdg, executableName), nil
	}

	return legacy, nil
}

// LoadGlobal reads the preferences file. A missing or unparseable file yields
// empty preferences rather than an error, so a corrupt file never blocks
// `login`.
func LoadGlobal(path string) *Global {
	global := &Global{path: path, data: NewObject()}

	contents, err := os.ReadFile(path)
	if err != nil {
		return global
	}

	parsed := NewObject()
	if err := parsed.UnmarshalJSON(contents); err != nil {
		return global
	}
	global.data = parsed

	return global
}

// Path returns the file backing these preferences.
func (g *Global) Path() string {
	return g.path
}

// Write persists preferences, creating the directory if needed.
//
// 0600 on the file and 0700 on the directory, because this holds access and
// refresh tokens. The directory is tightened explicitly: MkdirAll leaves an
// existing one alone, and an upgrading user may have it at 0755. The file needs
// no fix-up -- the atomic write renames a fresh 0600 file into place.
func (g *Global) Write() error {
	directory := filepath.Dir(g.path)
	if err := os.MkdirAll(directory, 0o700); err != nil {
		return err
	}

	// Best-effort: the directory may predate this CLI and belong to someone else,
	// and failing to tighten it is not a reason to refuse to save a session --
	// which would leave the user unable to log in at all.
	_ = os.Chmod(directory, 0o700)

	encoded, err := Marshal(g.data)
	if err != nil {
		return err
	}

	return writeFileAtomically(g.path, encoded, 0o600)
}

// CurrentSessionID returns the active session ID, or "" if none is set.
func (g *Global) CurrentSessionID() string {
	return g.data.GetString(PreferenceCurrent)
}

// SetCurrentSessionID marks a session active.
func (g *Global) SetCurrentSessionID(id string) {
	g.data.Set(PreferenceCurrent, id)
}

// SessionIDs lists stored session IDs in file order.
func (g *Global) SessionIDs() []string {
	ids := []string{}
	for _, key := range g.data.Keys() {
		if !ignoredAttributes[key] {
			ids = append(ids, key)
		}
	}

	return ids
}

// Session returns one stored session.
func (g *Global) Session(id string) (Session, bool) {
	entry := g.data.GetObject(id)
	if entry == nil {
		return Session{}, false
	}

	return Session{
		ID:       id,
		Endpoint: entry.GetString(PreferenceEndpoint),
		Email:    entry.GetString(PreferenceEmail),
	}, true
}

// SessionData returns the raw stored values for one session, or nil when the
// session does not exist.
func (g *Global) SessionData(id string) *Object {
	if id == "" {
		return nil
	}

	return g.data.GetObject(id)
}

// Current returns the active session's stored values.
func (g *Global) Current() *Object {
	id := g.CurrentSessionID()
	if id == "" {
		return nil
	}

	return g.data.GetObject(id)
}

// CurrentValue reads one field from the active session.
func (g *Global) CurrentValue(key string) string {
	current := g.Current()
	if current == nil {
		return ""
	}

	return current.GetString(key)
}

// CurrentBool reads a boolean field off the active session.
//
// The value is written by `client --self-signed` as a real JSON boolean, but a
// prefs.json edited by hand, or written by an older build that stored whatever
// the user typed, can hold the string "true" instead. Both are accepted,
// because rejecting the string form would silently disable a setting the user
// believes is on.
func (g *Global) CurrentBool(key string) bool {
	return PreferenceBool(g.Current(), key)
}

func PreferenceBool(session *Object, key string) bool {
	if session == nil {
		return false
	}

	value, ok := session.Get(key)
	if !ok {
		return false
	}

	switch typed := value.(type) {
	case bool:
		return typed
	case string:
		parsed, err := strconv.ParseBool(typed)

		return err == nil && parsed
	default:
		return false
	}
}

// SetCurrentValue writes one field on the active session, creating the session
// entry if it does not exist yet.
func (g *Global) SetCurrentValue(key string, value any) {
	id := g.CurrentSessionID()
	if id == "" {
		return
	}
	current := g.data.GetObject(id)
	if current == nil {
		current = NewObject()
		g.data.Set(id, current)
	}
	current.Set(key, value)
}

// AddSession stores a session and makes it current.
func (g *Global) AddSession(id string, values *Object) {
	g.data.Set(id, values)
	g.SetCurrentSessionID(id)
}

// DeleteSession removes a session. When it was the active one, the `current`
// pointer is moved to another session if any remain, so the file is never left
// pointing at a session that no longer exists.
func (g *Global) DeleteSession(id string) {
	g.data.Delete(id)

	if g.CurrentSessionID() != id {
		return
	}

	remaining := g.SessionIDs()
	if len(remaining) == 0 {
		g.data.Delete(PreferenceCurrent)

		return
	}
	g.SetCurrentSessionID(remaining[0])
}

// Cloud region codes and their endpoint hostnames.
//
// Hardcoded rather than derived from the spec: this list decides which
// endpoints count as Cloud, and deriving it would let a spec change silently
// reclassify a user's endpoint.
var (
	cloudRegionCodes = map[string]bool{
		"fra": true, "nyc": true, "syd": true, "sfo": true, "sgp": true, "tor": true,
	}
	cloudBaseHostnames = map[string]bool{
		"cloud.appwrite.io":         true,
		"cloud.staging.appwrite.io": true,
	}
)

// CloudRegions lists the Cloud region codes in order.
func CloudRegions() []string {
	regions := make([]string, 0, len(cloudRegionCodes))
	for region := range cloudRegionCodes {
		regions = append(regions, region)
	}
	slices.Sort(regions)

	return regions
}

// IsCloudRegion reports whether code names a Cloud region.
func IsCloudRegion(code string) bool {
	return cloudRegionCodes[code]
}

// baseCloudHostname strips a regional prefix such as `fra.` from a Cloud
// hostname, returning "" when the host is not Appwrite Cloud.
//
// Only a single label, and only a known region code: matching on suffix alone
// would treat any `*.cloud.appwrite.io` host as Cloud, including one an attacker
// controls, and let a session stored for real Cloud be selected for it. Go's URL
// parser does not lower-case hostnames, hence the explicit fold.
func baseCloudHostname(hostname string) string {
	hostname = strings.ToLower(hostname)
	if cloudBaseHostnames[hostname] {
		return hostname
	}

	region, base, found := strings.Cut(hostname, ".")
	if !found {
		return ""
	}
	if cloudBaseHostnames[base] && cloudRegionCodes[region] {
		return base
	}

	return ""
}

// CloudBaseHost returns the Appwrite Cloud base hostname behind an endpoint,
// and false when the endpoint is self-hosted.
//
// Exported so callers that need to build a regional URL do not re-derive the
// region rules and drift from baseCloudHostname().
func CloudBaseHost(endpoint string) (string, bool) {
	parsed, err := url.Parse(endpoint)
	if err != nil || parsed.Hostname() == "" {
		return "", false
	}
	base := baseCloudHostname(parsed.Hostname())

	return base, base != ""
}

// NormalizeCloudConsoleEndpoint collapses a regional Cloud endpoint onto its
// base host, leaving self-hosted endpoints untouched.
func NormalizeCloudConsoleEndpoint(endpoint string) string {
	parsed, err := url.Parse(endpoint)
	if err != nil || parsed.Hostname() == "" {
		return endpoint
	}

	base := baseCloudHostname(parsed.Hostname())
	if base == "" {
		return endpoint
	}

	return "https://" + base + "/v1"
}

// RegionalEndpoint prefixes the base host of a Cloud endpoint with a region,
// whichever region the endpoint already named.
func RegionalEndpoint(endpoint, region string) string {
	normalized := NormalizeCloudConsoleEndpoint(endpoint)

	parsed, err := url.Parse(normalized)
	if err != nil {
		return normalized
	}
	parsed.Host = region + "." + parsed.Host

	return strings.TrimSuffix(parsed.String(), "/")
}

// CloudConsoleURL returns the console origin behind a Cloud endpoint, and false
// when the endpoint is self-hosted. The console is served from the base host
// without its `cloud.` label: appwrite.io, or staging.appwrite.io.
func CloudConsoleURL(endpoint string) (string, bool) {
	base, cloud := CloudBaseHost(endpoint)
	if !cloud {
		return "", false
	}

	return "https://" + strings.TrimPrefix(base, "cloud."), true
}

// IsCloudLoginEndpoint reports whether an endpoint signs in through the browser
// rather than with an email and a password. localhost is treated as
// self-hosted, since there is no feature-flag registry here to say otherwise.
func IsCloudLoginEndpoint(endpoint string) bool {
	parsed, err := url.Parse(endpoint)
	if err != nil {
		return false
	}

	return strings.HasSuffix(parsed.Hostname(), ".appwrite.io")
}

// IsRegionalCloudEndpoint reports whether an endpoint names a Cloud REGION,
// like fra.cloud.appwrite.io, rather than the base host.
func IsRegionalCloudEndpoint(endpoint string) bool {
	parsed, err := url.Parse(endpoint)
	if err != nil || parsed.Hostname() == "" {
		return false
	}

	base := baseCloudHostname(parsed.Hostname())

	return base != "" && base != parsed.Hostname()
}

// EndpointRegion returns the region a Cloud endpoint names, or "" when it is the
// base host or self-hosted.
func EndpointRegion(endpoint string) string {
	if !IsRegionalCloudEndpoint(endpoint) {
		return ""
	}
	parsed, err := url.Parse(endpoint)
	if err != nil {
		return ""
	}
	region, _, _ := strings.Cut(strings.ToLower(parsed.Hostname()), ".")

	return region
}

// EndpointsMatch compares two endpoints for session matching, normalising
// regional Cloud hosts and ignoring trailing slashes.
func EndpointsMatch(a, b string) bool {
	trim := func(value string) string {
		return strings.TrimRight(NormalizeCloudConsoleEndpoint(value), "/")
	}

	return trim(a) == trim(b)
}

// LegacyEmail marks a session recovered from the pre-sessions prefs format,
// where there was no email to record.
const LegacyEmail = "legacy"

// MigrateLegacySession lifts a pre-sessions prefs.json -- a single endpoint and
// cookie at the top level -- into the sessions array, reporting whether it
// changed anything. Without it, a user upgrading from an older CLI is told they
// are logged out.
//
// Both keys have to be present: a bare endpoint is what `client --endpoint`
// writes before anyone signs in.
func (g *Global) MigrateLegacySession(id string) bool {
	if !g.data.Has(PreferenceEndpoint) || !g.data.Has(PreferenceCookie) {
		return false
	}

	session := NewObject()
	session.Set(PreferenceEndpoint, g.data.GetString(PreferenceEndpoint))
	session.Set(PreferenceCookie, g.data.GetString(PreferenceCookie))
	session.Set(PreferenceEmail, LegacyEmail)

	// AddSession makes it current, which is what migrate() does by calling
	// setCurrentSession -- a legacy prefs.json has exactly one login, so there is
	// nothing else it could switch to.
	g.AddSession(id, session)
	g.data.Delete(PreferenceEndpoint)
	g.data.Delete(PreferenceCookie)

	return true
}
