//go:build !browser

package cmd

import (
	"errors"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/sigstore/sigstore-go/pkg/fulcio/certificate"
	"github.com/sigstore/sigstore-go/pkg/root"
	"github.com/sigstore/sigstore-go/pkg/testing/ca"
	"github.com/sigstore/sigstore-go/pkg/verify"
)

const signedManifest = "5f4dcc3b5aa765d61d8327deb882cf99a1b2c3d4e5f60718293a4b5c6d7e8f90  appwrite-cli-linux-x64\n"

// A checksums.txt that goreleaser's own release workflow signed with
// `cosign sign-blob --bundle`, the same shape publish.yml produces, recorded
// with the production Sigstore trusted root.
const (
	recordedReleaseDirectory = "testdata/releasesignature"
	recordedReleaseSubject   = "https://github.com/goreleaser/goreleaser/.github/workflows/release.yml@refs/tags/v2.20.6"
	recordedReleaseTag       = "v2.20.6"
	recordedReleaseTrigger   = "push"
)

func newVirtualSigstore(t *testing.T) *ca.VirtualSigstore {
	t.Helper()

	virtualSigstore, err := ca.NewVirtualSigstore()
	if err != nil {
		t.Fatalf("cannot create a virtual Sigstore: %v", err)
	}

	return virtualSigstore
}

func signManifest(t *testing.T, virtualSigstore *ca.VirtualSigstore, identity, issuer string) *ca.TestEntity {
	t.Helper()

	entity, err := virtualSigstore.Sign(identity, issuer, []byte(signedManifest))
	if err != nil {
		t.Fatalf("cannot sign the manifest: %v", err)
	}

	return entity
}

// The virtual Sigstore issues certificates without embedded SCTs, so the
// identity policy is exercised through a verifier that drops only that
// requirement. TestTheProductionVerifierRequiresSCTs pins it back on.
func newVirtualVerifier(t *testing.T, virtualSigstore *ca.VirtualSigstore) *verify.Verifier {
	t.Helper()

	verifier, err := verify.NewVerifier(virtualSigstore,
		verify.WithTransparencyLog(1),
		verify.WithObserverTimestamps(1))
	if err != nil {
		t.Fatalf("cannot create a verifier: %v", err)
	}

	return verifier
}

// virtualReleaseIdentity is the production identity for version without its
// Fulcio extensions, which the virtual Sigstore cannot put in a certificate.
// The recorded release bundle covers the extensions.
func virtualReleaseIdentity(t *testing.T, version string) verify.CertificateIdentity {
	t.Helper()

	identity, err := releaseCertificateIdentity(version)
	if err != nil {
		t.Fatalf("releaseCertificateIdentity(%q): %v", version, err)
	}
	identity.Extensions = certificate.Extensions{}

	return identity
}

func readRecordedRelease(t *testing.T, name string) []byte {
	t.Helper()

	contents, err := os.ReadFile(filepath.Join(recordedReleaseDirectory, name))
	if err != nil {
		t.Fatalf("cannot read the recorded release %s: %v", name, err)
	}

	return contents
}

func recordedTrustedRoot(t *testing.T) *root.TrustedRoot {
	t.Helper()

	trusted, err := root.NewTrustedRootFromJSON(readRecordedRelease(t, "trusted_root.json"))
	if err != nil {
		t.Fatalf("cannot load the recorded trusted root: %v", err)
	}

	return trusted
}

func TestReleaseSigningIdentityIsThePublishWorkflowAtTheBareTag(t *testing.T) {
	want := repositoryURL + "/.github/workflows/publish.yml@refs/tags/25.1.0"

	for _, version := range []string{"25.1.0", "v25.1.0"} {
		if got := releaseSigningIdentity(version); got != want {
			t.Errorf("releaseSigningIdentity(%q) = %q, want %q", version, got, want)
		}
	}
}

func TestReleaseCertificateIdentityPinsThePublishWorkflowRun(t *testing.T) {
	want := certificate.Extensions{
		SourceRepositoryRef: "refs/tags/25.1.0",
		BuildTrigger:        "release",
		RunnerEnvironment:   "github-hosted",
	}

	for _, version := range []string{"25.1.0", "v25.1.0"} {
		identity, err := releaseCertificateIdentity(version)
		if err != nil {
			t.Fatalf("releaseCertificateIdentity(%q): %v", version, err)
		}
		if got := identity.SubjectAlternativeName.SubjectAlternativeName; got != releaseSigningIdentity("25.1.0") {
			t.Errorf("%s: subject = %q, want %q", version, got, releaseSigningIdentity("25.1.0"))
		}
		if got := identity.Issuer.Issuer; got != releaseSigningIssuer {
			t.Errorf("%s: issuer = %q, want %q", version, got, releaseSigningIssuer)
		}
		if identity.Extensions != want {
			t.Errorf("%s: extensions = %+v, want %+v", version, identity.Extensions, want)
		}
	}
}

func TestReleaseSigningIdentityMatchesTheReleaseRepository(t *testing.T) {
	if !strings.HasPrefix(releasesPageURL, repositoryURL+"/") {
		t.Errorf("releases page %q is not under the signing repository %q", releasesPageURL, repositoryURL)
	}
}

func TestSignedChecksumsVerify(t *testing.T) {
	virtualSigstore := newVirtualSigstore(t)
	entity := signManifest(t, virtualSigstore, releaseSigningIdentity("25.1.0"), releaseSigningIssuer)

	for _, version := range []string{"25.1.0", "v25.1.0"} {
		err := verifySignedChecksums(newVirtualVerifier(t, virtualSigstore), entity, []byte(signedManifest), virtualReleaseIdentity(t, version))
		if err != nil {
			t.Errorf("a manifest signed by the release workflow for %s was rejected: %v", version, err)
		}
	}
}

func TestSignedChecksumsRejectTheWrongSigner(t *testing.T) {
	tests := []struct {
		name     string
		identity string
		issuer   string
	}{
		{
			name:     "another release replayed",
			identity: releaseSigningIdentity("25.0.0"),
			issuer:   releaseSigningIssuer,
		},
		{
			name:     "a prerelease of the same version",
			identity: releaseSigningIdentity("25.1.0-rc.1"),
			issuer:   releaseSigningIssuer,
		},
		{
			name:     "another repository",
			identity: "https://github.com/someone/else/.github/workflows/publish.yml@refs/tags/25.1.0",
			issuer:   releaseSigningIssuer,
		},
		{
			name:     "another workflow",
			identity: repositoryURL + "/.github/workflows/ci.yml@refs/tags/25.1.0",
			issuer:   releaseSigningIssuer,
		},
		{
			name:     "a branch instead of the tag",
			identity: repositoryURL + "/.github/workflows/publish.yml@refs/heads/25.1.0",
			issuer:   releaseSigningIssuer,
		},
		{
			name:     "another issuer",
			identity: releaseSigningIdentity("25.1.0"),
			issuer:   "https://accounts.google.com",
		},
	}

	for _, test := range tests {
		t.Run(test.name, func(t *testing.T) {
			virtualSigstore := newVirtualSigstore(t)
			entity := signManifest(t, virtualSigstore, test.identity, test.issuer)

			err := verifySignedChecksums(newVirtualVerifier(t, virtualSigstore), entity, []byte(signedManifest), virtualReleaseIdentity(t, "25.1.0"))
			if err == nil {
				t.Fatalf("a manifest signed by %s (%s) verified as the 25.1.0 release", test.identity, test.issuer)
			}
		})
	}
}

func TestSignedChecksumsRejectATamperedManifest(t *testing.T) {
	virtualSigstore := newVirtualSigstore(t)
	entity := signManifest(t, virtualSigstore, releaseSigningIdentity("25.1.0"), releaseSigningIssuer)
	tampered := strings.Replace(signedManifest, "5f4d", "0000", 1)

	err := verifySignedChecksums(newVirtualVerifier(t, virtualSigstore), entity, []byte(tampered), virtualReleaseIdentity(t, "25.1.0"))
	if err == nil {
		t.Fatal("a manifest altered after signing verified")
	}
}

func TestTheProductionVerifierRequiresSCTs(t *testing.T) {
	virtualSigstore := newVirtualSigstore(t)
	entity := signManifest(t, virtualSigstore, releaseSigningIdentity("25.1.0"), releaseSigningIssuer)

	verifier, err := newChecksumsVerifier(virtualSigstore)
	if err != nil {
		t.Fatalf("newChecksumsVerifier: %v", err)
	}

	err = verifySignedChecksums(verifier, entity, []byte(signedManifest), virtualReleaseIdentity(t, "25.1.0"))
	if err == nil {
		t.Fatal("a certificate without signed certificate timestamps verified")
	}
	if !strings.Contains(err.Error(), "signed certificate timestamp") {
		t.Errorf("rejected for something other than the missing SCT: %v", err)
	}
}

func TestChecksumsSignatureRejectsAMissingOrInvalidBundle(t *testing.T) {
	tests := []struct {
		name   string
		bundle []byte
	}{
		{name: "missing", bundle: nil},
		{name: "empty", bundle: []byte("")},
		{name: "not JSON", bundle: []byte("<html>Not Found</html>")},
		{name: "empty object", bundle: []byte("{}")},
		{name: "unsupported media type", bundle: []byte(`{"mediaType":"application/json"}`)},
	}

	for _, test := range tests {
		t.Run(test.name, func(t *testing.T) {
			err := verifyChecksumsSignature([]byte(signedManifest), test.bundle, virtualReleaseIdentity(t, "25.1.0"), newVirtualSigstore(t))
			if err == nil {
				t.Fatal("verified without a usable signature bundle")
			}
			if !strings.Contains(err.Error(), checksumsSignatureAsset) {
				t.Errorf("the error does not name %s: %v", checksumsSignatureAsset, err)
			}
		})
	}
}

func TestARecordedReleaseBundleVerifies(t *testing.T) {
	identity, err := workflowCertificateIdentity(recordedReleaseSubject, recordedReleaseTag, recordedReleaseTrigger)
	if err != nil {
		t.Fatalf("workflowCertificateIdentity: %v", err)
	}

	err = verifyChecksumsSignature(
		readRecordedRelease(t, checksumsAsset),
		readRecordedRelease(t, checksumsSignatureAsset),
		identity,
		recordedTrustedRoot(t))
	if err != nil {
		t.Fatalf("a real release bundle failed the production verifier: %v", err)
	}
}

func TestARecordedReleaseBundleRejectsAnotherSigner(t *testing.T) {
	tests := []struct {
		name    string
		subject string
		tag     string
		trigger string
	}{
		{
			name:    "another release",
			subject: strings.Replace(recordedReleaseSubject, recordedReleaseTag, "v2.20.5", 1),
			tag:     recordedReleaseTag,
			trigger: recordedReleaseTrigger,
		},
		{
			name:    "another workflow",
			subject: strings.Replace(recordedReleaseSubject, "release.yml", "publish.yml", 1),
			tag:     recordedReleaseTag,
			trigger: recordedReleaseTrigger,
		},
		{
			name:    "another source ref",
			subject: recordedReleaseSubject,
			tag:     "v2.20.5",
			trigger: recordedReleaseTrigger,
		},
		{
			name:    "the trigger publish.yml runs on",
			subject: recordedReleaseSubject,
			tag:     recordedReleaseTag,
			trigger: releaseWorkflowTrigger,
		},
	}

	for _, test := range tests {
		t.Run(test.name, func(t *testing.T) {
			identity, err := workflowCertificateIdentity(test.subject, test.tag, test.trigger)
			if err != nil {
				t.Fatalf("workflowCertificateIdentity: %v", err)
			}

			err = verifyChecksumsSignature(
				readRecordedRelease(t, checksumsAsset),
				readRecordedRelease(t, checksumsSignatureAsset),
				identity,
				recordedTrustedRoot(t))
			if err == nil {
				t.Fatalf("the recorded bundle verified as %s (%s, %s)", test.subject, test.tag, test.trigger)
			}
		})
	}
}

func TestARecordedReleaseBundleRejectsATamperedManifest(t *testing.T) {
	identity, err := workflowCertificateIdentity(recordedReleaseSubject, recordedReleaseTag, recordedReleaseTrigger)
	if err != nil {
		t.Fatalf("workflowCertificateIdentity: %v", err)
	}
	tampered := append(readRecordedRelease(t, checksumsAsset), []byte("0000  extra\n")...)

	err = verifyChecksumsSignature(tampered, readRecordedRelease(t, checksumsSignatureAsset), identity, recordedTrustedRoot(t))
	if err == nil {
		t.Fatal("a manifest altered after signing verified")
	}
}

func TestDownloadReportsAMissingAsset(t *testing.T) {
	tests := []struct {
		name    string
		status  int
		missing bool
	}{
		{name: "not found", status: http.StatusNotFound, missing: true},
		{name: "server error", status: http.StatusInternalServerError, missing: false},
	}

	for _, test := range tests {
		t.Run(test.name, func(t *testing.T) {
			server := httptest.NewServer(http.HandlerFunc(func(writer http.ResponseWriter, request *http.Request) {
				writer.WriteHeader(test.status)
			}))
			defer server.Close()

			_, err := downloadAll(server.URL + "/" + checksumsSignatureAsset)
			if err == nil {
				t.Fatalf("a %d response downloaded", test.status)
			}
			if got := errors.Is(err, errReleaseAssetMissing); got != test.missing {
				t.Errorf("errors.Is(err, errReleaseAssetMissing) = %v, want %v: %v", got, test.missing, err)
			}
		})
	}
}
