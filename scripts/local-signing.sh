#!/usr/bin/env bash
# Signs source builds with one self-signed identity kept in its own keychain, so macOS
# privacy grants (Desktop, Documents, microphone) survive rebuilds. Never prompts.
#
#   scripts/local-signing.sh identity      create the identity if needed, print its SHA-1
#   scripts/local-signing.sh sign <app>    sign the nested executables, then the app
set -euo pipefail
shopt -s inherit_errexit 2>/dev/null || true

NAME="Threadline Local Signing"
KEYCHAIN="${THREADLINE_SIGNING_KEYCHAIN:-$HOME/Library/Keychains/threadline-signing.keychain-db}"
SECRET_DIR="${THREADLINE_SIGNING_SECRETS:-$HOME/Library/Application Support/dev.threadline.local-signing}"
PASSWORD_FILE="$SECRET_DIR/keychain-password"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
ENTITLEMENTS="$ROOT/apps/desktop/src-tauri/Entitlements.plist"

log() { echo "local-signing: $*" >&2; }

password() { cat "$PASSWORD_FILE"; }

fingerprint() {
  security find-certificate -c "$NAME" -Z "$KEYCHAIN" 2>/dev/null | awk '/^SHA-1 hash:/ { print $3; exit }'
}

has_identity() {
  # Without -v: the certificate is not in the user's trust settings (adding it would show a dialog), and codesign does not need it to be.
  security find-identity -p codesigning "$KEYCHAIN" 2>/dev/null | grep -q "\"$NAME\""
}

add_to_search_list() {
  local current
  current=$(security list-keychains -d user | sed -e 's/^[[:space:]]*"//' -e 's/"$//')
  if ! grep -qxF "$KEYCHAIN" <<<"$current"; then
    local list=()
    while IFS= read -r k; do [ -n "$k" ] && list+=("$k"); done <<<"$current"
    security list-keychains -d user -s "${list[@]}" "$KEYCHAIN"
  fi
}

opens() {
  # An unlocked keychain accepts any password, so lock it first to really check this one.
  security lock-keychain "$KEYCHAIN" 2>/dev/null || true
  security unlock-keychain -p "$(password)" "$KEYCHAIN" 2>/dev/null
}

create_keychain() {
  mkdir -p "$SECRET_DIR"
  chmod 700 "$SECRET_DIR"
  if [ -f "$KEYCHAIN" ] && { [ ! -f "$PASSWORD_FILE" ] || ! opens; }; then
    log "$KEYCHAIN doesn't open with its saved password; making a new one (macOS will ask for folder access once more)"
    security delete-keychain "$KEYCHAIN" 2>/dev/null || rm -f "$KEYCHAIN"
  fi
  if [ ! -f "$PASSWORD_FILE" ]; then
    (umask 077 && /usr/bin/openssl rand -hex 24 >"$PASSWORD_FILE")
  fi
  if [ ! -f "$KEYCHAIN" ]; then
    security create-keychain -p "$(password)" "$KEYCHAIN"
  fi
  opens || { log "could not unlock $KEYCHAIN"; exit 1; }
  security set-keychain-settings "$KEYCHAIN"
}

create_identity() {
  local work
  work=$(mktemp -d)
  cat >"$work/cert.cnf" <<EOF
[req]
distinguished_name = dn
x509_extensions = ext
prompt = no
[dn]
CN = $NAME
[ext]
basicConstraints = critical, CA:false
keyUsage = critical, digitalSignature
extendedKeyUsage = critical, codeSigning
subjectKeyIdentifier = hash
EOF
  /usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 7300 -sha256 \
    -config "$work/cert.cnf" -keyout "$work/key.pem" -out "$work/cert.pem" 2>/dev/null
  local p12pass
  p12pass=$(/usr/bin/openssl rand -hex 16)
  # LibreSSL's default PKCS#12 ciphers are the ones `security import` reads.
  /usr/bin/openssl pkcs12 -export -name "$NAME" -inkey "$work/key.pem" -in "$work/cert.pem" \
    -out "$work/id.p12" -passout "pass:$p12pass"
  security import "$work/id.p12" -k "$KEYCHAIN" -P "$p12pass" -f pkcs12 -T /usr/bin/codesign >/dev/null
  security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$(password)" "$KEYCHAIN" >/dev/null
  rm -rf "$work"
  log "created \"$NAME\" in $KEYCHAIN"
}

ensure() {
  create_keychain
  add_to_search_list
  if ! has_identity; then
    create_identity
  fi
}

identity() {
  ensure
  local fp
  fp=$(fingerprint)
  [ -n "$fp" ] || { log "no certificate named \"$NAME\" in $KEYCHAIN"; exit 1; }
  echo "$fp"
}

# A Developer ID imported into the signing keychain wins over the self-signed one, so local builds match releases.
developer_id() {
  security find-identity -v -p codesigning "$KEYCHAIN" 2>/dev/null | awk '/"Developer ID Application: / { print $2; exit }'
}

sign_one() {
  local fp=$1 path=$2 id=$3 stamp=--timestamp=none
  shift 3
  [ "$fp" = "$(developer_id)" ] && stamp=--timestamp
  codesign --force "$stamp" --options runtime --keychain "$KEYCHAIN" -s "$fp" -i "$id" "$@" "$path"
}

sign() {
  local app=${1:?usage: local-signing.sh sign <path/to/Threadline.app>}
  [ -d "$app/Contents/MacOS" ] || { log "$app is not an app bundle"; exit 1; }
  local fp main bundle_id
  fp=$(identity)
  fp=$(developer_id)
  [ -n "$fp" ] || fp=$(identity)
  main=$(/usr/libexec/PlistBuddy -c "Print :CFBundleExecutable" "$app/Contents/Info.plist")
  bundle_id=$(/usr/libexec/PlistBuddy -c "Print :CFBundleIdentifier" "$app/Contents/Info.plist")
  local f name
  for f in "$app"/Contents/MacOS/*; do
    name=$(basename "$f")
    [ "$name" = "$main" ] && continue
    file -b "$f" | grep -q "Mach-O" || continue
    case "$name" in
      threadline-voice) sign_one "$fp" "$f" dev.threadline.voice --entitlements "$ENTITLEMENTS" ;;
      threadline) sign_one "$fp" "$f" dev.threadline.cli ;;
      *) sign_one "$fp" "$f" "dev.threadline.${name#threadline-}" ;;
    esac
  done
  sign_one "$fp" "$app" "$bundle_id" --entitlements "$ENTITLEMENTS"
  codesign --verify --deep --strict "$app"
  log "signed $app ($fp)"
}

case "${1:-}" in
  identity) identity ;;
  sign) sign "${2:-}" ;;
  *) echo "usage: $0 identity | sign <path/to/Threadline.app>" >&2; exit 2 ;;
esac
