#!/usr/bin/env bash
set -eu
[[ ! -t 0 && ! -t 1 && ! -t 2 ]]
[[ -z "${MELOETTA_GITHUB_TOKEN+x}${MELOETTA_GITHUB_PUBLISH_TOKEN+x}${GH_TOKEN+x}${GITHUB_TOKEN+x}${CODEX_HOME+x}" ]]
[[ "${LANG-}" != custom-tracker-secret ]]

prompt_file=""
output_format=""
cwd_arg=""
no_memory=0
model=""
permission_mode=""
sandbox=""

while [[ $# -gt 0 ]]; do
    case "$1" in
        --prompt-file) prompt_file="$2"; shift 2 ;;
        --output-format) output_format="$2"; shift 2 ;;
        --cwd) cwd_arg="$2"; shift 2 ;;
        --no-memory) no_memory=1; shift ;;
        --reasoning-effort) printf "%s" "$2" > effort.txt; shift 2 ;;
        --model) model="$2"; shift 2 ;;
        --permission-mode) permission_mode="$2"; shift 2 ;;
        --sandbox) sandbox="$2"; shift 2 ;;
        *) echo "unexpected argument: $1" >&2; exit 2 ;;
    esac
done

[[ "$output_format" == "stream-json" ]]
[[ "$no_memory" -eq 1 ]]
[[ -n "$prompt_file" && -f "$prompt_file" ]]

actual_cwd=$(pwd -P)
[[ "$cwd_arg" == "$actual_cwd" ]]
[[ "$prompt_file" != "$actual_cwd"/* ]]

printf '%s\n' "$actual_cwd" > cwd.txt
printf '%s\n' "$prompt_file" > prompt_path.txt
stat -c '%a' "$prompt_file" > prompt_mode.txt
cp "$prompt_file" prompt.txt
printf '%s\n%s\n%s\n' "$model" "$permission_mode" "$sandbox" > options.txt
printf '%s\n%s\n' "${XAI_API_KEY-}" "${GROK_HOME-}" > grok_env.txt

scenario=$(cat scenario.txt)
if [[ "$scenario" == auth ]]; then
    echo 'Error: Not signed in. Run `grok login` to authenticate (or `grok login --device-code` if no browser is available).' >&2
    exit 1
fi
if [[ "$scenario" == invalid_json ]]; then
    echo 'not-valid-json'
    exit 0
fi

printf '%s\n' '{"type":"system","subtype":"init","apiKeySource":"login","cwd":"'"$actual_cwd"'","session_id":"grok-test-1","model":"grok-4","permissionMode":"default"}'
printf '%s\n' '{"type":"thinking","subtype":"delta","text":"Checking repo","session_id":"grok-test-1","timestamp_ms":1700000000000}'

case "$scenario" in
    wait)
        exec 2> wait.stderr
        trap 'wait "$worker" || true; printf stopped > stopped.txt; exit 0' TERM
        sleep 30 &
        worker=$!
        echo "$worker" > ready.txt
        wait "$worker"
        ;;
    denied)
        echo 'permission required: Edit calc.py was not run, as a headless run cannot ask for approval' >&2
        ;;
    tool_denied)
        printf '%s\n' '{"type":"tool_call","subtype":"completed","call_id":"call-1","tool_call":{"shellToolCall":{"args":{"command":"ls"},"result":{"spawnError":{"command":"ls","error":"Permission denied by policy"}}}},"session_id":"grok-test-1"}'
        ;;
    result_secret)
        echo '{"type":"result","subtype":"error_during_execution","is_error":true,"errors":["opaque!credential@value"]}'
        exit 1
        ;;
    diagnostic_secret)
        printf 'Error: %0487d opaque!credential@value\n' 0 >&2
        exit 1
        ;;
    diagnostic_error)
        echo 'Error: backend connection dropped' >&2
        exit 1
        ;;
    result_error)
        printf '%s\n' '{"type":"result","subtype":"error_during_execution","is_error":true,"errors":["Execution failed"],"session_id":"grok-test-1"}'
        exit 1
        ;;
    quota_diagnostic)
        echo 'Error: You hit your weekly limit.' >&2
        exit 1
        ;;
    quota_relative)
        printf '%s\n' '{"type":"result","subtype":"error_during_execution","is_error":true,"errors":["You hit your free usage limit. Resets in 1h2m3s."],"session_id":"grok-test-1"}'
        exit 1
        ;;
    quota_rfc3339)
        echo 'Error: Usage limit reached. Resets at 2030-01-02T03:04:05Z.' >&2
        exit 1
        ;;
    auth_conflict)
        echo 'Error: Not signed in. Run `grok login` to authenticate.' >&2
        printf '%s\n' '{"type":"result","subtype":"error_during_execution","is_error":true,"errors":["You hit your weekly limit."],"session_id":"grok-test-1"}'
        exit 1
        ;;
    truncated)
        exit 0
        ;;
    usage)
        printf '%s\n' \
            '{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"step 1"}],"usage":{"inputTokens":10,"outputTokens":2}},"session_id":"grok-test-1"}' \
            '{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"step 2"}],"usage":{"inputTokens":"bad","outputTokens":-1}},"session_id":"grok-test-1"}' \
            '{"type":"result","subtype":"success","duration_ms":420,"duration_api_ms":420,"is_error":false,"result":"done","session_id":"grok-test-1","usage":{"inputTokens":30,"cacheReadTokens":60,"cacheWriteTokens":10,"outputTokens":7,"reasoningTokens":3}}'
        exit 0
        ;;
    result_usage)
        printf '%s\n' '{"type":"result","subtype":"success","is_error":false,"session_id":"grok-test-1","usage":{"output_tokens":0,"total_tokens":25}}'
        exit 0
        ;;
    activity)
        printf '%s\n' \
            '{"type":"tool_call","subtype":"started","call_id":"c1","tool_call":{"shellToolCall":{"args":{"command":"cargo test --locked XAI_API_KEY=xai-secret123456"}}},"session_id":"grok-test-1"}' \
            '{"type":"tool_call","subtype":"completed","call_id":"c2","tool_call":{"editToolCall":{"args":{"path":"'"$actual_cwd"'/src/dashboard.rs"}}},"session_id":"grok-test-1"}' \
            '{"type":"tool_call","subtype":"started","call_id":"c3","tool_call":{"shellToolCall":{"args":{"command":"'\''/usr/bin/meloetta'\'' agent-tool '\''/tmp/mlt-secret/rpc'\'' github_handoff '\''{}'\''"}}},"session_id":"grok-test-1"}' \
            '{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Modifications terminées"}]},"session_id":"grok-test-1"}' \
            '{"type":"result","subtype":"success","is_error":false,"result":"Tour Grok réussi.","session_id":"grok-test-1"}'
        exit 0
        ;;
    thinking_stream)
        printf '%s\n' '{"type":"thinking","subtype":"completed","session_id":"grok-test-1"}'
        long=$(printf 'é%.0s' $(seq 1 220))
        printf '%s\n' "{\"type\":\"thinking\",\"subtype\":\"delta\",\"text\":\"${long}\",\"session_id\":\"grok-test-1\"}"
        printf '%s\n' \
            '{"type":"thinking","subtype":"completed","session_id":"grok-test-1"}' \
            '{"type":"thinking","subtype":"completed","session_id":"grok-test-1"}' \
            '{"type":"thinking","subtype":"delta","text":"Suite ","session_id":"grok-test-1"}' \
            '{"type":"thinking","subtype":"delta","text":"du ","session_id":"grok-test-1"}' \
            '{"type":"thinking","subtype":"delta","text":"raisonnement","session_id":"grok-test-1"}' \
            '{"type":"thinking","subtype":"completed","session_id":"grok-test-1"}' \
            '{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Première phrase."}]},"session_id":"grok-test-1"}' \
            '{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Deuxième phrase."}]},"session_id":"grok-test-1"}' \
            '{"type":"result","subtype":"success","is_error":false,"result":"Première phrase.Deuxième phrase.","session_id":"grok-test-1"}'
        exit 0
        ;;
    transitions)
        printf '%s\n' \
            '{"type":"tool_call","subtype":"started","call_id":"c1","tool_call":{"shellToolCall":{"args":{"command":"cargo test"}}},"session_id":"grok-test-1"}' \
            '{"type":"tool_call","subtype":"completed","call_id":"c1","tool_call":{"shellToolCall":{"args":{"command":"cargo test"},"result":{}}},"session_id":"grok-test-1"}' \
            '{"type":"tool_call","subtype":"started","call_id":"c2","tool_call":{"editToolCall":{"args":{"path":"src/lib.rs"}}},"session_id":"grok-test-1"}' \
            '{"type":"tool_call","subtype":"completed","call_id":"c2","tool_call":{"editToolCall":{"args":{"path":"src/lib.rs"}}},"session_id":"grok-test-1"}' \
            '{"type":"tool_call","subtype":"started","call_id":"c3","tool_call":{"function":{"name":"search"}},"session_id":"grok-test-1"}' \
            '{"type":"tool_call","subtype":"completed","call_id":"c3","tool_call":{"function":{"name":"search","result":{"error":"boom"}}},"session_id":"grok-test-1"}' \
            '{"type":"result","subtype":"success","is_error":false,"result":"Seul.","session_id":"grok-test-1"}'
        exit 0
        ;;
    success)
        printf '%s\n' '{"type":"tool_call","subtype":"started","call_id":"c1","tool_call":{"shellToolCall":{"args":{"command":"cargo test"}}},"session_id":"grok-test-1"}'
        printf '%s\n' '{"type":"tool_call","subtype":"completed","call_id":"c1","tool_call":{"shellToolCall":{"args":{"command":"cargo test"},"result":{"failure":{"command":"cargo test","exitCode":1,"stdout":"1 failed"}}}},"session_id":"grok-test-1"}'
        ;;
esac

printf worked > changes.txt
printf '%s\n' '{"type":"result","subtype":"success","duration_ms":120,"duration_api_ms":120,"is_error":false,"result":"ok","session_id":"grok-test-1"}'
if [[ "$scenario" == bad_exit ]]; then exit 1; fi
