# Agents Guide — SDK Generator

This file provides guidance for AI agents (Claude Code and subagents) working in this repository.

## Critical Rules for Agents

### Rule 1: Always regenerate after template edits

Templates are not used directly — they're rendered at generation time. The `examples/` folder is the ground truth for what the generator actually produces. Always regenerate after making template changes.

### Rule 2: New files require `getFiles()` registration

The generator does not auto-discover templates. Every output file must have an explicit entry in the `getFiles(): array` method of the corresponding Language class. Forgetting this means the file silently doesn't get generated.

### Rule 3: Check language inheritance before changing parent templates

| Parent | Children affected |
|--------|------------------|
| `JS` | `Web` |
| `Web` | `Node`, `ReactNative` |
| `Dart` | `Flutter` |
| `Swift` | `Apple` |
| `Kotlin` | `Android` |
| `Go` | `CLI` |

Modifying a parent's template or `getFiles()` affects all children. Regenerate and verify child SDKs too.

**One coupling is not visible in the hierarchy.**

`templates/cli/install.sh.twig` and `templates/cli/install.ps1.twig` build every download
URL from `language.params.npmPackage`. The same parameter names release assets produced
by `.goreleaser.yaml` and consumed by the Scoop manifest and npm platform packages.
Change the asset naming in one place and all four must move together.

Regenerate the CLI after changing any of them:

```bash
php example.php cli
```

### Rule 4: `copy` scope = no Twig processing

Files with `'scope' => 'copy'` are copied verbatim — no variable substitution happens. If your new file needs template variables, use `'scope' => 'default'` (or `service`, `method`, etc.).

### Rule 5: Destination paths are also Twig templates

The `destination` string in each `getFiles()` entry supports Twig expressions and filters:
```php
'destination' => 'src/Services/{{ service.name | caseCamel }}.php',
```

### Rule 6: Never modify lock file templates directly

Lock file templates (`package-lock.json.twig`) contain Twig expressions that get corrupted if you copy a raw lock file over them. Always use the update script:

```bash
./scripts/update-lockfiles.sh all
```

The script strips Twig expressions before running `npm install`, then restores them automatically. Never copy a raw lock file over a lock template or edit one by hand.

### Rule 7: Generated source must already be formatter-clean

A clean generation must already match the target formatter. Do not add a post-generation formatting step or run a formatter to fix generated output in place—the fix belongs in the Twig template.

When you change templates for a language below, regenerate and run that language's check. Child SDKs inherit parent templates — regenerate those too.

- **Go / CLI** — `gofmt`

  ```bash
  php example.php go <platform>
  test -z "$(gofmt -l examples/go)"
  ```

  `CLI` inherits from `Go`. After shared Go template changes:

  ```bash
  php example.php cli
  test -z "$(gofmt -l examples/cli)"
  ```

- **Dart / Flutter** — `dart format`

  ```bash
  rm -rf examples/dart examples/flutter
  php example.php dart <platform>
  (cd examples/dart && dart pub get)
  dart format --output=none --set-exit-if-changed examples/dart
  ```

  `Flutter` inherits from `Dart`. After shared Dart template changes:

  ```bash
  php example.php flutter client
  (cd examples/flutter && flutter pub get)
  dart format --output=none --set-exit-if-changed examples/flutter
  ```

- **Kotlin / Android** — ktlint 1.8.0 (`ktlint_official`)

  ```bash
  rm -rf examples/kotlin examples/android
  php example.php kotlin server
  (cd examples/kotlin && ktlint '**/*.kt' '**/*.kts')
  ```

  `Android` inherits from `Kotlin`. After shared Kotlin template changes:

  ```bash
  php example.php android client
  (cd examples/android && ktlint '**/*.kt' '**/*.kts')
  ```

- **Python** — Black

  ```bash
  rm -rf examples/python
  php example.php python <platform>
  (cd examples/python && find appwrite test -name '*.py' -print0 | xargs -0 python -m black --check)
  (cd examples/python && python -m black --check setup.py)
  ```

- **Ruby** — RuboCop 1.90.0 (Layout cops, 4-space indent)

  ```bash
  rm -rf examples/ruby
  php example.php ruby server
  (cd examples/ruby && rubocop)
  ```

- **PHP** — Pint, PHPStan, and Rector

  ```bash
  rm -rf examples/php
  php example.php php server
  (cd examples/php && composer install)
  (cd examples/php && composer lint && composer analyse && composer refactor)
  ```

- **Rust** — rustfmt 1.88.0

  ```bash
  rm -rf examples/rust
  php example.php rust server
  (cd examples/rust && cargo +1.88.0 fmt --check --all)
  ```

- **C# / Unity** — `dotnet format whitespace` (4-space indent)

  ```bash
  rm -rf examples/dotnet examples/unity
  php example.php dotnet server
  (cd examples/dotnet && dotnet format whitespace --folder --verify-no-changes)
  ```

  `Unity` inherits from `DotNet` and reuses several `templates/dotnet/Package/**` files. After shared .NET template changes:

  ```bash
  php example.php unity client
  (cd examples/unity && dotnet format whitespace --folder --verify-no-changes)
  ```

- **Swift / Apple** — swift-format 6.3 (4-space indent, lineLength 200)

  ```bash
  rm -rf examples/swift examples/apple
  php example.php swift server
  (cd examples/swift && swift-format lint --recursive --strict --configuration .swift-format .)
  ```

  `Apple` inherits from `Swift`. After shared Swift template changes:

  ```bash
  php example.php apple client
  (cd examples/apple && swift-format lint --recursive --strict --configuration .swift-format .)
  ```

- **Web / Node / React Native** — Prettier, ESLint, and tsc

  ```bash
  rm -rf examples/web
  php example.php web <platform>
  (cd examples/web && npm ci && npm run format:check && npm run lint && npm run analyse)
  ```

  Prettier's layout depends on the print width, so a template cannot always know
  whether a construct fits on one line. `src/SDK/Language/Web.php` and
  `src/SDK/Language/JS.php` render the width-sensitive constructs (method
  signatures, union and conditional types, guards, assignments) through helpers
  exposed as Twig filters. Extend those helpers rather than hand-wrapping output
  in a template.

  `Node` and `ReactNative` read several `templates/web/src/**` files directly,
  and both ship the same checks. After shared Web template changes:

  ```bash
  php example.php node server
  (cd examples/node && npm ci && npm run format:check && npm run lint && npm run analyse && npm run test)

  php example.php react-native client
  (cd examples/react-native && npm ci --omit=peer && npm run format:check && npm run lint && npm run analyse)
  ```

## Repository at a Glance

- **Purpose:** Generate Appwrite SDKs and tooling targets for 20+ languages/platforms from Swagger/OpenAPI specs using Twig templates
- **Language:** PHP (generator engine) + Twig (templates)
- **Entry point:** `example.php` — runs generation for all or a specific SDK
- **Output:** `examples/<lang>/` — generated SDK output for local verification. **Not checked in** — `.gitignore` excludes `examples/*`, so it is a scratch area you regenerate, never a diff baseline

```
src/SDK/Language/<Lang>.php   ← Language class: defines files, types, keywords
templates/<lang>/             ← Twig templates for that language
examples/<lang>/              ← Generated SDK output (gitignored; regenerate to verify)
example.php                   ← Entry point: regenerates all SDKs from specs
```

**Supported SDKs:** PHP, Web, Node, CLI, Ruby, Python, Dart, Flutter, React Native, Go, Swift, Apple, DotNet, Android, Kotlin, Unity, REST, GraphQL, Rust, Skills, CursorPlugin, ClaudePlugin, CodexPlugin

## Primary Workflows

### Modifying an Existing SDK Template

1. Edit template(s) in `templates/<lang>/`
2. Regenerate:
   ```bash
   php example.php <lang>
   ```
3. Inspect `examples/<lang>/` to verify the output is correct. `git diff` will **not** show it — `examples/*` is gitignored. To compare before/after, copy `examples/` aside, `git stash -u` your template changes, regenerate, and `diff -r` the two trees. **`-u` matters:** a newly added template is untracked, and a plain `git stash` leaves it in place, so the "before" tree is generated with your change still applied and the comparison shows nothing
4. Run linters and refactor check:
   ```bash
   composer refactor:check
   composer lint-twig
   # or directly
   uvx djLint templates/ --lint
   ```

### Adding a New Template File to an Existing SDK

1. Create the `.twig` file in `templates/<lang>/`
2. **Register it in `src/SDK/Language/<Lang>.php` → `getFiles()` array** — this is mandatory:

```php
public function getFiles(): array
{
    return [
        // ...existing entries...
        [
            'scope'       => 'default',   // default|service|method|definition|requestModel|enum|copy|download
            'destination' => 'path/to/output.ext',
            'template'    => 'lang/path/to/template.twig',
        ],
    ];
}
```

**Scopes:**
- `default` — generated once per SDK (config files, README, main entry point)
- `service` — generated once per API service
- `method` — generated once per service×method combination
- `definition` — generated once per model/definition
- `requestModel` — generated once per request model
- `enum` — generated once per enum
- `copy` — static files copied as-is, no Twig processing
- `download` — generated once per SDK by downloading the URL in `template` to `destination`

3. Regenerate and verify

### Adding a New Language SDK

1. Create `src/SDK/Language/NewLang.php` (extend `Language` or a related language)
2. Implement: `getName()`, `getKeywords()`, `getIdentifierOverrides()`, `getFiles()`, `getTypeName()`, `getParamDefault()`, `getParamExample()`
3. Create `templates/newlang/` and add all Twig files
4. Register all template files in `getFiles()`
5. Add generation block to `example.php`
6. Generate: `php example.php newlang`
7. Inspect `examples/newlang/`

## File Reference Map

| What you want to change | Where to look |
|------------------------|---------------|
| Template for a language | `templates/<lang>/` |
| Which files get generated | `src/SDK/Language/<Lang>.php` → `getFiles()` |
| Type mappings for a language | `src/SDK/Language/<Lang>.php` → `getTypeName()` |
| Available Twig filters | `src/SDK/SDK.php` (around line 62) |
| Vendor extensions the generator reads | `src/SDK/Extension.php` and `src/SDK/Extension/Appwrite.php`; add a case before reading a new key |
| Methods that answer with server-sent events | `Language::isStreamResponse()` (a success response of `text/event-stream`) and the `streamResponse` Twig filter; a language gets them only when its `supportsStreams()` returns `true` |
| Canonical spec parser and DTOs | `utopia-php/openapi` (VCS dependency) |
| SDK grouping and filtering | `src/SDK/SDK.php` |
| Generation orchestration | `src/SDK/SDK.php` → `generate()` |
| Example generation script | `example.php` |
| Generated output for review (gitignored) | `examples/<lang>/` |

## Available SDK Names for `example.php`

Pass as first argument to generate only that SDK:

| Argument | Language class | Output dir |
|----------|---------------|------------|
| `php` | PHP | `examples/php/` |
| `unity` | Unity | `examples/unity/` |
| `web` | Web | `examples/web/` |
| `node` | Node | `examples/node/` |
| `cli` | CLI | `examples/cli/` |
| `ruby` | Ruby | `examples/ruby/` |
| `python` | Python | `examples/python/` |
| `dart` | Dart | `examples/dart/` |
| `flutter` | Flutter | `examples/flutter/` |
| `react-native` | ReactNative | `examples/react-native/` |
| `go` | Go | `examples/go/` |
| `swift` | Swift | `examples/swift/` |
| `apple` | Apple | `examples/apple/` |
| `dotnet` | DotNet | `examples/dotnet/` |
| `rest` | REST | `examples/REST/` |
| `android` | Android | `examples/android/` |
| `kotlin` | Kotlin | `examples/kotlin/` |
| `graphql` | GraphQL | `examples/graphql/` |
| `rust` | Rust | `examples/rust/` |
| `skills` | Skills | `examples/skills/` |
| `cursor-plugin` | CursorPlugin | `examples/cursor-plugin/` |
| `claude-plugin` | ClaudePlugin | `examples/claude-plugin/` |
| `codex-plugin` | CodexPlugin | `examples/codex-plugin/` |
| `zed-extension` | ZedExtension | `examples/zed-extension/` |

## Twig Template Variables by Scope

| Scope | Extra variables available |
|-------|--------------------------|
| All scopes | `spec`, `language`, `sdk` |
| `service` | `+ service` |
| `method` | `+ service`, `method` |
| `definition` | `+ definition` |
| `requestModel` | `+ requestModel` |
| `enum` | `+ enum` |

## Common Pitfalls

- **Silent no-op:** A new `.twig` file with no `getFiles()` entry — generation runs successfully but the file is never created
- **Wrong scope:** Using `default` scope when you need `service` scope means your template can't access `{{ service.name }}`
- **Copy scope surprises:** A `copy`-scoped file with Twig syntax — the syntax is output literally, not rendered
- **Spec fetch failure:** `example.php` requires internet access to fetch the live spec from GitHub; generation fails with an exception if the fetch returns empty. OpenAPI 3 is one canonical document per version and the generator selects the platform from it (`x-appwrite.platforms`); Swagger 2 documents are still per platform:
  ```
  https://raw.githubusercontent.com/appwrite/specs/main/specs/{version}/open-api3-{version}.json
  https://raw.githubusercontent.com/appwrite/specs/main/specs/{version}/swagger2-{version}-{platform}.json
  ```
- **Spec formats:** `example.php` parses every document through `Utopia\OpenAPI\Parser`. OpenAPI 3 is fetched by default; Swagger 2 is also supported. Pass the fetched format as the third argument:
  ```bash
  php example.php <sdk> <platform> swagger2             # use Swagger 2 spec
  SDK_GEN_SPEC_FILE=/path/to/spec.json php example.php  # use a local spec file
  ```
- **Platform mismatch:** Pass the right platform (`console`, `client`, `server`) as second arg — different platforms expose different API services
- **Child language gaps:** Adding a file to a parent's `getFiles()` but the child language needs a different template — child classes can override `getFiles()` to replace or remove entries

## Installing Dependencies

```bash
composer update --ignore-platform-reqs --optimize-autoloader --no-plugins --no-scripts --prefer-dist
```

## Running Tests

Both suites generate from the shared fixture `tests/resources/spec-openapi3.json`. Parser behavior is tested by `utopia-php/openapi` rather than this repository.

- **`tests/generation/`** proves the *shape* of what the generator emits: for every language and platform it generates into `tests/generation/sdks/` and checks the tree against declarative tables. Excluded fixtures must never appear, platform-bound fixtures (`x-appwrite.platforms` on operations, method aliases and security schemes) must appear on their platforms alone, enums must be declared, Go comments must not carry HTML entities. Fixture tokens are single lowercase `zz*` words so they survive every language's identifier casing. No Docker, runs in seconds.
- **`tests/e2e/`** proves *behavior*: `RuntimeTest` takes each runtime from `tests/e2e/Runtime/<Family>.php`, generates into `tests/e2e/sdks/`, builds the SDK in Docker and runs `tests/e2e/languages/<lang>` against the mock API. The output after `Test Started` must equal the runtime's `expected` lines exactly (a driver run by a test framework prints `Test Ended` before the framework's summary, and the comparison stops there), and every command must exit 0. The mock server appends a per-run nonce to each `METHOD:/v1/...:passed` response and records every request in a journal. A response line without the nonce, or one with no matching journaled request, fails the run. The mock server is started and removed by each test (`docker compose down`); after interrupted runs, clean up with `cd mock-server && docker compose down`.
- **`tests/e2e/DriverTest.php`** fails when a driver contains a server response or an expected line as a literal. Drivers print what the SDK returned. A check the driver can only make in-process prints `<name>:passed` or `<name>:failed` from a real comparison.

Put a check where it belongs: something the SDK *does* goes in a language script and the runtime's `expected` lines; something the tree *contains or lacks* goes in a `GenerationTest` table. Do not add unit tests for generator internals that either suite can express.

```bash
vendor/bin/phpunit --testsuite Generation   # every language, no Docker
vendor/bin/phpunit tests/e2e/RuntimeTest.php --filter '@PHP85'  # one runtime e2e (needs Docker)
vendor/bin/phpunit tests/e2e/DriverTest.php tests/e2e/JsonTest.php  # harness checks, no Docker
```

### Parity

`bin/parity` generates every SDK of `tests/parity/matrix.json` from specs pinned by commit, and is the reference for the port to Rust: the Rust generator must produce the same bytes. Each target holds the language, parameters and exclusions a release passes. Add a target when you add an SDK. This repository is public, so the matrix holds published SDKs only; pass a private one with `--matrix`.

```bash
bin/parity baseline                          # every SDK from the newest pinned spec
bin/parity baseline --specs=all --twice      # what CI runs: fails if two runs differ
bin/parity compare rest static --specs=all   # PHP against Rust: fails if any file differs
bin/parity compare filters --specs=all       # the same for what every shared filter returns
bin/parity record server-go --specs=fixture  # every filter call and render as JSON lines
```

The port is in `crates/generator`, and both generators render the same `templates/`. Every language exists in both, so change both: CI compares them on every pull request. Releases still use PHP.

| PHP | Rust |
|-----|------|
| `src/SDK/SDK.php`, what an SDK has of the spec | `crates/generator/src/api.rs` |
| `src/SDK/SDK.php`, filters | `crates/generator/src/filters/shared.rs` |
| `src/SDK/SDK.php`, `validate()` | `crates/generator/src/safety.rs` |
| `src/SDK/SDK.php`, `generate()` | `crates/generator/src/generator.rs` |
| `src/SDK/Language.php` | `crates/generator/src/language.rs`, `subject.rs` and `endpoint.rs` |
| `src/SDK/Language/<Lang>.php` | `crates/generator/src/language/<lang>.rs` |
| `src/SDK/Language/{JS,Web,Node,ReactNative}.php` | `crates/generator/src/language/typescript.rs`; code that breaks over lines is in `typescript/layout.rs` |
| `src/SDK/Language/{Dart,Flutter}.php` | `crates/generator/src/language/dart.rs` |
| `src/SDK/Language/{Kotlin,Android}.php` | `crates/generator/src/language/kotlin.rs`; examples are in `kotlin/syntax.rs` |
| `src/SDK/Language/{Swift,Apple}.php` | `crates/generator/src/language/swift.rs` |
| `src/SDK/Language/{DotNet,Unity}.php` | `crates/generator/src/language/dotnet.rs` |
| `src/SDK/Language/CLI.php`, `Concern/CliCommandSurface.php` | `crates/generator/src/language/cli.rs` and `cli/` |

A new shared filter also gets a line in `templates/parity/`, which `bin/parity compare filters` renders for every operation, schema and name. Format with `cargo fmt -p sdk-generator -p parity` and lint with `cargo clippy -p sdk-generator -p parity --all-targets -- -D warnings`.

If local PHP is missing, is not the required version, or has extension issues, use the matching PHP Docker image as a fallback for that command.

## Pre-Submit Checklist

Before submitting changes that touch templates or language classes:

- [ ] Regenerated the affected SDK(s) with `example.php`
- [ ] Inspected `examples/<lang>/` output looks correct (gitignored — inspect the files directly, `git status` will not list them)
- [ ] Any new template files are listed in `getFiles()` of the language class
- [ ] Any new language class is added to `example.php`
- [ ] Rector check passes (`composer refactor:check`)
- [ ] Twig linter passes (`composer lint-twig`)
- [ ] If a parent language was modified, child SDKs were also checked
- [ ] If `Concern/CliCommandSurface.php` was touched, the CLI was regenerated and its e2e suite run
- [ ] CLI changes compile and pass their tests:
      `cd examples/cli && go build ./... && go vet ./... && go test ./...`
