#!/usr/bin/env bash

yukon_ls_usage() {
  cat <<'EOF'
usage: scripts/lib/launchservices.sh forget [--strict] <app or dir>... | sweep [--dry-run] | reclaim

Keeps scratch Yukon.app copies out of macOS LaunchServices, so an https link or OAuth callback opens the installed
/Applications/Yukon.app instead of a test copy a script unpacked, signed, mounted or launched.

  forget [--strict] <path>...
                     unregister every .app at or under each path (never one in /Applications or ~/Applications)
                     and the helper apps inside it, then re-register the installed app; call it from a script's
                     EXIT trap before it deletes its scratch folder; a folder others use too (/, a home, /tmp,
                     ~/yukon-scratch) is refused; --strict exits non-zero if unregister or reclaim fails
  sweep [--dry-run]  unregister every com.yukon.browser bundle LaunchServices knows under ~/yukon-scratch, /tmp,
                     /private/tmp, the per-user temp folders or a target/ folder, then re-register the installed app;
                     --dry-run only lists them
  reclaim            re-register the installed app when it exists

Source it to call yukon_ls_forget, yukon_ls_sweep and yukon_ls_reclaim from a script. Without lsregister (not macOS)
every command does nothing. Overrides: YUKON_LSREGISTER (the lsregister tool), YUKON_INSTALLED_APP (default
/Applications/Yukon.app), YUKON_LS_HOME (default $HOME, for ~/yukon-scratch and ~/Applications).
EOF
}

yukon_ls_tool() {
  printf '%s\n' "${YUKON_LSREGISTER:-/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister}"
}

yukon_ls_installed() {
  printf '%s\n' "${YUKON_INSTALLED_APP:-/Applications/Yukon.app}"
}

yukon_ls_real() {
  (cd -P "$1" 2>/dev/null && pwd) || printf '%s\n' "$1"
}

yukon_ls_lower() {
  printf '%s' "$1" | tr '[:upper:]' '[:lower:]'
}

yukon_ls_protected() {
  local real installed folder spelling lowered
  real="$(yukon_ls_real "$1")"
  installed="$(yukon_ls_real "$(yukon_ls_installed)")"
  [ "$real" = "$installed" ] && return 0
  lowered="$(yukon_ls_lower "$real")"
  for folder in /Applications "${YUKON_LS_HOME:-$HOME}/Applications"; do
    for spelling in "$folder" "$(yukon_ls_real "$folder")"; do
      spelling="$(yukon_ls_lower "${spelling%/}")"
      case "$lowered" in
        "$spelling"/*) return 0 ;;
      esac
    done
  done
  return 1
}

yukon_ls_shared() {
  local real home place
  real="$(yukon_ls_real "$1")"
  case "$real" in / | //) return 0 ;; esac
  home="$(yukon_ls_real "${YUKON_LS_HOME:-$HOME}")"
  for place in "$home" "$(yukon_ls_real "$(yukon_ls_installed)")" "$(yukon_ls_real /tmp)" "$(yukon_ls_real "${TMPDIR:-/tmp}")" "$home/yukon-scratch"; do
    case "$place/" in "${real%/}"/*) return 0 ;; esac
  done
  return 1
}

yukon_ls_bundles() {
  local path="$1"
  [ -d "$path" ] && [ ! -L "$path" ] || return 0
  case "$path" in
    *.app | *.app/) printf '%s\0' "${path%/}" ;;
    *) find "$path" -type d -name '*.app' -prune -print0 2>/dev/null || true ;;
  esac
}

yukon_ls_helpers() {
  local real
  [ -n "$1" ] && [ -d "$1" ] && [ ! -L "$1" ] || return 0
  yukon_ls_protected "$1" && return 0
  real="$(yukon_ls_real "$1")"
  find "$real" -mindepth 1 -type d -name '*.app' -print0 2>/dev/null || printf '\0'
}

yukon_ls_forget_helper() {
  local said
  said="$("$(yukon_ls_tool)" -u "$1" 2>&1)" && return 0
  case "$said" in *"$1: -10814"*) return 0 ;; esac
  return 1
}

yukon_ls_reclaim() {
  local tool installed
  tool="$(yukon_ls_tool)"
  installed="$(yukon_ls_installed)"
  [ -x "$tool" ] && [ -d "$installed" ] || return 0
  "$tool" -f "$installed" >/dev/null 2>&1
}

yukon_ls_forget() {
  local strict=0 status=0 tool path app helper
  if [ "${1:-}" = "--strict" ]; then
    strict=1
    shift
  fi
  tool="$(yukon_ls_tool)"
  [ -x "$tool" ] || return 0
  for path in "$@"; do
    [ -n "$path" ] || continue
    while [ "$path" != / ] && [ "$path" != "${path%/}" ]; do path="${path%/}"; done
    case "$path" in
      *.app) ;;
      *)
        if yukon_ls_shared "$path"; then
          printf 'not forgetting apps under %s: more than one scratch folder is in it\n' "$path" >&2
          status=1
          continue
        fi
        ;;
    esac
    while IFS= read -r -d '' app; do
      [ -n "$app" ] || continue
      yukon_ls_protected "$app" && continue
      while IFS= read -r -d '' helper; do
        [ -n "$helper" ] && yukon_ls_forget_helper "$helper" && continue
        [ "$strict" = 1 ] && printf 'failed to unregister %s\n' "${helper:-every helper in $app: a folder in it could not be read}" >&2
        status=1
      done < <(yukon_ls_helpers "$app")
      if ! "$tool" -u "$app" >/dev/null 2>&1; then
        [ "$strict" = 1 ] && printf 'failed to unregister %s\n' "$app" >&2
        status=1
      fi
    done < <(yukon_ls_bundles "$path")
  done
  if ! yukon_ls_reclaim; then
    [ "$strict" = 1 ] && printf 'failed to register %s\n' "$(yukon_ls_installed)" >&2
    status=1
  fi
  [ "$strict" = 1 ] && return "$status"
  return 0
}

yukon_ls_scratch_path() {
  local home="${YUKON_LS_HOME:-$HOME}"
  case "$1" in
    "$home"/yukon-scratch/* | /tmp/* | /private/tmp/* | /var/folders/* | /private/var/folders/* | */target/*) return 0 ;;
  esac
  return 1
}

yukon_ls_registered_yukon() {
  "$(yukon_ls_tool)" -dump 2>/dev/null | awk '
    /^-----/ { path = ""; next }
    /^path:/ { path = $0; sub(/^path:[ \t]*/, "", path); sub(/ \(0x[0-9a-fA-F]+\)$/, "", path); next }
    /^identifier:/ {
      id = $0; sub(/^identifier:[ \t]*/, "", id); sub(/[ \t]+$/, "", id)
      if (id == "com.yukon.browser" && path != "" && path !~ /\/Contents\//) print path
    }
  ' | sort -u
}

yukon_ls_sweep() {
  local dry=0 tool app found=0 status=0
  case "${1:-}" in
    "") ;;
    --dry-run) dry=1 ;;
    *) yukon_ls_usage >&2; return 2 ;;
  esac
  tool="$(yukon_ls_tool)"
  if [ ! -x "$tool" ]; then
    echo "no lsregister at $tool; nothing to sweep"
    return 0
  fi
  while IFS= read -r app; do
    [ -n "$app" ] || continue
    yukon_ls_scratch_path "$app" || continue
    yukon_ls_protected "$app" && continue
    found=$((found + 1))
    if [ ! -d "$app" ]; then
      printf '%-17s %s\n' stale "$app"
    elif [ "$dry" = 1 ]; then
      printf '%-17s %s\n' would-unregister "$app"
    elif "$tool" -u "$app" >/dev/null 2>&1; then
      printf '%-17s %s\n' unregistered "$app"
    else
      printf '%-17s %s\n' failed "$app"
      status=1
    fi
  done < <(yukon_ls_registered_yukon)
  [ "$found" -gt 0 ] || echo "no scratch com.yukon.browser bundles registered"
  if [ -d "$(yukon_ls_installed)" ]; then
    if [ "$dry" = 1 ]; then
      printf '%-17s %s\n' would-register "$(yukon_ls_installed)"
    elif yukon_ls_reclaim; then
      printf '%-17s %s\n' registered "$(yukon_ls_installed)"
    else
      printf '%-17s %s\n' register-failed "$(yukon_ls_installed)"
      status=1
    fi
  fi
  return "$status"
}

if [ "${BASH_SOURCE[0]}" = "$0" ]; then
  set -euo pipefail
  command="${1:-}"
  [ $# -eq 0 ] || shift
  case "$command" in
    forget) yukon_ls_forget "$@" ;;
    sweep) yukon_ls_sweep "$@" ;;
    reclaim) yukon_ls_reclaim ;;
    -h | --help) yukon_ls_usage ;;
    *) yukon_ls_usage >&2; exit 2 ;;
  esac
fi
