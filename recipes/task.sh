#!/bin/sh
set -eu
pack=${1:?usage: task.sh film.pack folder-for-parts}
out=${2:?usage: task.sh film.pack folder-for-parts}
index=${CLOUD_RUN_TASK_INDEX:-${AWS_BATCH_JOB_ARRAY_INDEX:-${JOB_COMPLETION_INDEX:-${INDEX:?no task number: set INDEX, from 0}}}}
count=${CLOUD_RUN_TASK_COUNT:-${COUNT:?no number of tasks: set COUNT}}
part=$((index + 1))
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp "$pack" "$work/film.pack"
"${POSTYFRAMES:-postyframes}" part "$work/film.pack" --part "$part/$count" -o "$work/$part.part"
cp "$work/$part.part" "$out/$part.part.new"
mv "$out/$part.part.new" "$out/$part.part"
