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
case "$message" in *'"method":"thread/start"'*'"sandbox":"workspace-write"'*) ;; *) exit 2 ;; esac
printf '%s\n' '{"id":2,"result":{"thread":{"id":"fixture-thread"}}}'
IFS= read -r message
printf '%s\n' "$message" >> "$log_dir/fixture-turn-requests"
case "$message" in *'"id":"turn-1"'*) ;; *) exit 2 ;; esac
case "$message" in *'"method":"turn/start"'*'"text":"fixture prompt"'*) ;; *) exit 2 ;; esac
printf 'fixture-turn\n' >> "$log_dir/fixture-turns"
printf '%s\n' '{"id":"turn-1","result":{"turn":{"id":"fixture-turn"}}}'
printf '%s\n' '{"id":7,"method":"item/commandExecution/requestApproval","params":{}}'
IFS= read -r message
case "$message" in *'"id":7'*'"decision":"decline"'*) ;; *) exit 2 ;; esac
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
