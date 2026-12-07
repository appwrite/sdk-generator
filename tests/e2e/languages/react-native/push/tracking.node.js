// Tracking context checks, run by push.node.js under Node. A stand-in Analytics records each event's
// props exactly as they would go on the wire.
import { AppState, NativeModules } from 'react-native';
import { Tracking } from '../../../sdks/react-native/src/services/analytics-tracking';

const CONTEXT_KEYS = ['appVersion', 'appBuild', 'osVersion', 'deviceModel', 'environment'];
const NATIVE = { appVersion: '1.4.0', appBuild: '42', osVersion: '15', deviceModel: 'Pixel 9', environment: '', updated: false, session: async () => null };
// What the native module reports, plus `production`: the bundle builds with __DEV__ false.
const EXPECTED = { appVersion: '1.4.0', appBuild: '42', osVersion: '15', deviceModel: 'Pixel 9', environment: 'production' };

const settle = () => new Promise((resolve) => setTimeout(resolve, 50));
const pairs = (props) => Object.fromEntries((props ?? []).flatMap((_, i) => (i % 2 === 0 ? [[props[i], props[i + 1]]] : [])));
const contextOf = (event) => Object.fromEntries(Object.entries(pairs(event.props)).filter(([key]) => CONTEXT_KEYS.includes(key)));
const same = (a, b) => JSON.stringify(Object.entries(a).sort()) === JSON.stringify(Object.entries(b).sort());

function recorder() {
    const sent = [];
    const analytics = {
        client: { config: { endpoint: 'https://cloud.example.test/v1', project: 'console' } },
        createEvent: async (params) => {
            sent.push(params);
            return {};
        },
    };
    return { sent, tracking: new Tracking(analytics, 'property') };
}

export async function checkTracking() {
    const previous = NativeModules.AppwriteCookies;
    NativeModules.AppwriteCookies = NATIVE;

    const { sent, tracking } = recorder();
    tracking.enableAutoLifecycleEvents();
    AppState.emit('active');
    AppState.emit('background');
    tracking.screenView('Home');
    tracking.track('custom', { props: { plan: 'pro' } });
    tracking.pushOpened({ messageId: 'message' });
    await settle();
    tracking.disableAutoLifecycleEvents();
    const names = sent.map((event) => event.name).sort().join();
    console.log(
        names === 'app_backgrounded,app_foregrounded,custom,push_opened,screen_view' && sent.every((event) => same(contextOf(event), EXPECTED))
            ? 'Tracking context on events:passed'
            : `Tracking context on events:failed (${JSON.stringify(sent)})`,
    );

    const override = recorder();
    override.tracking.track('custom', { props: { appVersion: '2.0.0-beta', environment: 'staging' } });
    await settle();
    console.log(
        same(contextOf(override.sent[0]), { ...EXPECTED, appVersion: '2.0.0-beta', environment: 'staging' })
            ? 'Tracking context override:passed'
            : `Tracking context override:failed (${JSON.stringify(override.sent)})`,
    );

    const blank = recorder();
    blank.tracking.track('custom', {
        props: { plan: 'pro', coupon: null, missing: undefined, empty: '', dart: 'null', swift: 'nil', optional: 'Optional("sale")', appVersion: null, environment: '' },
    });
    await settle();
    console.log(
        same(pairs(blank.sent[0]?.props), { ...EXPECTED, plan: 'pro' })
            ? 'Tracking context null and empty:passed'
            : `Tracking context null and empty:failed (${JSON.stringify(blank.sent)})`,
    );

    const capacity = recorder();
    const props = (count) => Object.fromEntries(Array.from({ length: count }, (_, i) => [`p${i}`, `${i}`]));
    capacity.tracking.track('full', { props: props(15) });
    capacity.tracking.track('roomy', { props: props(14) });
    await settle();
    const [full, roomy] = capacity.sent;
    console.log(
        full?.props.length === 32 &&
            full.props.slice(0, 2).join() === 'appVersion,1.4.0' &&
            same(contextOf(full), { appVersion: '1.4.0' }) &&
            same(contextOf(roomy), { appVersion: '1.4.0', environment: 'production' }) &&
            Object.keys(pairs(roomy.props)).length === 16
            ? 'Tracking context capacity:passed'
            : `Tracking context capacity:failed (${JSON.stringify(capacity.sent)})`,
    );

    delete NativeModules.AppwriteCookies;
    const absent = recorder();
    absent.tracking.track('custom');
    await settle();
    console.log(
        same(contextOf(absent.sent[0] ?? {}), { environment: 'production' })
            ? 'Tracking context no native module:passed'
            : `Tracking context no native module:failed (${JSON.stringify(absent.sent)})`,
    );

    NativeModules.AppwriteCookies = previous;
}
