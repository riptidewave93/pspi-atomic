#!/bin/bash
set -euo pipefail

host=${PSPI_HOST:-dev@pspi.local}
password=${PSPI_PASSWORD:-pspi}

if [ -n "${PSPI_ASKPASS:-}" ]; then
    echo "$password"
    exit
fi

dir=$(cd "$(dirname "$0")" && pwd)
wayland="env XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=wayland-0"

as_root() {
    { echo "$password"; cat; } | PSPI_ASKPASS=1 SSH_ASKPASS="$dir/remote.sh" SSH_ASKPASS_REQUIRE=force \
        ssh -o StrictHostKeyChecking=accept-new -o ControlMaster=auto -o ControlPersist=60 -o ControlPath="${XDG_RUNTIME_DIR:-/tmp}/pspi-%C" \
        "$host" "sudo -S -p '' $1"
}

command=${1:-}
shift || true

case $command in
shot)
    file=${1:-out/remote/shot.png}
    mkdir -p "$(dirname "$file")"
    as_root "$wayland grim -" </dev/null >"$file"
    echo "$file"
    ;;
press)
    as_root "python3 - $*" <"$dir/pad.py"
    ;;
stream)
    as_root "$wayland sh -c 'while grim -t jpeg -; do :; done'" </dev/null
    ;;
*)
    echo "usage: remote.sh shot [FILE] | press BUTTON[+BUTTON][:SECONDS]|SECONDS ... | stream" >&2
    exit 1
    ;;
esac
