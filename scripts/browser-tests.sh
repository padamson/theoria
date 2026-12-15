#!/usr/bin/env bash
# Run the browser lane: built for wasm32 and run by wasm-bindgen-test-runner
# in headless Chrome and then headless Firefox, or in the one browser
# `--browser chrome|firefox|safari` names. Other arguments go to `cargo test`;
# when none selects a test target (`--lib`, `--test`, ...), `--test browser`
# is passed. It needs only the browsers installed: it fetches the runner and
# the drivers into target/tools/.
set -euo pipefail
cd "$(dirname "$0")/.."

# Moved by hand; one release drives about a year of Firefox versions.
geckodriver_version=0.37.1
tools="$PWD/target/tools"

die() {
  echo "browser-tests: $*" >&2
  exit 2
}

browsers=(chrome firefox)
if [ "${1:-}" = --browser ]; then
  browsers=("${2:-}")
  shift
  [ $# -eq 0 ] || shift
fi
for browser in "${browsers[@]}"; do
  case "$browser" in
    chrome | firefox | safari) ;;
    *) die "--browser takes chrome, firefox, or safari, not '$browser'" ;;
  esac
done

# The runner refuses a test binary built by another wasm-bindgen version, so
# it is the release of the version Cargo.lock records.
wasm_bindgen_runner() {
  local version triple dir
  version=$(cargo pkgid wasm-bindgen)
  version=${version##*@}
  case "$(uname -s)-$(uname -m)" in
    Darwin-arm64) triple=aarch64-apple-darwin ;;
    Darwin-x86_64) triple=x86_64-apple-darwin ;;
    Linux-x86_64) triple=x86_64-unknown-linux-musl ;;
    Linux-aarch64) triple=aarch64-unknown-linux-gnu ;;
    *) die "wasm-bindgen has no release for $(uname -sm)" ;;
  esac
  dir="$tools/wasm-bindgen-$version"
  if [ ! -x "$dir/wasm-bindgen-test-runner" ]; then
    echo "browser-tests: fetching wasm-bindgen $version into $dir" >&2
    mkdir -p "$dir"
    curl -fsSL "https://github.com/wasm-bindgen/wasm-bindgen/releases/download/$version/wasm-bindgen-$version-$triple.tar.gz" |
      tar -xz -C "$dir" --strip-components=1 || die "cannot download wasm-bindgen $version"
  fi
  echo "$dir/wasm-bindgen-test-runner"
}

# chromedriver refuses a Chrome of another major version, and Chrome
# updates itself, so this fetches Chrome for Testing's chromedriver for the
# installed Chrome's major version. GitHub's runners ship a matching one in
# $CHROMEWEBDRIVER.
chromedriver_path() {
  local platform chrome major dir version
  if [ -n "${CHROMEDRIVER:-}" ]; then echo "$CHROMEDRIVER"; return; fi
  if [ -n "${CHROMEWEBDRIVER:-}" ]; then echo "$CHROMEWEBDRIVER/chromedriver"; return; fi
  case "$(uname -s)-$(uname -m)" in
    Darwin-arm64) platform=mac-arm64 ;;
    Darwin-x86_64) platform=mac-x64 ;;
    Linux-x86_64) platform=linux64 ;;
    *) die "Chrome for Testing has no chromedriver for $(uname -sm); set CHROMEDRIVER" ;;
  esac
  chrome="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
  [ -x "$chrome" ] || chrome=$(command -v google-chrome || command -v google-chrome-stable || true)
  [ -n "$chrome" ] || die "Chrome is not installed"
  major=$("$chrome" --version | awk '{ print $NF }' | cut -d. -f1)
  dir="$tools/chromedriver-$major"
  if [ ! -x "$dir/chromedriver-$platform/chromedriver" ]; then
    version=$(curl -fsS "https://googlechromelabs.github.io/chrome-for-testing/LATEST_RELEASE_$major") ||
      die "Chrome for Testing has no chromedriver release for Chrome $major"
    echo "browser-tests: fetching chromedriver $version into $dir" >&2
    mkdir -p "$dir"
    curl -fsSLo "$dir/chromedriver.zip" \
      "https://storage.googleapis.com/chrome-for-testing-public/$version/$platform/chromedriver-$platform.zip" ||
      die "cannot download chromedriver $version"
    unzip -qo "$dir/chromedriver.zip" -d "$dir" || die "cannot unpack chromedriver $version"
  fi
  echo "$dir/chromedriver-$platform/chromedriver"
}

# geckodriver drives a wide range of Firefox versions, so one pinned release
# serves locally and in CI alike.
geckodriver_path() {
  local platform dir="$tools/geckodriver-$geckodriver_version"
  if [ -n "${GECKODRIVER:-}" ]; then echo "$GECKODRIVER"; return; fi
  case "$(uname -s)-$(uname -m)" in
    Darwin-arm64) platform=macos-aarch64 ;;
    Darwin-x86_64) platform=macos ;;
    Linux-x86_64) platform=linux64 ;;
    Linux-aarch64) platform=linux-aarch64 ;;
    *) die "geckodriver has no release for $(uname -sm); set GECKODRIVER" ;;
  esac
  if [ ! -d /Applications/Firefox.app ] && ! command -v firefox >/dev/null; then
    die "Firefox is not installed"
  fi
  if [ ! -x "$dir/geckodriver" ]; then
    echo "browser-tests: fetching geckodriver $geckodriver_version into $dir" >&2
    mkdir -p "$dir"
    curl -fsSL "https://github.com/mozilla/geckodriver/releases/download/v$geckodriver_version/geckodriver-v$geckodriver_version-$platform.tar.gz" |
      tar -xz -C "$dir" || die "cannot download geckodriver $geckodriver_version"
  fi
  echo "$dir/geckodriver"
}

rustup target list --installed | grep -qx wasm32-unknown-unknown ||
  rustup target add wasm32-unknown-unknown
runner=$(wasm_bindgen_runner)

target_args=(--test browser)
for arg in "$@"; do
  case "$arg" in
    --) break ;;
    --lib | --bins | --bin | --bin=* | --examples | --example | --example=* | \
      --tests | --test | --test=* | --benches | --bench | --bench=* | \
      --all-targets | --doc)
      target_args=()
      break
      ;;
  esac
done

# The runner takes the first driver it finds (geckodriver, safaridriver,
# then chromedriver), and macOS has safaridriver on PATH, so each run names
# the one it wants and unsets the others.
status=0
for browser in "${browsers[@]}"; do
  case "$browser" in
    chrome) var=CHROMEDRIVER driver=$(chromedriver_path) ;;
    firefox) var=GECKODRIVER driver=$(geckodriver_path) ;;
    safari) var=SAFARIDRIVER driver=${SAFARIDRIVER:-$(command -v safaridriver || true)} ;;
  esac
  # The functions run in a subshell, where `set -e` is off, so check that
  # what they found is there.
  [ -x "$driver" ] || die "no driver for $browser at '$driver'"
  if ! env -u CHROMEDRIVER -u GECKODRIVER -u SAFARIDRIVER "$var=$driver" \
    CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER="$runner" \
    cargo test --target wasm32-unknown-unknown ${target_args[@]+"${target_args[@]}"} "$@"; then
    status=1
  fi
done
exit "$status"
