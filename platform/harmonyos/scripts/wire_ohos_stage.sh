#!/usr/bin/env bash
set -euo pipefail

STAGE_DIR="${1:-/tmp/eazytier-ohos-device}"
REPO_ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
if [[ -n "${OHOS_NDK_HOME:-}" ]]; then
  if [[ -d "${OHOS_NDK_HOME}/llvm/bin" && -d "${OHOS_NDK_HOME}/sysroot" ]]; then
    NATIVE_ROOT="${OHOS_NDK_HOME}"
  else
    NATIVE_ROOT="${OHOS_NDK_HOME}/native"
  fi
else
  NATIVE_ROOT="${DEVECO_SDK_HOME:-/Applications/DevEco-Studio.app/Contents/sdk}/default/openharmony/native"
fi
CLANG="${NATIVE_ROOT}/llvm/bin/clang"
SYSROOT="${NATIVE_ROOT}/sysroot"

if [[ ! -d "${STAGE_DIR}/entry" ]]; then
  echo "ERROR: ${STAGE_DIR}/entry does not exist. Run 'nsh package . --target harmonyos --debug -o ${STAGE_DIR}' first." >&2
  exit 1
fi

if [[ ! -x "${CLANG}" || ! -d "${SYSROOT}" ]]; then
  echo "ERROR: OpenHarmony NDK clang/sysroot not found under ${NATIVE_ROOT} (set OHOS_NDK_HOME or DEVECO_SDK_HOME)." >&2
  exit 1
fi

echo "==> 1. Compiling pure-C11 libeasytier_vpn_napi.so (arm64-v8a)..."
mkdir -p "${STAGE_DIR}/entry/libs/arm64-v8a"
"${CLANG}" \
  --target=aarch64-linux-ohos \
  --sysroot="${SYSROOT}" \
  -std=c11 -Wall -Wextra -Werror -fPIC -shared -O2 \
  "${REPO_ROOT}/platform/harmonyos/cpp/easytier_vpn_napi.c" \
  -lace_napi.z -lhilog_ndk.z \
  -o "${STAGE_DIR}/entry/libs/arm64-v8a/libeasytier_vpn_napi.so"

echo "==> 2. Staging N-API types, ArkTS VPN/Host modules & Light/Dark splash resources..."
mkdir -p "${STAGE_DIR}/entry/src/main/cpp/types"
rm -rf "${STAGE_DIR}/entry/src/main/cpp/types/libeasytier_vpn_napi"
cp -R "${REPO_ROOT}/platform/harmonyos/cpp/types/libeasytier_vpn_napi" \
  "${STAGE_DIR}/entry/src/main/cpp/types/libeasytier_vpn_napi"

mkdir -p "${STAGE_DIR}/entry/src/main/ets/vpnability" "${STAGE_DIR}/entry/src/main/ets/providers"
cp "${REPO_ROOT}/platform/harmonyos/ets/vpnability/EasyTierVpnExtensionAbility.ets" \
  "${STAGE_DIR}/entry/src/main/ets/vpnability/EasyTierVpnExtensionAbility.ets"
cp "${REPO_ROOT}/platform/harmonyos/ets/vpnability/VpnContinuousTask.ets" \
  "${STAGE_DIR}/entry/src/main/ets/vpnability/VpnContinuousTask.ets"
cp "${REPO_ROOT}/platform/harmonyos/ets/providers/EasyTierHostProvider.ets" \
  "${STAGE_DIR}/entry/src/main/ets/providers/EasyTierHostProvider.ets"

# Splash icon (transparent-background sculpted rounded emblem — avoids stiff 90° square!)
SPLASH_SRC="${REPO_ROOT}/assets/icon/splash-icon.png"
if [[ -f "${SPLASH_SRC}" ]]; then
  mkdir -p "${STAGE_DIR}/AppScope/resources/base/media" \
           "${STAGE_DIR}/entry/src/main/resources/base/media"
  cp "${SPLASH_SRC}" "${STAGE_DIR}/AppScope/resources/base/media/start_window_icon.png"
  cp "${SPLASH_SRC}" "${STAGE_DIR}/entry/src/main/resources/base/media/start_window_icon.png"
fi

# Light (#F2F2F7) & Dark (#0C0E12) start_window_background colors matching mobile_background
mkdir -p "${STAGE_DIR}/entry/src/main/resources/base/element" \
         "${STAGE_DIR}/entry/src/main/resources/dark/element"
cp "${REPO_ROOT}/platform/harmonyos/resources/base/element/color.json" \
  "${STAGE_DIR}/entry/src/main/resources/base/element/color.json"
cp "${REPO_ROOT}/platform/harmonyos/resources/dark/element/color.json" \
  "${STAGE_DIR}/entry/src/main/resources/dark/element/color.json"

echo "==> 3. Wiring entry/oh-package.json5, entry/build-profile.json5, module.json5, and Index.ets..."
python3 - "${STAGE_DIR}" "${SPLASH_SRC}" <<'PY'
import json, pathlib, sys

stage = pathlib.Path(sys.argv[1])
splash_exists = pathlib.Path(sys.argv[2]).is_file()

# 3a. entry/oh-package.json5
pkg_path = stage / "entry" / "oh-package.json5"
pkg = json.loads(pkg_path.read_text(encoding="utf-8"))
deps = pkg.setdefault("dependencies", {})
deps["libeasytier_vpn_napi.so"] = "file:./src/main/cpp/types/libeasytier_vpn_napi"
pkg_path.write_text(json.dumps(pkg, indent=2) + "\n", encoding="utf-8")

# 3b. entry/build-profile.json5 (runtimeOnly package for loadNativeModule)
bp_path = stage / "entry" / "build-profile.json5"
bp = json.loads(bp_path.read_text(encoding="utf-8"))
build_opt = bp.setdefault("buildOption", {})
ark_opt = build_opt.setdefault("arkOptions", {})
rt_only = ark_opt.setdefault("runtimeOnly", {})
packages = rt_only.setdefault("packages", [])
if "libeasytier_vpn_napi.so" not in packages:
    packages.append("libeasytier_vpn_napi.so")
bp_path.write_text(json.dumps(bp, indent=2) + "\n", encoding="utf-8")

# 3c. entry/src/main/module.json5 (use sculpted rounded start_window_icon when available)
if splash_exists:
    mod_path = stage / "entry" / "src" / "main" / "module.json5"
    mod = json.loads(mod_path.read_text(encoding="utf-8"))
    for ab in mod.get("module", {}).get("abilities", []):
        if ab.get("name") == "EntryAbility":
            ab["startWindowIcon"] = "$media:start_window_icon"
            ab["startWindowBackground"] = "$color:start_window_background"
    mod_path.write_text(json.dumps(mod, indent=2) + "\n", encoding="utf-8")

# 3d. entry/src/main/ets/pages/Index.ets (idempotent attachEasyTierHostBridge wiring)
index_path = stage / "entry" / "src" / "main" / "ets" / "pages" / "Index.ets"
idx = index_path.read_text(encoding="utf-8")
if "attachEasyTierHostBridge" not in idx:
    idx = idx.replace(
        'import { bindLaunchSurface, NshSurface } from "@nsh/harmonyos";',
        'import { bindLaunchSurface, NshSurface } from "@nsh/harmonyos";\nimport { attachEasyTierHostBridge } from "../providers/EasyTierHostProvider";',
        1,
    )
    idx = idx.replace(
        '  private unbindLaunch?: () => void;',
        '  private unbindLaunch?: () => void;\n  private detachEasyTier?: () => void;',
        1,
    )
    idx = idx.replace(
        '    this.unbindLaunch = host ? bindLaunchSurface(host, this.onOpenUrl) : undefined;',
        '    this.unbindLaunch = host ? bindLaunchSurface(host, this.onOpenUrl) : undefined;\n    this.detachEasyTier = host ? attachEasyTierHostBridge(this.surface, host) : undefined;',
        1,
    )
    idx = idx.replace(
        '    this.unbindLaunch = undefined;',
        '    this.unbindLaunch = undefined;\n    this.detachEasyTier?.();\n    this.detachEasyTier = undefined;',
        1,
    )
    index_path.write_text(idx, encoding="utf-8")

final_idx = index_path.read_text(encoding="utf-8")
assert "attachEasyTierHostBridge" in final_idx and "detachEasyTier" in final_idx, (
    f"Failed to wire attachEasyTierHostBridge into {index_path}"
)
PY

if [[ "${SKIP_OHPM:-0}" == "1" ]]; then
  echo "==> 4. Skipping OHPM install (SKIP_OHPM=1)"
elif [[ -n "${OHPM:-}" ]]; then
  echo "==> 4. Installing OHPM dependencies in ${STAGE_DIR} via ${OHPM}..."
  if [[ "$(basename "${OHPM}")" == "ohpm-rs" ]]; then
    (cd "${STAGE_DIR}" && "${OHPM}" install --all)
  else
    (cd "${STAGE_DIR}/entry" && "${OHPM}" install)
  fi
elif command -v ohpm > /dev/null 2>&1; then
  echo "==> 4. Installing OHPM dependencies in ${STAGE_DIR} via ohpm..."
  (cd "${STAGE_DIR}/entry" && ohpm install)
elif [[ -x "/Applications/DevEco-Studio.app/Contents/tools/ohpm/bin/ohpm" ]]; then
  echo "==> 4. Installing OHPM dependencies in ${STAGE_DIR} via DevEco ohpm..."
  (cd "${STAGE_DIR}/entry" && "/Applications/DevEco-Studio.app/Contents/tools/ohpm/bin/ohpm" install)
elif command -v ohpm-rs > /dev/null 2>&1; then
  echo "==> 4. Installing OHPM dependencies in ${STAGE_DIR} via ohpm-rs..."
  (cd "${STAGE_DIR}" && ohpm-rs install --all)
else
  echo "ERROR: Neither ohpm nor ohpm-rs found; install one, set OHPM, or pass SKIP_OHPM=1." >&2
  exit 1
fi
echo "==> Stage wiring complete: ${STAGE_DIR}"
