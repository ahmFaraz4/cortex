#!/bin/sh
# Stand-in for Claude Code in the tests: a grammar answer for `-p`, else a terminal that repeats what is typed.
for a in "$@"; do [ "$a" = -p ] && { cat > /dev/null; echo '{"result":"[{\"find\":\"exponentially\",\"replace\":\"in an exponential way\",\"why\":\"Test reason\",\"kind\":\"grammar\"}]"}'; exit 0; }; done
stty -echo; printf 'Welcome back!\r\n> '
while read -r l; do printf 'got:%s\r\n> ' "$l"; done
