#!/bin/sh
# Trae iCloud (solo lectura) a la base local de Ludux.
set -eu
umask 077
ROOT=$(cd "$(dirname "$0")/.." && pwd)
BIN="$ROOT/pruebas/terceros/icloud-cli/target/release"
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
"$BIN/icloud" reminders --secrets keychain sync >/dev/null 2>&1
"$BIN/icloud" reminders --secrets keychain list all --json --limit 1000000 >"$TMP/recordatorios.json"
"$BIN/icloud" reminders --secrets keychain lists >"$TMP/listas.txt"
"$BIN/exportar" >"$TMP/secciones.json"
"$ROOT/target/release/ludux" --importar "$TMP/recordatorios.json" "$TMP/listas.txt" "$TMP/secciones.json"
