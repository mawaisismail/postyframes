#!/bin/sh
for program in "${PF_HOME:+$PF_HOME/postyframes}" "${HOME:-}/.postyframes/bin/postyframes" "$(command -v postyframes || true)"; do
  if [ -n "$program" ] && [ -x "$program" ]; then
    exec "$program" mcp
  fi
done
echo "The postyframes program is not installed. Install it with: curl -fsSL https://raw.githubusercontent.com/xhusnain/postyframes/main/install.sh | sh" >&2
exit 1
