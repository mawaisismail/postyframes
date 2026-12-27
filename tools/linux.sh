#!/bin/sh
set -eu

target=x86_64-unknown-linux-gnu
program=target/$target/release/postyframes
newest=35

cd "$(dirname "$0")/.."
mkdir -p target
docker run --rm --user "$(id -u):$(id -g)" -v "$PWD:/src" -w /src rust:1.100.1-bookworm \
  sh -c 'rustup toolchain install --no-self-update && cargo build --release --locked --bin postyframes --target "$0"' "$target"

needs=$(objdump -T "$program" | grep -o 'GLIBC_2\.[0-9]*' | sort -uV | tail -n 1)
if [ -z "$needs" ] || [ "${needs#GLIBC_2.}" -gt "$newest" ]; then
  echo "The program names ${needs:-no glibc}, but it has to start without a word on glibc 2.$newest" >&2
  exit 1
fi
echo "The program asks for glibc ${needs#GLIBC_}"
