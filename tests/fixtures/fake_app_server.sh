set -eu

test -z "${MELOETTA_TEST_SECRET+x}"
printf '%s\n' "$PWD" > fixture-working-directory
IFS= read -r message
case "$message" in *'"method":"initialize"'*) ;; *) exit 2 ;; esac
printf '%s\n' '{"id":1,"result":{}}'
IFS= read -r message
case "$message" in *'"method":"initialized"'*) ;; *) exit 2 ;; esac
IFS= read -r message
case "$message" in *'"method":"thread/start"'*'"sandbox":"workspace-write"'*) ;; *) exit 2 ;; esac
printf '%s\n' '{"id":2,"result":{"thread":{"id":"fixture-thread"}}}'
IFS= read -r message
case "$message" in *'"method":"turn/start"'*'"text":"fixture prompt"'*) ;; *) exit 2 ;; esac
printf '%s\n' '{"id":3,"result":{"turn":{"id":"fixture-turn"}}}'
printf '%s\n' '{"id":7,"method":"item/commandExecution/requestApproval","params":{}}'
IFS= read -r message
case "$message" in *'"id":7'*'"decision":"decline"'*) ;; *) exit 2 ;; esac
printf '%s\n' '{"method":"turn/completed","params":{"threadId":"fixture-thread","turn":{"id":"fixture-turn","status":"completed"}}}'
while IFS= read -r message; do :; done
