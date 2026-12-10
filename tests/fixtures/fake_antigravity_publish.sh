#!/usr/bin/env bash
set -eu
test -z "${MELOETTA_GITHUB_TOKEN+x}"
test -z "${MELOETTA_GITHUB_PUBLISH_TOKEN+x}"
test "$*" = '--input-format stream-json --output-format stream-json'
IFS= read -r message
channel=${message#*" agent-tool '"}
channel=${channel%%"'"*}
test -S "$channel"
printf '%s\n' "$channel" > socket
helper=$(cat helper)
"$helper" agent-tool "$channel" github_publish '{"commit":"invalid","summary":"change","checks":"passed","draft":true}' > reply
printf '%s\n' '{"event":"result","result":{"status":"SUCCESS"}}'
