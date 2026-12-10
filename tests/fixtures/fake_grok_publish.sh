#!/usr/bin/env bash
set -eu
test -z "${MELOETTA_GITHUB_TOKEN+x}"
test -z "${MELOETTA_GITHUB_PUBLISH_TOKEN+x}"
test -z "${GH_TOKEN+x}"
test -z "${GITHUB_TOKEN+x}"

prompt_file=""
while [[ $# -gt 0 ]]; do
    case "$1" in
        --prompt-file) prompt_file="$2"; shift 2 ;;
        --output-format) test "$2" = "stream-json"; shift 2 ;;
        --cwd) test "$2" = "$(pwd -P)"; shift 2 ;;
        --no-memory) shift ;;
        *) exit 2 ;;
    esac
done

message=$(cat "$prompt_file")
channel=${message#*" agent-tool '"}
channel=${channel%%"'"*}
test -S "$channel"
printf '%s\n' "$channel" > socket
helper=$(cat helper)
"$helper" agent-tool "$channel" github_publish '{"commit":"invalid","summary":"change","checks":"passed","draft":true}' > reply
printf '%s\n' '{"type":"system","subtype":"init","session_id":"grok-pub-1"}'
printf '%s\n' '{"type":"result","subtype":"success","is_error":false,"session_id":"grok-pub-1"}'
