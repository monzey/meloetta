#!/bin/sh
set -eu
printf '%s|%s|%s' "${MELOETTA_NTFY_URL-}" "${MELOETTA_NTFY_TOKEN-}" "${SSL_CERT_FILE-}" > notification_env.txt
exit 1
