#!/usr/bin/env bash
# smoke-test.sh — launch a PACKAGED SysAtlas artifact, verify the process starts
# and stays alive for an observation window, capture its logs, then shut it
# down gracefully and clean up.
#
# This is a SMOKE test only: "the process started and survived N seconds" is
# evidence of startup health, NOT proof of complete GUI functionality.
#
# Usage: scripts/smoke-test.sh <artifact> [observe-seconds]
#   artifact: the built app binary / .exe, an .AppImage, or a macOS .app bundle
# Env:
#   SMOKE_OBSERVE_SECONDS  observation window (default: 15, or $2)
#   SMOKE_EXPECT_ARCH      x86_64|arm64|aarch64 — if set, the artifact's
#                          architecture must match (macOS/Linux binaries)
#   SMOKE_LOG              log file path (default: mktemp)
#
# Exit codes:
#   0  PASS — started, alive for the whole window, shut down cleanly
#   2  artifact missing / not executable / invalid bundle
#   3  process terminated early during the observation window (log tail printed)
#   4  process could not be shut down / cleaned up
#   5  architecture mismatch vs SMOKE_EXPECT_ARCH
set -uo pipefail

artifact="${1:-}"
observe="${2:-${SMOKE_OBSERVE_SECONDS:-15}}"
[[ -n "$artifact" ]] || { echo "usage: $0 <artifact> [observe-seconds]" >&2; exit 2; }
log="${SMOKE_LOG:-$(mktemp -t sysatlas-smoke.XXXXXX.log)}"

is_windows=0
case "$(uname -s)" in MINGW*|MSYS*|CYGWIN*) is_windows=1 ;; esac

alive() { # alive <pid>
  if [[ $is_windows -eq 1 ]]; then
    kill -0 "$1" 2>/dev/null && return 0
    tasklist /FI "PID eq $1" 2>/dev/null | grep -q " $1 " && return 0
    return 1
  fi
  kill -0 "$1" 2>/dev/null
}

bin=""          # resolved executable
launch_args=()  # extra args for the launcher (e.g. AppImage runtime flags)

if [[ -d "$artifact" && "$artifact" == *.app ]]; then
  # ---- macOS .app bundle: verify structure, arch, signing state; run binary ----
  plist="$artifact/Contents/Info.plist"
  [[ -f "$plist" ]] || { echo "FAIL: missing $plist" >&2; exit 2; }
  # Main binary may be `sysatlas` (Cargo/bin) or `SysAtlas` (productName); pick
  # the first executable file in Contents/MacOS.
  bin="$(find "$artifact/Contents/MacOS" -maxdepth 1 -type f 2>/dev/null | while IFS= read -r f; do [[ -x "$f" ]] && printf '%s' "$f" && break; done)"
  [[ -n "$bin" ]] || { echo "FAIL: app binary missing/not executable in $artifact/Contents/MacOS" >&2; find "$artifact/Contents/MacOS" -maxdepth 1 -print >&2 || true; exit 2; }
  arch="$(lipo -info "$bin" 2>/dev/null | sed 's/.*: //' || file "$bin")"
  echo "app bundle : $artifact"
  echo "binary     : $bin"
  echo "arch       : $arch"
  codesign -dvv "$artifact" >"$log.sign" 2>&1 || true
  echo "signing    : $(grep -m1 -o 'code object is not signed at all\|Signature=adhoc\|Authority=.*' "$log.sign" || echo 'unknown')"
  if [[ -n "${SMOKE_EXPECT_ARCH:-}" ]]; then
    case "$arch" in
      *"$SMOKE_EXPECT_ARCH"*) : ;;
      *) echo "FAIL: arch '$arch' != expected '$SMOKE_EXPECT_ARCH'" >&2; exit 5 ;;
    esac
  fi
elif [[ "$artifact" == *.AppImage ]]; then
  # ---- Linux AppImage: runtime pre-check, then launch FUSE-less ----
  [[ -x "$artifact" ]] || { echo "FAIL: AppImage not executable: $artifact" >&2; exit 2; }
  "$artifact" --appimage-version >>"$log" 2>&1 || { echo "FAIL: invalid AppImage runtime" >&2; exit 2; }
  bin="$artifact"
  launch_args=(--appimage-extract-and-run)
  if [[ -n "${SMOKE_EXPECT_ARCH:-}" ]]; then
    arch="$(file -b "$bin")"
    case "$arch" in
      *x86-64*|*"x86_64"*) a=x86_64 ;;
      *aarch64*|*arm64*) a=aarch64 ;;
      *) a="$arch" ;;
    esac
    [[ "$a" == "$SMOKE_EXPECT_ARCH" || ( "$SMOKE_EXPECT_ARCH" == arm64 && "$a" == aarch64 ) ]] \
      || { echo "FAIL: arch '$a' != expected '$SMOKE_EXPECT_ARCH'" >&2; exit 5; }
  fi
elif [[ -f "$artifact" && -x "$artifact" ]]; then
  # ---- plain binary (Linux target/release/sysatlas, Windows sysatlas.exe) ----
  bin="$artifact"
else
  echo "FAIL: artifact missing or not executable: $artifact" >&2
  exit 2
fi

echo "launching  : $bin ${launch_args[*]}"
echo "log        : $log"
echo "observe    : ${observe}s"

# Launch detached in its own process group so we can signal the whole tree.
if command -v setsid >/dev/null 2>&1 && [[ $is_windows -eq 0 ]]; then
  setsid "$bin" ${launch_args[@]+"${launch_args[@]}"} >>"$log" 2>&1 </dev/null &
else
  "$bin" ${launch_args[@]+"${launch_args[@]}"} >>"$log" 2>&1 </dev/null &
fi
pid=$!
echo "pid        : $pid"
sleep 2
if ! alive "$pid"; then
  echo "FAIL: process exited immediately after launch (exit 3). Log tail:" >&2
  tail -20 "$log" >&2
  exit 3
fi

# Observation window: the process must stay alive the whole time.
for ((i = 1; i <= observe; i++)); do
  sleep 1
  if ! alive "$pid"; then
    echo "FAIL: process terminated after ~${i}s during observation (exit 3). Log tail:" >&2
    tail -30 "$log" >&2
    exit 3
  fi
done
echo "alive      : yes, stable for ${observe}s"

# Graceful shutdown (SIGTERM / taskkill), then force if needed.
if [[ $is_windows -eq 1 ]]; then
  taskkill /PID "$pid" /T >/dev/null 2>&1 || kill "$pid" 2>/dev/null || true
else
  kill -TERM -- "-$pid" 2>/dev/null || kill -TERM "$pid" 2>/dev/null || true
fi
for ((i = 1; i <= 10; i++)); do
  sleep 1
  alive "$pid" || break
done
if alive "$pid"; then
  if [[ $is_windows -eq 1 ]]; then
    taskkill /F /PID "$pid" /T >/dev/null 2>&1 || true
  else
    kill -KILL -- "-$pid" 2>/dev/null || kill -KILL "$pid" 2>/dev/null || true
  fi
  for ((i = 1; i <= 5; i++)); do
    sleep 1
    alive "$pid" || break
  done
fi
if alive "$pid"; then
  echo "FAIL: could not terminate pid $pid (exit 4)" >&2
  exit 4
fi

echo "shutdown   : clean"
echo "SMOKE PASS : $bin started and stayed alive ${observe}s, then shut down cleanly"
echo "--- last log lines ---"
tail -10 "$log"
exit 0
