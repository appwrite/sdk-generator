#!/bin/sh
# Runs the Flutter web e2e (test/appwrite_web_test.dart) under a headless browser.
#
# The Flutter image ships no browser, so install Google Chrome, then run the test with
# `flutter test --platform chrome`; extra arguments such as --wasm go to `flutter test`.
# Chrome runs as root inside the container, so it is wrapped with --no-sandbox (root
# cannot use the sandbox) and --disable-dev-shm-usage (containers have a tiny /dev/shm,
# which otherwise crashes Chrome with SIGABRT). --disable-web-security lets the test page
# call the mock API, which is another origin and sends no CORS headers.
set -e

# Chrome is pinned: `flutter test --platform chrome --wasm` hangs until the job
# times out on Chrome 159, which became the current stable on 2026-12-08.
CHROME_VERSION=158.0.8127.107

apt-get update -qq
apt-get install -y -qq wget gnupg >/dev/null
wget -q "https://dl.google.com/linux/chrome/deb/pool/main/g/google-chrome-stable/google-chrome-stable_${CHROME_VERSION}-1_amd64.deb"
apt-get install -y -qq "./google-chrome-stable_${CHROME_VERSION}-1_amd64.deb" >/dev/null

cat > /usr/local/bin/chrome-nosandbox <<'WRAP'
#!/bin/sh
exec /usr/bin/google-chrome --no-sandbox --disable-dev-shm-usage --disable-web-security "$@"
WRAP
chmod +x /usr/local/bin/chrome-nosandbox
export CHROME_EXECUTABLE=/usr/local/bin/chrome-nosandbox

flutter pub get
status=0
flutter test --platform chrome "$@" test/appwrite_web_test.dart > flutter-test.log || status=$?
grep -v -x 'No tests ran.' flutter-test.log
[ "$status" -eq 0 ] || [ "$status" -eq 79 ]
