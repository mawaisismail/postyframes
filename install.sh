#!/bin/sh
set -eu

repo="https://github.com/xhusnain/postyframes"
help="What to allow in Codex, Copilot, Cursor and Antigravity: $repo#closed-machines"
work=""
fresh=""

say() {
  printf '%s\n' "$*"
}

fail() {
  printf 'PostyFrames was not installed: %s\n' "$*" >&2
  exit 1
}

clean() {
  if [ -n "$work" ]; then rm -rf "$work"; fi
  if [ -n "$fresh" ]; then rm -rf "$fresh"; fi
}

platform() {
  system=$(uname -s)
  processor=$(uname -m)
  if [ "$system" = Darwin ] && [ "$processor" = x86_64 ] && [ "$(sysctl -n hw.optional.arm64 2>/dev/null || true)" = 1 ]; then
    processor=arm64
  fi
  case "$system $processor" in
    "Darwin arm64") say macos-apple ;;
    "Darwin x86_64") say macos-intel ;;
    "Linux x86_64" | "Linux amd64") say linux-x64 ;;
    *) fail "there is no ready program for $system on $processor. There are programs for macOS (Apple and Intel), Linux on x86_64 and Windows on x64. To build it yourself, see $repo#build" ;;
  esac
}

without_checksums() {
  printf '%s\n' "$1" | awk -F. '
    /^v[0-9]+\.[0-9]+\.[0-9]+$/ {
      major = substr($1, 2) + 0
      old = major == 0 && ($2 < 9 || ($2 == 9 && $3 <= 22))
    }
    END { exit old ? 0 : 1 }'
}

checksum() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{ print $1 }'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | awk '{ print $1 }'
  else
    fail "neither sha256sum nor shasum is here to check the download"
  fi
}

hint() {
  library=$(printf '%s\n' "$1" | sed -n 's/.*error while loading shared libraries: \([^:]*\): cannot open shared object file.*/\1/p')
  if [ -z "$library" ]; then
    printf 'the program does not start on this machine: %s. To build it yourself, see %s' "$1" "$repo#build"
    return
  fi
  admin="sudo "
  if [ "$(id -u)" = 0 ]; then admin=""; fi
  command=""
  if [ "$library" = libfontconfig.so.1 ]; then
    if command -v apt-get >/dev/null 2>&1; then
      command="${admin}apt-get update && ${admin}apt-get install -y libfontconfig1"
    elif command -v dnf >/dev/null 2>&1; then
      command="${admin}dnf install -y fontconfig"
    elif command -v pacman >/dev/null 2>&1; then
      command="${admin}pacman -Syu fontconfig"
    fi
  fi
  if [ -n "$command" ]; then
    printf 'the program needs the system library %s, and it is missing here. Install it with: %s\nThen run this script again.' "$library" "$command"
  else
    printf 'the program needs the system library %s, and it is missing here. Install the package of your system that holds it, then run this script again.' "$library"
  fi
}

main() {
  name=$(platform)
  command -v curl >/dev/null 2>&1 || fail "curl is needed for the download"
  command -v tar >/dev/null 2>&1 || fail "tar is needed to unpack the download"
  if [ -n "${PF_HOME:-}" ]; then
    folder=$PF_HOME
  elif [ -n "${HOME:-}" ]; then
    folder=$HOME/.postyframes/bin
  else
    fail "HOME is not set. Name a folder with PF_HOME"
  fi

  near=$folder
  while [ ! -e "$near" ]; do near=$(dirname "$near"); done
  { [ -d "$near" ] && [ -w "$near" ]; } || fail "the folder $folder cannot be written to. Name one that can be, for example in your project: PF_HOME=\"$PWD/.postyframes/bin\" sh install.sh, or with the one-line install: ... | PF_HOME=\"$PWD/.postyframes/bin\" sh. Then start the program with its full path"

  latest=$(curl -fsSL -o /dev/null -w '%{url_effective}' "$repo/releases/latest") || fail "$repo/releases cannot be reached. A closed network has to allow github.com and *.githubusercontent.com for this install. $help"
  version=${latest##*/}
  case "$version" in
    v[0-9]*) ;;
    *) fail "the latest release could not be found at $repo/releases" ;;
  esac

  file="postyframes-$version-$name.tar.gz"
  link="$repo/releases/download/$version/$file"
  trap clean EXIT
  trap 'exit 1' HUP INT TERM
  work=$(mktemp -d)
  say "PostyFrames $version for $name"
  curl -fsSL -o "$work/$file" "$link" || fail "the download failed: $link. The file lies on *.githubusercontent.com: a closed network has to allow that name too. $help"

  status=$(curl -sSL -o "$work/sum" -w '%{http_code}' "$link.sha256") || fail "the checksum could not be downloaded: $link.sha256"
  case "$status" in
    200)
      wanted=$(awk 'NR == 1 { print $1 }' "$work/sum")
      found=$(checksum "$work/$file")
      if [ -z "$wanted" ] || [ "$wanted" != "$found" ]; then
        fail "the checksum of $file is $found, but the release says ${wanted:-nothing}. Nothing was changed"
      fi
      say "The checksum is right."
      ;;
    404)
      without_checksums "$version" || fail "release $version has no checksum for $file. Every release after v0.9.22 should have one. Nothing was changed"
      say "WARNING: release $version was made before checksums were published. The download could not be checked."
      ;;
    *) fail "the checksum could not be downloaded (status $status): $link.sha256" ;;
  esac

  mkdir "$work/new"
  tar -xzf "$work/$file" -C "$work/new" || fail "$file could not be unpacked"
  for part in postyframes postyframes.wasm; do
    [ -f "$work/new/$part" ] || fail "$file holds no $part"
  done
  chmod 755 "$work/new/postyframes"
  shown=$("$work/new/postyframes" version 2>&1) || fail "$(hint "$shown")"

  mkdir -p "$folder" || fail "the folder $folder could not be made"
  folder=$(cd "$folder" && pwd)
  fresh=$(mktemp -d "$folder/.new.XXXXXX") || fail "the folder $folder cannot be written to"
  cp "$work/new/postyframes" "$work/new/postyframes.wasm" "$fresh/"
  mv -f "$fresh/postyframes.wasm" "$folder/postyframes.wasm"
  if [ -f "$work/new/THIRD-PARTY.txt" ]; then
    cp "$work/new/THIRD-PARTY.txt" "$fresh/postyframes-licenses.txt"
    mv -f "$fresh/postyframes-licenses.txt" "$folder/postyframes-licenses.txt"
  fi
  mv -f "$fresh/postyframes" "$folder/postyframes"
  say "Installed: $folder/postyframes ($shown)"

  case ":${PATH:-}:" in
    *":$folder:"*) ;;
    *)
      say ""
      say "This folder is not on your PATH. Your shell files were not changed. For this shell:"
      say "  export PATH=\"$folder:\$PATH\""
      say "Add the same line to your shell's start file to keep it."
      ;;
  esac
  if ! command -v ffmpeg >/dev/null 2>&1; then
    say ""
    say "ffmpeg is missing. Rendering a film with sound needs it: install it with your package manager."
    say "Without it, \"$folder/postyframes\" codec get is enough for silent .mp4 films."
  fi
  say ""
  say "Next: \"$folder/postyframes\" guide"
}

main "$@"
