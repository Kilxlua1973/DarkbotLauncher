#!/bin/sh
# Type-check and clippy the whole workspace for Windows and macOS on a Linux machine, so that
# mistakes show up before the upload (GitHub compiles there for real, see .github/workflows/ci.yml).
# Nothing is linked, so the C parts of aws-lc/ring and the Windows resource compiler are replaced
# by placeholders that only create empty output files. Needs:
#   rustup target add x86_64-pc-windows-gnu aarch64-apple-darwin
# Usage: scripts/dev/cross-check.sh
set -eu
cd "$(dirname "$0")/../.."
PATH="$PATH:$HOME/.cargo/bin" # where rustup puts cargo, if the shell does not know it
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

cat > "$tmp/cc" <<'CC'
#!/bin/sh
out=""; prev=""
for a in "$@"; do
  [ "$prev" = "-o" ] && out="$a"
  case "$a" in -o?*) out="${a#-o}";; esac
  prev="$a"
done
[ -n "$out" ] && : > "$out"
exit 0
CC
cat > "$tmp/ar" <<'AR'
#!/bin/sh
for a in "$@"; do case "$a" in --version|-V) echo "GNU windres (GNU Binutils) 2.42"; exit 0;; esac; done
for a in "$@"; do case "$a" in *.a|*.lib|*.o|*.res) : > "$a";; esac; done
prev=""
for a in "$@"; do [ "$prev" = "-o" ] && : > "$a"; case "$a" in --output=*) : > "${a#--output=}";; esac; prev="$a"; done
exit 0
AR
chmod +x "$tmp/cc" "$tmp/ar"

# Another clippy knows other warnings, and GitHub counts them as errors.
want=$(sed -n 's/^ *toolchain: *//p' .github/workflows/ci.yml | head -n 1)
have=$(rustc --version | cut -d ' ' -f 2)
[ "$have" = "$want" ] || echo "Note: this is Rust $have, GitHub uses $want. The results can differ."

status=0
for target in x86_64-pc-windows-gnu aarch64-apple-darwin; do
  t=$(echo "$target" | tr '-' '_')
  echo "== $target"
  if ! env "CC_$t=$tmp/cc" "CXX_$t=$tmp/cc" "AR_$t=$tmp/ar" "RC_$t=$tmp/ar" WINDRES="$tmp/ar" \
    AWS_LC_SYS_CMAKE_BUILDER=0 CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}" \
    cargo clippy --target "$target" --workspace --all-targets --target-dir "${CARGO_TARGET_DIR:-target}/cross-$target" -- -D warnings; then
    status=1
  fi
done
exit $status
