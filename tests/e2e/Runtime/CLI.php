<?php

declare(strict_types=1);

namespace Tests\E2E\Runtime;

use Appwrite\SDK\Language;
use Appwrite\SDK\Language\Go;
use Tests\E2E\Dependency;
use Tests\E2E\Output;
use Tests\E2E\Runtime;

final class CLI
{
    private const string IDENTITY = 'x-sdk-name: Command Line; x-sdk-platform: console; x-sdk-language: cli; x-sdk-version: 0.0.1';

    /**
     * @return iterable<string, Runtime>
     */
    public static function runtimes(): iterable
    {
        yield 'CLIGo127' => new Runtime(
            directory: 'cli',
            language: new Language\CLI()->setExecutableName('appwrite')->setSdkPath('../sdk-for-go'),
            name: 'cli',
            platform: 'server',
            header: 'cli',
            build: [
                'docker run --rm -v $(pwd):/app -w /app/tests/e2e/sdks/cli golang:1.27 go mod tidy',
                // -buildvcs=false: the tree is generated inside this repository, and in
                // CI the checkout and the container disagree on ownership, so the git
                // stamp fails with "dubious ownership". Linux only.
                'docker run --rm -v $(pwd):/app -w /app/tests/e2e/sdks/cli golang:1.27 go build -buildvcs=false -ldflags=-X=github.com/repoowner/reponame/internal/app.Version=0.0.1 -o appwrite .',
                'docker run --rm -v $(pwd):/app -w /app/tests/e2e/sdks/cli golang:1.27 go test ./internal/...',
                // `run function` shells out to docker; the static client from the
                // official image runs in the golang one.
                'docker run --rm -v $(pwd):/app docker:28-cli '
                    . 'sh -c \'mkdir -p /app/tests/e2e/sdks/docker && cp /usr/local/bin/docker /app/tests/e2e/sdks/docker/\'',
            ],
            // The second pass runs `run function` against the host's Docker. It
            // mounts the checkout at its host path, because the CLI bind-mounts
            // the function directory by that path, and joins the host network,
            // because the runtime is published on the host's loopback.
            command: 'docker run --network="mockapi" --rm -v $(pwd):/app -w /app/tests/e2e/languages/cli '
                . 'golang:1.27 go run .'
                . ' && docker run --network=host --rm -v /var/run/docker.sock:/var/run/docker.sock '
                . '-v $(pwd)/tests/e2e/sdks/docker/docker:/usr/local/bin/docker '
                . '-v $(pwd):$(pwd) -w $(pwd)/tests/e2e/languages/cli '
                . 'golang:1.27 go run . run-function',
            expected: [
                ...Output::FOO_RESPONSES,
                ...Output::BAR_RESPONSES,
                ...Output::UPLOAD_RESPONSE,
                ...Output::UPLOAD_RESPONSE,
                ...Output::CLI_HEADERS_RESPONSES,
                ...Output::CLI_STREAM_RESPONSES,
                'CLI_CONFIG_VALIDATION:passed',
                'CLI_TYPES_DEPENDENCIES:passed',
                'CLI_INIT_APNS:passed',
                'CLI_INIT_APNS_APPLE:passed',
                'CLI_UNICODE_IGNORE_DEPLOYMENT:passed',
                'CLI_CONFORMANCE:passed',
                'CLI_RUN_FUNCTION_HOT_SWAP:passed',
            ],
            dependencies: [self::sdk()],
            identity: self::IDENTITY,
        );

        yield 'CLIWasm' => new Runtime(
            directory: 'cli-wasm',
            language: new Language\CLI()->setExecutableName('appwrite')->setSdkPath('../sdk-for-go'),
            name: 'cli',
            platform: 'server',
            header: 'cli',
            build: [
                'docker run --rm -v $(pwd):/app -w /app/tests/e2e/sdks/cli-wasm golang:1.27 go mod tidy',
                // `browser` selects the reduced command surface; GOOS selects js adapters.
                'docker run --rm -v $(pwd):/app -w /app/tests/e2e/sdks/cli-wasm -e GOOS=js -e GOARCH=wasm '
                    . 'golang:1.27 go build -tags browser -buildvcs=false -ldflags=-X=github.com/repoowner/reponame/internal/app.Version=0.0.1 -o appwrite.wasm .',
                'docker run --rm -v $(pwd):/app -w /app/tests/e2e/sdks/cli-wasm golang:1.27 '
                    . 'sh -c \'cp "$(go env GOROOT)/lib/wasm/wasm_exec.js" wasm_exec.js\'',
            ],
            command: 'docker run --network="mockapi" --rm -v $(pwd):/app -w /app/tests/e2e/languages/cli-wasm '
                . 'node:24 node harness.mjs',
            expected: [
                ...Output::FOO_RESPONSES,
                ...Output::BAR_RESPONSES,
                ...Output::UPLOAD_RESPONSE,
                ...Output::UPLOAD_RESPONSE,
                ...Output::CLI_HEADERS_RESPONSES,
                'CLI_CONFORMANCE:passed',
            ],
            dependencies: [self::sdk()],
            identity: self::IDENTITY,
        );

        yield 'CLIWasmBrowser' => new Runtime(
            directory: 'cli-wasm-browser',
            language: new Language\CLI()->setExecutableName('appwrite')->setSdkPath('../sdk-for-go'),
            name: 'cli',
            platform: 'server',
            header: 'cli',
            build: [
                'docker run --rm -v $(pwd):/app -w /app/tests/e2e/sdks/cli-wasm-browser golang:1.27 go mod tidy',
                'docker run --rm -v $(pwd):/app -w /app/tests/e2e/sdks/cli-wasm-browser -e GOOS=js -e GOARCH=wasm '
                    . 'golang:1.27 go build -tags browser -buildvcs=false -ldflags=-X=github.com/repoowner/reponame/internal/app.Version=0.0.1 -o appwrite.wasm .',
                'docker run --rm -v $(pwd):/app -w /app/tests/e2e/sdks/cli-wasm-browser golang:1.27 '
                    . 'sh -c \'cp "$(go env GOROOT)/lib/wasm/wasm_exec.js" wasm_exec.js\'',
                // The image ships the browsers, not the client library. package.json pins
                // playwright to the image's version: a playwright newer than its browsers
                // refuses to launch them, and that failure reads as a broken test rather
                // than a mismatched pair.
                'docker run --rm -v $(pwd):/app -w /app/tests/e2e/languages/cli-wasm-browser '
                    . 'mcr.microsoft.com/playwright:v1.62.0-noble npm ci',
            ],
            // --ipc=host is Playwright's own recommendation: Chromium's default shared
            // memory in a container is too small and it crashes rendering large pages.
            // The browser is launched with --no-sandbox in the driver, so no extra
            // privileges are needed here.
            command: 'docker run --rm --ipc=host -v $(pwd):/app -w /app/tests/e2e/languages/cli-wasm-browser '
                . 'mcr.microsoft.com/playwright:v1.62.0-noble node driver.mjs',
            expected: [
                'ok   a page with no HOME and no filesystem gets a product error, not an environment one',
                'ok   without a session the CLI reaches the API and renders its 401',
                'ok   an httpOnly session cookie authenticates a same-origin request',
                'ok   the session cookie is invisible to the page that just used it',
                'ok   js.fetch:credentials carries the session cross-origin',
                'ok   the fixture served three CLI requests',
                'ok   the same-origin API received the session cookie',
                'ok   the cross-origin API received the session cookie',
                'ok   every request carried the project header',
                'ok   the js.fetch:credentials instruction never reached the wire',
                'ok   the sdk headers survive the browser fetch',
                'BROWSER_CONFORMANCE:passed',
            ],
            reachesServer: false,
            dependencies: [self::sdk()],
            identity: self::IDENTITY,
        );
    }

    private static function sdk(): Dependency
    {
        return new Dependency(
            directory: 'sdk-for-go',
            language: new Go(),
            owner: 'appwrite',
            repository: 'sdk-for-go',
            version: '7.0.0',
        );
    }
}
