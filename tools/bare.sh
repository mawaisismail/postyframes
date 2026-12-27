#!/bin/sh
set -eu

if ! command -v curl >/dev/null 2>&1; then
  apt-get update >/dev/null
  apt-get install -y --no-install-recommends curl ca-certificates >/dev/null
fi
export PF_HOME=/opt/postyframes
if sh /src/install.sh >/tmp/said 2>&1; then
  cat /tmp/said
  echo "This system is not bare: the program started at once" >&2
  exit 1
fi
cat /tmp/said
grep -q 'needs the system library libfontconfig.so.1' /tmp/said
cure=$(sed -n 's/.*Install it with: //p' /tmp/said)
test -n "$cure"
sh -c "$(printf "%s" "$cure" | sed "s/pacman -Syu/& --noconfirm/")" >/tmp/cure 2>&1 || { cat /tmp/cure; exit 1; }
sh /src/install.sh
/opt/postyframes/postyframes version
