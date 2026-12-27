#!/usr/bin/env bash
# Run the browser lane: built for wasm32 and run by wasm-bindgen-test-runner
# in headless Chrome and then headless Firefox, or in the one browser
# `--browser chrome|firefox|safari` names. Other arguments go to `cargo test`;
# when none selects a test target (`--lib`, `--test`, ...), `--test browser`
# is passed. It needs only the browsers installed: it fetches the runner and
# the drivers into target/tools/.
set -euo pipefail
cd "$(dirname "$0")/.."

# Moved by hand, with its hashes below; one release drives about a year of
# Firefox versions.
geckodriver_version=0.37.1
tools="$PWD/target/tools"

die() {
  echo "browser-tests: $*" >&2
  exit 2
}

# Unpacks a release archive into a folder of its own once its SHA-256 is the
# one recorded here, so a file replaced upstream is never run. The folder
# keeps the hash it was checked against, and one without it is fetched again.
fetch_checked() {
  local url=$1 sha256=$2 dir=$3 strip=$4 archive sum got
  if [ "$(cat "$dir/.sha256" 2>/dev/null)" = "$sha256" ]; then return; fi
  if command -v sha256sum >/dev/null; then
    sum=(sha256sum)
  elif command -v shasum >/dev/null; then
    sum=(shasum -a 256)
  else
    die "checking a download needs sha256sum or shasum"
  fi
  echo "browser-tests: fetching $url into $dir" >&2
  rm -rf "$dir"
  mkdir -p "$dir"
  archive="$dir/${url##*/}"
  curl -fsSLo "$archive" "$url" || die "cannot download $url"
  # Not `-c`: macOS's sha256sum exits 0 on a hash that is not 64 hex digits.
  got=$("${sum[@]}" <"$archive" | cut -d' ' -f1)
  if [ "$got" != "$sha256" ]; then
    rm -f "$archive"
    die "$url has the SHA-256 $got, not the recorded $sha256"
  fi
  tar -xzf "$archive" -C "$dir" --strip-components="$strip" || die "cannot unpack $archive"
  rm -f "$archive"
  echo "$sha256" >"$dir/.sha256"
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
# it is the release of the version Cargo.lock records. A new version there
# needs its hashes here, from the digests on its GitHub release.
wasm_bindgen_runner() {
  local version triple sha256 dir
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
  case "$version-$triple" in
    0.2.130-aarch64-apple-darwin) sha256=b90ddb9357f584b1af897d58ad77e4cce2b48fc17e2a967bc249a87f72809444 ;;
    0.2.130-x86_64-apple-darwin) sha256=eb209c115b7cb95832423c1aa3f4d06d6c53f63ef74fc4b6fb79ef0b2eea5f10 ;;
    0.2.130-x86_64-unknown-linux-musl) sha256=9687f3bb551b9f66f37ed32a40d7913a00f7962db653054e56857bc306c3227f ;;
    0.2.130-aarch64-unknown-linux-gnu) sha256=cc8dd8e90aa9111758168d30c63a14b7f0276997d9d60d3e160a1fb5e7d3b919 ;;
    *) die "no SHA-256 recorded for wasm-bindgen $version; add its release's digests to $0" ;;
  esac
  fetch_checked "https://github.com/wasm-bindgen/wasm-bindgen/releases/download/$version/wasm-bindgen-$version-$triple.tar.gz" \
    "$sha256" "$dir" 1
  echo "$dir/wasm-bindgen-test-runner"
}

# chromedriver refuses a Chrome of another major version, and Chrome
# updates itself, so this fetches Chrome for Testing's chromedriver for the
# installed Chrome's major version. GitHub's runners ship a matching one in
# $CHROMEWEBDRIVER. The version follows the installed Chrome, so there is no
# hash to record: the download is trusted as Google serves it.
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
  local platform sha256 dir="$tools/geckodriver-$geckodriver_version"
  if [ -n "${GECKODRIVER:-}" ]; then echo "$GECKODRIVER"; return; fi
  case "$(uname -s)-$(uname -m)" in
    Darwin-arm64) platform=macos-aarch64 sha256=d02b3f7003f999caf90974a2ef5da0286c05d01cee19112c86846d759fdba4f5 ;;
    Darwin-x86_64) platform=macos sha256=d02b3f7003f999caf90974a2ef5da0286c05d01cee19112c86846d759fdba4f5 ;;
    Linux-x86_64) platform=linux64 sha256=e815130ea95983e162ae91843b48d3a3ce991735635fce83a647afde21e09f7e ;;
    Linux-aarch64) platform=linux-aarch64 sha256=8fd90b951422fbad5b56539fb344dff66eb3f986d615d8d6fde9f1f62dad610c ;;
    *) die "geckodriver has no release for $(uname -sm); set GECKODRIVER" ;;
  esac
  if [ ! -d /Applications/Firefox.app ] && ! command -v firefox >/dev/null; then
    die "Firefox is not installed"
  fi
  fetch_checked "https://github.com/mozilla/geckodriver/releases/download/v$geckodriver_version/geckodriver-v$geckodriver_version-$platform.tar.gz" \
    "$sha256" "$dir" 0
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
