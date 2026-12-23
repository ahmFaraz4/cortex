#!/bin/sh
# Commits only the given paths and pushes. Usage: tools/push.sh "message" path…   (paths relative to rusty/)
cd "$(dirname "$0")/.." || exit 1
m="$1"; shift
exec 9>/tmp/rusty-git.lock; flock 9
git add -- "$@" Cargo.lock || exit 1
git commit -q -m "$m

Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_011pP6wmbRkuJPtzsFsVF2YT" -- "$@" Cargo.lock
git push -q origin rusty-cortex || { sleep 5; git push -q origin rusty-cortex; }
git log --oneline -1
