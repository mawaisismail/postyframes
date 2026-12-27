#!/bin/sh
set -eu

tag=$1
folder=$2

wrong() {
  echo "$1. The release stays a draft" >&2
  exit 1
}

cd "$folder"
wanted=$(for file in linux-x64.tar.gz macos-apple.tar.gz macos-intel.tar.gz windows-x64.zip; do
  echo "postyframes-$tag-$file"
  echo "postyframes-$tag-$file.sha256"
done | LC_ALL=C sort)
found=$(ls -A | LC_ALL=C sort)
if [ "$found" != "$wanted" ]; then
  echo "Files that are wanted:" >&2
  echo "$wanted" >&2
  echo "Files that are here:" >&2
  echo "$found" >&2
  wrong "The files of $tag are not the 8 it needs"
fi

for file in *.sha256; do
  [ "$(awk '{ sub(/^\*/, "", $2); print $2 }' "$file")" = "${file%.sha256}" ] || wrong "$file is not about ${file%.sha256}"
  sha256sum -c "$file" || wrong "${file%.sha256} and its checksum do not fit"
done

place=$(mktemp -d)
trap 'rm -rf "$place"' EXIT
for file in *.tar.gz; do
  mkdir "$place/open"
  tar -C "$place/open" -xzf "$file" || wrong "$file does not open"
  for part in postyframes postyframes.wasm README.md GUIDE.md LICENSE THIRD-PARTY.txt; do
    [ -s "$place/open/$part" ] || wrong "$file holds no $part"
  done
  mv "$place/open" "$place/${file%.tar.gz}"
done
unzip -tq "postyframes-$tag-windows-x64.zip" || wrong "The Windows archive does not open"
unzip -l "postyframes-$tag-windows-x64.zip" | grep -q ' postyframes\.exe$' || wrong "The Windows archive holds no postyframes.exe"

program=$place/postyframes-$tag-linux-x64/postyframes
said=$("$program" --version) || wrong "The Linux program does not start"
[ "$said" = "postyframes ${tag#v}" ] || wrong "The Linux program says \"$said\", not \"postyframes ${tag#v}\""

cat > "$place/film.html" <<'FILM'
<film width="320" height="240" fps="10"><style>film { background: #ffffff }</style><scene duration="1s" style="padding: 20px"><h1 style="color: #111111; font-size: 60px">Hello</h1><div style="position: absolute; left: 0px; top: 160px; width: 320px; height: 80px; background: #ff0000"></div></scene></film>
FILM
"$program" render "$place/film.html" -o "$place/film.mp4" || wrong "The Linux program renders no film"
frames=$(ffprobe -v error -count_frames -select_streams v:0 -show_entries stream=nb_read_frames -of csv=p=0 "$place/film.mp4")
[ "${frames%,}" = 10 ] || wrong "The film has ${frames:-no} frames, not 10"
colour=$(ffmpeg -v error -ss 0.5 -i "$place/film.mp4" -vf "crop=80:40:120:180,scale=1:1,format=rgb24" -frames:v 1 -f rawvideo - | od -An -tu1)
echo "$colour" | awk '{ exit !($1 > 200 && $2 < 60 && $3 < 60) }' || wrong "The film shows the colour$colour where it has to be red"
echo "$tag: 8 files, all checksums fit, the Linux program is ${tag#v} and renders"
