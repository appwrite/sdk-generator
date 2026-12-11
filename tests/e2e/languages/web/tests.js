const playwright = require('playwright');
const handler = require('serve-handler');
const http = require('http');
const path = require('path');
const fs = require('fs');
const os = require('os');
const { exit } = require('process');

const server = http.createServer((request, response) => {
    return handler(request, response, { public: path.join(__dirname, '..', '..') })
});

const log = message => {
    if (message.type() == 'log') {
        console.log(message);
    }
};

// Bundles `Client` + `Foo` from the published ESM build the way an app does
// (installed package, bare import, package.json read by the resolver) and
// prints the modules the bundle kept.
async function treeShake() {
    const sdk = path.join(__dirname, '..', '..', 'sdks', 'web');
    const { rollup } = require(path.join(sdk, 'node_modules', 'rollup'));
    const { nodeResolve } = require(path.join(sdk, 'node_modules', '@rollup', 'plugin-node-resolve'));
    const commonjs = require(path.join(sdk, 'node_modules', '@rollup', 'plugin-commonjs'));
    const { name } = JSON.parse(fs.readFileSync(path.join(sdk, 'package.json'), 'utf8'));

    const app = fs.mkdtempSync(path.join(os.tmpdir(), 'treeshake-'));
    fs.mkdirSync(path.join(app, 'node_modules', path.dirname(name)), { recursive: true });
    fs.symlinkSync(sdk, path.join(app, 'node_modules', name), 'dir');
    fs.writeFileSync(path.join(app, 'entry.js'), [
        `import { Client, Foo } from '${name}';`,
        `export const foo = new Foo(new Client());`,
    ].join('\n'));

    const bundle = await rollup({
        input: path.join(app, 'entry.js'),
        plugins: [nodeResolve({ browser: true, preferBuiltins: false }), commonjs()],
        onwarn: () => {},
    });
    const { output } = await bundle.generate({ format: 'es' });
    await bundle.close();
    fs.rmSync(app, { recursive: true, force: true });

    const esm = path.join(fs.realpathSync(sdk), 'dist', 'esm') + path.sep;
    const modules = new Set();
    const packages = new Set();
    for (const [id, module] of Object.entries(output[0].modules)) {
        if (module.renderedLength === 0) {
            continue;
        }
        if (id.startsWith(esm)) {
            modules.add(id.slice(esm.length).split(path.sep).join('/'));
        } else if (id.includes('node_modules')) {
            packages.add(id.split(`node_modules${path.sep}`).pop().split(path.sep)[0]);
        }
    }
    console.log(`Tree-shaken SDK modules: ${[...modules].sort().join(', ')}`);
    console.log(`Tree-shaken dependencies: ${[...packages].sort().join(', ')}`);
}

server.listen(3000, async () => {
    console.log('Test Started');
    const browser = await playwright[process.env.BROWSER].launch({
        args: [
            '--allow-insecure-localhost',
            '--disable-web-security',
        ]
    });
    const context = await browser.newContext();
    try {
        const page = await context.newPage();
        page.on('console', log);
        await page.goto('http://localhost:3000/languages/web/');
        await page.setInputFiles('#file', path.join(__dirname, '/../../../resources/file.png'));
        await page.setInputFiles('#file2', path.join(__dirname, '/../../../resources/large_file.mp4'));
        await page.click('#start');
        await page.waitForFunction(() => window.indexDone === true, null, { timeout: 30000 }).catch(error => console.log(`Index did not finish: ${error}`));
        await page.close();

        const modulePage = await context.newPage();
        modulePage.on('console', log);
        let mqttRequests = 0;
        modulePage.on('request', request => {
            if (/chunks\/mqtt/.test(request.url())) {
                mqttRequests++;
            }
        });
        await modulePage.goto('http://localhost:3000/languages/web/module.html');
        await modulePage.waitForFunction(() => window.moduleDone === true, null, { timeout: 15000 });
        await modulePage.waitForLoadState('networkidle');
        console.log(`MQTT chunks requested: ${mqttRequests}`);

        await treeShake();
    } catch (error) {
        console.log(`Test failed: ${error}`);
    } finally {
        await browser.close();
        server.close();
        exit(0);
    }
});
