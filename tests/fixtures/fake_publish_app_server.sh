set -eu

test -z "${MELOETTA_GITHUB_PUBLISH_TOKEN+x}"
test -z "${MELOETTA_GIT_PUSH_CREDENTIAL+x}"
test -z "${MELOETTA_TEST_SECRET+x}"

receive() {
    IFS= read -r message
    printf '%s\n' "$message" >> protocol-received
}

receive
case "$message" in *'"method":"initialize"'*'"experimentalApi":true'*) ;; *) exit 2 ;; esac
printf '%s\n' '{"id":1,"result":{}}'
receive
case "$message" in *'"method":"initialized"'*) ;; *) exit 2 ;; esac
receive
case "$message" in *'"method":"thread/start"'*'"name":"github_publish"'*'"type":"function"'*) ;; *) exit 2 ;; esac
printf '%s\n' '{"id":2,"result":{"thread":{"id":"fixture-thread"}}}'
receive
case "$message" in *'"method":"turn/start"'*'"networkAccess":false'*'/.git"'*) ;; *) exit 2 ;; esac
printf '%s\n' '{"id":"turn-1","result":{"turn":{"id":"fixture-turn"}}}'
if test -f close-input; then
    exec 0<&-
    cat tool-calls
    exit "$(cat close-input)"
fi
while IFS= read -r call <&3; do
    printf '%s\n' "$call"
    receive
    printf '%s\n' "$message" >> tool-results
done 3< tool-calls
if test -f quota-after-tools; then
    printf '%s\n' '{"method":"turn/completed","params":{"threadId":"fixture-thread","turn":{"id":"fixture-turn","status":"failed","error":{"codexErrorInfo":"usageLimitExceeded"}}}}'
    exit 0
fi
printf '%s\n' '{"method":"turn/completed","params":{"threadId":"fixture-thread","turn":{"id":"fixture-turn","status":"completed"}}}'
while IFS= read -r message; do
    printf '%s\n' "$message" >> protocol-received
    exit 2
done
