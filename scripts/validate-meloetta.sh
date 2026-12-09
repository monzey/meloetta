# Invoke with Bash from a trusted checkout outside the ticket workspaces.
set -eu

if [ "$#" -ne 5 ]; then
    echo "Usage: bash validate-meloetta.sh BWRAP TOOLS_PATH VENDOR WORKSPACE COMMIT" >&2
    exit 125
fi

bubblewrap=$1
tools_path=$2
vendor=$3
workspace=$4
commit=$5

status=0
# Resolve paths within the ticket after entering the sandbox.
"$bubblewrap" --unshare-all --die-with-parent --new-session --clearenv \
    --ro-bind /nix/store /nix/store --proc /proc --dev /dev --tmpfs /tmp \
    --ro-bind "$workspace" /source --ro-bind "$vendor" /vendor \
    --setenv PATH "$tools_path" --setenv HOME /tmp/home --setenv CARGO_HOME /tmp/cargo \
    --setenv GIT_CONFIG_NOSYSTEM 1 --chdir /tmp -- bash --noprofile --norc -c '
    set -eu
    for tool in python3 git cargo rustc rustfmt cc; do
        command -v "$tool" >/dev/null || { echo "Missing tool: $tool" >&2; exit 125; }
    done
    python3 -c "
import socket
import sys
try:
    with socket.socket() as listener:
        listener.bind((\"127.0.0.1\", 0))
        listener.listen()
        with socket.create_connection(listener.getsockname(), timeout=1):
            listener.settimeout(1)
            connection, _ = listener.accept()
            connection.close()
except OSError as error:
    sys.exit(str(error))
" || exit 126
    git --no-replace-objects clone --quiet --local --no-hardlinks --no-checkout --template= -- /source /tmp/tree || exit 125
    cd /tmp/tree
    git --no-replace-objects -c core.hooksPath=/dev/null checkout --quiet --detach "$1" || exit 125
    if [ "$(git --no-replace-objects rev-parse --verify HEAD)" != "$1" ]; then
        echo "Validation checkout does not match $1" >&2
        exit 125
    fi
    cargo fmt --all -- --check || exit 10
    cargo --config '"'"'source.crates-io.replace-with="vendored-sources"'"'"' \
        --config '"'"'source.vendored-sources.directory="/vendor"'"'"' test --offline --locked || exit 10
' validation "$commit" || status=$?

case "$status" in
    0) exit 0 ;;
    10) exit 1 ;;
    125) exit 125 ;;
    126) exit 126 ;;
    *) exit 124 ;;
esac
