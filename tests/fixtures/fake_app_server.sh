set -eu

test -z "${MELOETTA_TEST_SECRET+x}"
log_dir=${2:-.}
printf '%s\n' "$PWD" > fixture-working-directory
printf 'started\n' >> "$log_dir/fixture-processes"
IFS= read -r message
case "$message" in *'"method":"initialize"'*) ;; *) exit 2 ;; esac
printf '%s\n' '{"id":1,"result":{}}'
IFS= read -r message
case "$message" in *'"method":"initialized"'*) ;; *) exit 2 ;; esac
IFS= read -r message
if [ "${1:-}" = record ]; then
    printf '%s\n' "$message" >> "$log_dir/fixture-thread-requests"
    case "$message" in *'"method":"thread/start"'*) ;; *) exit 2 ;; esac
else
    case "$message" in *'"method":"thread/start"'*'"sandbox":"workspace-write"'*) ;; *) exit 2 ;; esac
fi
printf '%s\n' '{"id":2,"result":{"thread":{"id":"fixture-thread"}}}'
IFS= read -r message
printf '%s\n' "$message" >> "$log_dir/fixture-turn-requests"
case "$message" in *'"id":"turn-1"'*) ;; *) exit 2 ;; esac
if [ "${1:-}" = record ]; then
    case "$message" in *'"method":"turn/start"'*) ;; *) exit 2 ;; esac
else
    case "$message" in *'"method":"turn/start"'*'"text":"fixture prompt"'*) ;; *) exit 2 ;; esac
fi
case "${1:-}" in
    request_secret)
        echo '{"id":"turn-1","error":{"code":-32000,"message":"opaque!credential@value"}}'
        exit 0
        ;;
    turn_secret)
        echo '{"id":"turn-1","result":{"turn":{"id":"fixture-turn"}}}'
        printf '{"method":"turn/completed","params":{"threadId":"fixture-thread","turn":{"id":"fixture-turn","status":"failed","error":{"message":"%0494d opaque!credential@value"}}}}\n' 0
        exit 0
        ;;
    usageLimitExceeded|request_quota|unauthorized|rateLimitExceeded|serverOverloaded)
        if [[ "$1" == request_quota ]]; then
            echo '{"id":"turn-1","error":{"code":-32000,"message":"Usage limit","data":{"codexErrorInfo":"usageLimitExceeded"}}}'
        else
            echo '{"id":"turn-1","result":{"turn":{"id":"fixture-turn"}}}'
            echo '{"method":"account/rateLimits/updated","params":{"rateLimits":{"primary":{"usedPercent":100,"resetsAt":4000000000},"secondary":{"usedPercent":50,"resetsAt":4100000000}}}}'
            printf '{"method":"turn/completed","params":{"threadId":"fixture-thread","turn":{"id":"fixture-turn","status":"failed","error":{"codexErrorInfo":"%s"}}}}\n' "$1"
        fi
        exit 0
        ;;
esac
printf 'fixture-turn\n' >> "$log_dir/fixture-turns"
if [ "${1:-}" = metrics ]; then
    printf '%s\n' '{"method":"thread/tokenUsage/updated","params":{"threadId":"fixture-thread","tokenUsage":{"total":{"inputTokens":12,"outputTokens":3,"totalTokens":15},"last":{"inputTokens":99}}}}'
fi
printf '%s\n' '{"id":"turn-1","result":{"turn":{"id":"fixture-turn"}}}'
printf '%s\n' '{"id":7,"method":"item/commandExecution/requestApproval","params":{}}'
IFS= read -r message
case "$message" in *'"id":7'*'"decision":"decline"'*) ;; *) exit 2 ;; esac
if [ "${1:-}" = metrics ]; then
    printf '%s\n' \
        '{"method":"codex/event/token_count","params":{"conversationId":"fixture-thread","msg":{"info":{"total_token_usage":{"input_tokens":12,"output_tokens":3,"total_tokens":15},"last_token_usage":{"input_tokens":99}},"rate_limits":{"primary":{"used_percent":10}}}}}' \
        '{"method":"account/rateLimits/updated","params":{"rateLimits":{"primary":{"usedPercent":20}}}}' \
        '{"method":"thread/tokenUsage/updated","params":{"threadId":"fixture-thread","tokenUsage":{"total":{"input_tokens":15,"outputTokens":-1,"totalTokens":"bad"}}}}' \
        '{"method":"thread/tokenUsage/updated","params":{"threadId":"fixture-thread","tokenUsage":{"last":{"inputTokens":99}}}}' \
        '{"method":"thread/tokenUsage/updated","params":{"threadId":"other-thread","tokenUsage":{"total":{"inputTokens":99}}}}' \
        '{"method":"codex/event/token_count","params":{"msg":{"info":{"last_token_usage":{"input_tokens":99}},"rate_limits":null}}}' \
        '{"method":"item/completed","params":{"usage":{"input_tokens":99}}}'
fi
if [ "${1:-}" = activity ]; then
    printf '%s\n' \
        '{"method":"item/started","params":{"item":{"type":"commandExecution","command":["cargo","test","--locked","MELOETTA_TOKEN=ghp_1234567890abcdef"]}}}' \
        '{"method":"item/completed","params":{"item":{"type":"commandExecution","command":"cargo test --locked","exitCode":0,"aggregatedOutput":"RAW_COMMAND_OUTPUT_DO_NOT_EXPOSE"}}}' \
        '{"method":"item/completed","params":{"item":{"type":"fileChange","status":"completed","changes":[{"path":"'"$PWD"'/src/orchestrator.rs","diff":"RAW_DIFF_DO_NOT_EXPOSE"}]}}}' \
        '{"method":"item/started","params":{"item":{"type":"mcpToolCall","server":"github","tool":"search","arguments":{"secret":"RAW_TOOL_ARG"}}}}' \
        '{"method":"item/started","params":{"item":{"type":"reasoning","summary":["Analyse des tests"]}}}' \
        '{"method":"item/started","params":{"item":{"type":"commandExecution","command":"cargo fmt"}}}' \
        '{"method":"item/completed","params":{"item":{"type":"commandExecution","command":"cargo fmt","exitCode":0}}}' \
        '{"method":"item/started","params":{"item":{"type":"fileChange","changes":[{"path":"src/lib.rs"}]}}}' \
        '{"method":"item/completed","params":{"item":{"type":"fileChange","status":"completed","changes":[{"path":"src/lib.rs"}]}}}' \
        '{"method":"item/started","params":{"item":{"type":"mcpToolCall","server":"github","tool":"lookup"}}}' \
        '{"method":"item/completed","params":{"item":{"type":"mcpToolCall","server":"github","tool":"lookup","status":"failed"}}}' \
        '{"method":"item/started","params":{"item":{"type":"reasoning","summary":["Analyse"]}}}' \
        '{"method":"item/completed","params":{"item":{"type":"reasoning","summary":["Analyse des contrats"]}}}' \
        '{"method":"item/completed","params":{"item":{"type":"reasoning","summary":["Autre piste"]}}}' \
        '{"method":"item/completed","params":{"item":{"type":"agentMessage","text":"Implémentation terminée avec succès.\nTests verts."}}}'
fi
printf '%s\n' '{"method":"turn/completed","params":{"threadId":"fixture-thread","turn":{"id":"fixture-turn","status":"completed"}}}'
turn_number=1
while IFS= read -r message; do
    printf '%s\n' "$message" >> "$log_dir/fixture-turn-requests"
    turn_number=$((turn_number + 1))
    case "$message" in *"\"id\":\"turn-$turn_number\""*) ;; *) exit 2 ;; esac
    case "$message" in *'"method":"turn/start"'*) ;; *) exit 2 ;; esac
    case "$message" in *'"text":"Continue working on this issue from the current state."'*) ;; *) exit 2 ;; esac
    case "$message" in *'"threadId":"fixture-thread"'*) ;; *) exit 2 ;; esac
    printf 'fixture-turn-%s\n' "$turn_number" >> "$log_dir/fixture-turns"
    status=completed
    if [ "${1:-}" = fail ]; then status=failed; fi
    printf '{"id":"turn-%s","result":{"turn":{"id":"fixture-turn-%s"}}}\n' "$turn_number" "$turn_number"
    printf '{"method":"turn/completed","params":{"threadId":"fixture-thread","turn":{"id":"fixture-turn-%s","status":"%s"}}}\n' "$turn_number" "$status"
done
