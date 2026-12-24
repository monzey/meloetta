#!/bin/sh
set -eu

[ "$1 $2 $3 $4 $5" = "-p --output-format stream-json --verbose --include-partial-messages" ]
shift 5
printf '%s\n' "$@" > options.txt
pwd -P > cwd.txt
cat > prompt.txt
[ -z "${MELOETTA_GITHUB_TOKEN+x}${MELOETTA_GITHUB_PUBLISH_TOKEN+x}${GH_TOKEN+x}${GITHUB_TOKEN+x}${MELOETTA_NOTIFY_TOKEN+x}" ]

scenario=$(cat scenario.txt)
case "$scenario" in
    auth)
        printf '%s\n' 'Not logged in · Please run /login (ANTHROPIC_API_KEY=secret-value)' >&2
        exit 1
        ;;
esac
printf '%s\n' '{"type":"system","subtype":"init","session_id":"claude-test"}'

case "$scenario" in
    success)
        printf '%s' "${LANG-}" > locale.txt
        printf '%s' "${ANTHROPIC_API_KEY-}" > auth.txt
        printf '%s\n' \
          '{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"Tâche"}}}' \
          '{"type":"assistant","message":{"content":[{"type":"thinking","thinking":"interne"},{"type":"text","text":"Tâche terminée."},{"type":"tool_use","id":"cmd","name":"Bash","input":{"command":"cargo test"}},{"type":"tool_use","id":"edit","name":"Edit","input":{"file_path":"./src/main.rs"}},{"type":"tool_use","id":"tool","name":"WebSearch","input":{}}]}}' \
          '{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"cmd","content":"ok"}]}}' \
          '{"type":"rate_limit_event","rate_limit_info":{"status":"allowed_warning","resetsAt":2147483647}}' \
          '{"type":"result","subtype":"success","session_id":"claude-test","is_error":false,"result":"Travail terminé. ghp_1234567890","duration_ms":42,"usage":{"input_tokens":10,"cache_creation_input_tokens":7,"cache_read_input_tokens":3,"output_tokens":5}}'
        ;;
    secret_result)
        printf '%s\n' '{"type":"result","subtype":"error_during_execution","is_error":true,"errors":["opaque!credential@value"]}'
        ;;
    secret_stderr)
        z10=0000000000
        z50="$z10$z10$z10$z10$z10"
        z494="$z50$z50$z50$z50$z50$z50$z50$z50$z50$z10$z10$z10$z10"0000
        printf '%s opaque!credential@value\n' "$z494" >&2
        exit 1
        ;;
    permission)
        printf '%s\n' '{"type":"result","subtype":"success","is_error":false,"result":"Permission required. sk-ant-example-secret","permission_denials":[{"tool_name":"Bash","tool_use_id":"tool-1"}]}'
        ;;
    quota)
        printf '%s\n' \
          '{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":2147483647}}' \
          '{"type":"assistant","error":"rate_limit","message":{"content":[{"type":"text","text":"Usage limit reached"}]}}' \
          '{"type":"result","subtype":"error_during_execution","is_error":true,"errors":["Usage limit reached"],"usage":{"input_tokens":10,"output_tokens":0}}'
        exit 1
        ;;
    quota_status)
        printf '%s\n' '{"type":"result","subtype":"error_during_execution","is_error":true,"api_error_status":429,"errors":["Request failed"]}'
        exit 1
        ;;
    expired_login)
        printf '%s\n' 'Login reached its time limit. Run /login to sign in again.' >&2
        exit 1
        ;;
    service_timeout)
        printf '%s\n' '{"type":"result","subtype":"error_during_execution","is_error":true,"api_error_status":504,"errors":["Request timed out."]}'
        exit 1
        ;;
    missing_result) ;;
    success_exit_failed)
        printf '%s\n' '{"type":"result","subtype":"success","result":"Worked"}'
        exit 1
        ;;
    malformed) printf 'not JSON\n' ;;
    stalled)
        echo "$$" > child.txt
        exec sleep 60
        ;;
    transitions)
        printf '%s\n' \
          '{"type":"assistant","message":{"content":[{"type":"thinking","thinking":"interne"},{"type":"text","text":"Bilan."},{"type":"tool_use","id":"cmd","name":"Bash","input":{"command":"cargo test"}}]}}' \
          '{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"cmd","content":"ok"}]}}' \
          '{"type":"assistant","message":{"content":[{"type":"tool_use","id":"edit","name":"Edit","input":{"file_path":"src/lib.rs"}}]}}' \
          '{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"edit","content":"ok"}]}}' \
          '{"type":"assistant","message":{"content":[{"type":"tool_use","id":"tool","name":"WebSearch","input":{}}]}}' \
          '{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"tool","is_error":true,"content":"nope"}]}}' \
          '{"type":"result","subtype":"success","is_error":false,"result":"Bilan.","session_id":"claude-test"}'
        ;;
    publish)
        binary=$(cat helper)
        command=$(sed -n "s/^'.*' agent-tool '\(.*\)' github_publish .*/\1/p" prompt.txt)
        test -n "$command"
        printf '%s' "$command" > socket
        "$binary" agent-tool "$command" github_review_feedback '{"unexpected":true}' > feedback
        "$binary" agent-tool "$command" github_publish '{"commit":"invalid"}' > reply
        "$binary" agent-tool "$command" github_handoff '{"commit":"invalid"}' > handoff
        printf '%s\n' '{"type":"result","subtype":"success","is_error":false,"result":"Publication tentée"}'
        ;;
    *) exit 2 ;;
esac
