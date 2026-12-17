// Tracking context checks under Node. The e2e spec has no analytics service, so CI's validation job runs
// this against the generated example SDK instead. A stand-in Analytics records each event's props as sent.
const { Tracking } = require('../../sdks/web/dist/cjs/sdk.js');

const CONTEXT = { appVersion: '1.4.0', environment: 'staging' };

const pairs = (props) => Object.fromEntries((props ?? []).flatMap((_, i) => (i % 2 === 0 ? [[props[i], props[i + 1]]] : [])));
const same = (a, b) => JSON.stringify(Object.entries(a).sort()) === JSON.stringify(Object.entries(b).sort());
const report = (passed, name, detail) => {
    console.log(passed ? `${name}:passed` : `${name}:failed (${JSON.stringify(detail)})`);
    if (!passed) {
        process.exitCode = 1;
    }
};

function recorder(options = CONTEXT) {
    const sent = [];
    const analytics = {
        createEvent: async (params) => {
            sent.push(params);
            return {};
        },
    };
    return { sent, tracking: new Tracking(analytics, 'property', options) };
}

const attached = recorder();
attached.tracking.pageview('https://example.test/');
attached.tracking.track('custom', { props: { plan: 'pro' } });
report(
    same(pairs(attached.sent[0]?.props), CONTEXT) && same(pairs(attached.sent[1]?.props), { ...CONTEXT, plan: 'pro' }),
    'Tracking context on events',
    attached.sent,
);

const override = recorder();
override.tracking.track('custom', { props: { appVersion: '2.0.0-beta', environment: 'preview' } });
override.tracking.track('custom', { props: { appVersion: null, environment: undefined } });
report(
    same(pairs(override.sent[0]?.props), { appVersion: '2.0.0-beta', environment: 'preview' }) && same(pairs(override.sent[1]?.props), CONTEXT),
    'Tracking context override and explicit null',
    override.sent,
);

const blank = recorder();
blank.tracking.track('custom', { props: { plan: 'pro', coupon: null, missing: undefined, empty: '', dart: 'null', environment: '' } });
const unset = recorder({ appVersion: '', environment: 'null' });
unset.tracking.track('custom');
report(
    same(pairs(blank.sent[0]?.props), { ...CONTEXT, plan: 'pro' }) && unset.sent[0]?.props === undefined,
    'Tracking context empty values',
    [...blank.sent, ...unset.sent],
);

const capacity = recorder();
const props = (count) => Object.fromEntries(Array.from({ length: count }, (_, i) => [`p${i}`, `${i}`]));
capacity.tracking.track('full', { props: props(16) });
capacity.tracking.track('roomy', { props: props(14) });
const [full, roomy] = capacity.sent;
report(
    full?.props.length === 32 &&
        full.props.slice(0, 2).join() === 'appVersion,1.4.0' &&
        !('environment' in pairs(full.props)) &&
        roomy?.props.length === 32 &&
        roomy.props.slice(-2).join() === 'environment,staging',
    'Tracking context capacity',
    capacity.sent,
);
