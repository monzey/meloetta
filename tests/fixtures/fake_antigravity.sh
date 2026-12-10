#!/usr/bin/env bash
set -eu
[[ "$*" == '--input-format stream-json --output-format stream-json' ]]
[[ ! -t 0 && ! -t 1 && ! -t 2 ]]
[[ -z "${MELOETTA_GITHUB_TOKEN+x}${MELOETTA_GITHUB_PUBLISH_TOKEN+x}${GH_TOKEN+x}${GITHUB_TOKEN+x}${CODEX_HOME+x}" ]]
[[ "${LANG-}" != custom-tracker-secret ]]
IFS= read -r request
printf '%s\n' "$request" > request.json
if IFS= read -r extra; then exit 2; fi
pwd -P > cwd.txt
scenario=$(cat scenario.txt)
if [[ "$scenario" == auth ]]; then
    echo 'authentication required' >&2
    exit 1
fi
printf '%s\n' '{"event":"init","conversation_id":"agy-test","init":{}}'
printf '%s\n' '{"event":"step_update","step_update":{"step_type":"tool","state":"ACTIVE"}}'
case "$scenario" in
    wait)
        # Bash may report the worker's termination after Meloetta closes stderr.
        exec 2> wait.stderr
        trap 'wait "$worker" || true; printf stopped > stopped.txt; exit 0' TERM
        sleep 30 &
        worker=$!
        echo "$worker" > ready.txt
        wait "$worker"
        ;;
    denied)
        echo 'Headless mode: permission denied for write_to_file' >&2
        ;;
    tool_denied)
        echo '{"event":"step_update","step_update":{"tool_info":{"error":{"type":"PERMISSION_DENIED","message":"Rejected by policy"}}}}'
        ;;
    diagnostic_error)
        echo 'Error: the backend did not apply the change' >&2
        ;;
    result_error)
        echo '{"event":"result","result":{"status":"WAITING"}}'
        exit 0
        ;;
    quota_result)
        echo '{"event":"result","result":{"status":"ERROR","error":"RESOURCE_EXHAUSTED (code 429): Individual quota reached. Resets in 1h2m3s."}}'
        exit 0
        ;;
    quota_diagnostic)
        echo 'AGY_ERROR: {"status":"QUOTA_EXHAUSTED","short_error":"Account quota exhausted"}' >&2
        exit 3
        ;;
    transient_rate)
        echo '{"event":"result","result":{"status":"ERROR","error":"RESOURCE_EXHAUSTED (code 429): Try again later"}}'
        exit 0
        ;;
    auth_conflict)
        echo 'authentication required' >&2
        echo '{"event":"result","result":{"status":"ERROR","error":"Individual quota reached."}}'
        exit 1
        ;;
    truncated)
        exit 0
        ;;
    usage)
        printf '%s\n' \
            '{"event":"step_update","step_update":{"step_index":3,"state":"ACTIVE","usage":{"input_tokens":10,"output_tokens":-3,"total_tokens":12}}}' \
            '{"event":"step_update","step_update":{"step_index":3,"state":"DONE","usage":{"input_tokens":10,"output_tokens":2,"total_tokens":12}}}' \
            '{"event":"step_update","step_update":{"step_index":4,"state":"DONE","usage":{"input_tokens":4,"output_tokens":1,"total_tokens":5}}}' \
            '{"event":"step_update","step_update":{"step_index":5,"usage":{"input_tokens":"invalid","total_tokens":null}}}' \
            '{"event":"result","result":{"status":"SUCCESS","usage":{"input_tokens":14,"total_tokens":17}}}'
        exit 0
        ;;
    result_usage)
        echo '{"event":"result","result":{"status":"SUCCESS","usage":{"output_tokens":0,"total_tokens":25}}}'
        exit 0
        ;;
    activity)
        actual_cwd=$(pwd -P)
        printf '%s\n' \
            '{"event":"step_update","step_update":{"step_index":1,"state":"ACTIVE","tool_info":{"name":"run_command","args":{"CommandLine":"cargo test --locked TOKEN=ghp_1234567890abcdef"},"stdout":"RAW_STDOUT_LEAK"}}}' \
            '{"event":"step_update","step_update":{"step_index":2,"state":"DONE","tool_info":{"name":"edit_file","args":{"Path":"'"$actual_cwd"'/src/orchestrator.rs"}}}}' \
            '{"event":"step_update","step_update":{"step_index":3,"state":"ACTIVE","tool_info":{"name":"run_command","args":{"CommandLine":"'\''/usr/bin/meloetta'\'' agent-tool '\''/tmp/mlt-secret/rpc'\'' github_publish '\''{\"commit\":\"abc\"}'\''"}}}}' \
            '{"event":"step_update","step_update":{"step_index":4,"state":"ACTIVE","step_type":"thinking","summary":"Vérification du diff"}}' \
            '{"event":"result","result":{"status":"SUCCESS","summary":"Correctif appliqué et vérifié."}}'
        exit 0
        ;;
esac
printf worked > changes.txt
printf '%s\n' '{"event":"result","result":{"status":"SUCCESS"}}'
if [[ "$scenario" == bad_exit ]]; then exit 1; fi
