#!/usr/bin/env bash
set -eu
[[ "$1" == --input-format && "$2" == stream-json && "$3" == --output-format && "$4" == stream-json ]]
printf '%s\0' "$@" > argv.bin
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
        echo 'permission check failed for unsandboxed "cargo test"' >&2
        ;;
    tool_denied)
        echo '{"event":"step_update","step_update":{"tool_info":{"error":{"type":"PERMISSION_DENIED","message":"Rejected by policy"}}}}'
        ;;
    diagnostic_secret)
        echo 'AGY_ERROR: {"status":"PERMISSION_DENIED","short_error":"opaque!credential@value"}' >&2
        ;;
    tool_secret)
        printf '{"event":"step_update","step_update":{"tool_info":{"error":{"type":"PERMISSION_DENIED","message":"%0494d opaque!credential@value"}}}}\n' 0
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
    quota_soft_deny)
        echo 'Individual quota reached. Resets in 2h43m5s.' >&2
        echo 'Print mode: soft-denying tool confirmation "Bash"' >&2
        echo '{"event":"step_update","step_update":{"tool_info":{"error":{"type":"PERMISSION_DENIED","message":"user denied permission to run command"}}}}'
        ;;
    quota_result_denied)
        echo '{"event":"step_update","step_update":{"tool_info":{"error":{"type":"PERMISSION_DENIED","message":"user denied permission to run command"}}}}'
        echo '{"event":"result","result":{"status":"ERROR","error":"Individual quota reached. Resets in 2h43m5s."}}'
        exit 0
        ;;
    quota_in_tool_denial)
        echo '{"event":"step_update","step_update":{"tool_info":{"error":{"type":"PERMISSION_DENIED","message":"Individual quota reached. Resets in 2h43m5s."}}}}'
        ;;
    quota_in_tool_denial_text)
        echo '{"event":"step_update","step_update":{"tool_info":{"error":"Tool confirmation soft-denied. Individual quota reached. Resets in 2h43m5s."}}}'
        ;;
    quota_in_result_error_type)
        echo '{"event":"result","result":{"status":"ERROR","error":{"type":"QUOTA_EXHAUSTED: Resets in 2h43m5s.","message":"Tool confirmation soft-denied."}}}'
        exit 0
        ;;
    quota_agy_denied)
        echo 'AGY_ERROR: {"status":"QUOTA_EXHAUSTED","short_error":"Account quota exhausted"}' >&2
        echo 'Print mode: soft-denying tool confirmation "Bash"' >&2
        echo '{"event":"step_update","step_update":{"tool_info":{"error":{"type":"PERMISSION_DENIED","message":"user denied permission to run command"}}}}'
        ;;
    soft_deny)
        echo 'Print mode: soft-denying tool confirmation "Bash"' >&2
        ;;
    tool_error)
        echo '{"event":"step_update","step_update":{"tool_info":{"error":{"type":"COMMAND_FAILED","message":"command failed"}}}}'
        ;;
    tool_quota_echo)
        echo '{"event":"step_update","step_update":{"tool_info":{"error":{"type":"COMMAND_FAILED","message":"quota exhausted"}}}}'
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
    stream_responses)
        printf '%s\n' \
            '{"event":"step_update","step_update":{"step_index":1,"state":"ACTIVE","step_type":"agent_response","text_delta":"Préparation "}}' \
            '{"event":"step_update","step_update":{"step_index":2,"state":"ACTIVE","step_type":"agent_response","text_delta":"Vérification "}}'
        for ((i = 0; i < 60; i++)); do
            echo '{"event":"step_update","step_update":{"step_index":1,"state":"ACTIVE","step_type":"agent_response","text_delta":"."}}'
        done
        printf '%s\n' \
            '{"event":"step_update","step_update":{"step_index":1,"state":"ACTIVE","step_type":"agent_response","text_delta":" du correctif ghp_12"}}' \
            '{"event":"step_update","step_update":{"step_index":2,"state":"DONE","step_type":"agent_response","text_delta":"croisée."}}' \
            '{"event":"step_update","step_update":{"step_index":1,"state":"ACTIVE","step_type":"agent_response","text_delta":"34567890abcdef en cours "}}' \
            '{"event":"step_update","step_update":{"step_index":1,"state":"DONE","step_type":"agent_response","text_delta":"terminée."}}' \
            '{"event":"step_update","step_update":{"step_index":3,"state":"DONE","step_type":"agent_response","text_delta":"Réponse en une ligne.","usage":{"thinking_tokens":551}}}' \
            '{"event":"step_update","step_update":{"state":"DONE","step_type":"message","text":"Ancien message."}}' \
            '{"event":"step_update","step_update":{"state":"DONE","step_type":"assistant","message":"Ancien assistant."}}' \
            '{"event":"step_update","step_update":{"state":"DONE","step_type":"response","summary":"Ancienne réponse."}}' \
            '{"event":"step_update","step_update":{"state":"DONE","step_type":"text","text":"Ancien texte."}}' \
            '{"event":"result","result":{"status":"SUCCESS","response":"Compte rendu final.\nVérifications terminées.","summary":"Ancien repli."}}'
        exit 0
        ;;
    response_limits)
        for ((i = 1; i <= 51; i++)); do
            printf '{"event":"step_update","step_update":{"step_index":%d,"state":"ACTIVE","step_type":"agent_response","text_delta":"Réponse %d "}}\n' "$i" "$i"
        done
        printf '%s\n' \
            '{"event":"step_update","step_update":{"step_index":1,"state":"DONE","step_type":"agent_response"}}' \
            '{"event":"step_update","step_update":{"step_index":51,"state":"DONE","step_type":"agent_response"}}'
        printf -v long_word '%*s' 8195 ''
        printf '{"event":"step_update","step_update":{"step_index":52,"state":"ACTIVE","step_type":"agent_response","text_delta":"Début %s"}}\n' "${long_word// /é}"
        printf '%s\n' \
            '{"event":"step_update","step_update":{"step_index":52,"state":"DONE","step_type":"agent_response","text_delta":" suite hors limite"}}' \
            '{"event":"result","result":{"status":"SUCCESS"}}'
        exit 0
        ;;
    stream_tools)
        actual_cwd=$(pwd -P)
        printf '%s\n' \
            '{"event":"step_update","step_update":{"step_index":0,"state":"DONE","step_type":"user_input","summary":"PRIVATE_PROMPT","tool_name":"run_command"}}' \
            '{"event":"step_update","step_update":{"step_index":1,"state":"ACTIVE","step_type":"tool","tool_name":"run_command"}}' \
            '{"event":"step_update","step_update":{"step_index":1,"state":"DONE","step_type":"tool","tool_name":"run_command","tool_info":{"parameters":{"CommandLine":"cargo test --locked TOKEN=fixture-secret"},"output":"PRIVATE_TOOL_OUTPUT"}}}' \
            '{"event":"step_update","step_update":{"step_index":2,"state":"ACTIVE","step_type":"tool","tool_name":"view_file","tool_info":{"name":""}}}' \
            '{"event":"step_update","step_update":{"step_index":2,"state":"DONE","step_type":"tool","tool_name":"view_file","tool_info":{"name":"view_file","parameters":{"AbsolutePath":"'"$actual_cwd"'/src/lib.rs"}}}}' \
            '{"event":"step_update","step_update":{"step_index":3,"state":"ACTIVE","step_type":"tool","tool_name":"search_web"}}' \
            '{"event":"step_update","step_update":{"step_index":4,"state":"DONE","step_type":"subagent","subagent_info":{"subagents":[{"type_name":"explorer","role":"/outside/private-role","conversation_id":"PRIVATE_CONVERSATION","log_uri":"file:///outside/private-log","workspace_uris":["file:///outside/private-workspace"]},{"role":"Relecture Rust"},{"type_name":"ghp_1234567890abcdef"},{"type_name":"file:///outside/private-type","role":"C:\\outside\\private-role"}]}}}' \
            '{"event":"step_update","step_update":{"step_index":5,"state":"DONE","step_type":"checkpoint","title":"PRIVATE_CHECKPOINT"}}' \
            '{"event":"result","result":{"status":"SUCCESS"}}'
        exit 0
        ;;
    transitions)
        actual_cwd=$(pwd -P)
        printf '%s\n' \
            '{"event":"step_update","step_update":{"step_index":1,"state":"ACTIVE","step_type":"tool","tool_info":{"name":"run_command","args":{"CommandLine":"cargo test"}}}}' \
            '{"event":"step_update","step_update":{"step_index":1,"state":"DONE","step_type":"tool","tool_info":{"name":"run_command","args":{"CommandLine":"cargo test"}}}}' \
            '{"event":"step_update","step_update":{"step_index":2,"state":"ACTIVE","step_type":"tool","tool_info":{"name":"view_file","parameters":{"AbsolutePath":"'"$actual_cwd"'/src/lib.rs"}}}}' \
            '{"event":"step_update","step_update":{"step_index":2,"state":"DONE","step_type":"tool","tool_info":{"name":"view_file","parameters":{"AbsolutePath":"'"$actual_cwd"'/src/lib.rs"}}}}' \
            '{"event":"step_update","step_update":{"step_index":3,"state":"ACTIVE","step_type":"tool","tool_info":{"name":"search_web"}}}' \
            '{"event":"step_update","step_update":{"step_index":3,"state":"ERROR","step_type":"tool","tool_info":{"name":"search_web"}}}' \
            '{"event":"step_update","step_update":{"step_index":4,"state":"DONE","step_type":"agent_response","text_delta":"Réponse stable."}}' \
            '{"event":"result","result":{"status":"SUCCESS","response":"Réponse stable."}}'
        exit 0
        ;;
    activity)
        actual_cwd=$(pwd -P)
        printf '%s\n' \
            '{"event":"step_update","step_update":{"step_index":1,"state":"ACTIVE","tool_info":{"name":"run_command","args":{"CommandLine":"cargo test --locked TOKEN=ghp_1234567890abcdef"},"stdout":"RAW_STDOUT_LEAK"}}}' \
            '{"event":"step_update","step_update":{"step_index":2,"state":"DONE","tool_info":{"name":"edit_file","args":{"Path":"'"$actual_cwd"'/src/orchestrator.rs"}}}}' \
            '{"event":"step_update","step_update":{"step_index":3,"state":"ACTIVE","tool_info":{"name":"run_command","args":{"CommandLine":"'\''/usr/bin/meloetta'\'' agent-tool '\''/tmp/mlt-secret/rpc'\'' github_publish '\''{\"commit\":\"abc\"}'\''"}}}}' \
            '{"event":"step_update","step_update":{"step_index":4,"state":"ACTIVE","step_type":"thinking","summary":"Vérification du diff"}}' \
            '{"event":"step_update","step_update":{"step_index":5,"state":"DONE","step_type":"thought","thought":"Contrôle des cas limites"}}' \
            '{"event":"step_update","step_update":{"step_index":6,"state":"DONE","step_type":"reasoning","text":"Analyse explicite"}}' \
            '{"event":"result","result":{"status":"SUCCESS","summary":"Correctif appliqué et vérifié."}}'
        exit 0
        ;;
esac
printf worked > changes.txt
printf '%s\n' '{"event":"result","result":{"status":"SUCCESS"}}'
if [[ "$scenario" == bad_exit ]]; then exit 1; fi
