#!/usr/bin/env bash
set -euo pipefail

REPO="GraviyDev/afluid"
BIN_NAME="afluid"

say() {
    printf '%s\n' "$*"
}

die() {
    printf 'Error: %s\n' "$*" >&2
    exit 1
}

need() {
    command -v "$1" >/dev/null 2>&1 || die "required command not found: $1"
}

install_dir="${INSTALL_DIR:-$HOME/.local/bin}"
uninstall=0
case "${1:-}" in
    --uninstall | -u | uninstall) uninstall=1 ;;
esac
case "${UNINSTALL:-}" in
    1 | true | TRUE | yes | YES) uninstall=1 ;;
esac

if [ "$uninstall" -eq 1 ]; then
    binary="${install_dir}/${BIN_NAME}"
    if [ -e "$binary" ]; then
        rm -f "$binary"
        say "Removed ${binary}"
    else
        say "${BIN_NAME} is not installed at ${binary}"
    fi
    if [ -d "$install_dir" ]; then
        rmdir "$install_dir" 2>/dev/null || true
    fi
    exit 0
fi

need curl
need tar

case "$(uname -s)" in
    Linux) os="linux" ;;
    Darwin) os="macos" ;;
    *)
        die "unsupported operating system: $(uname -s). On Windows use install.ps1 in PowerShell."
        ;;
esac

case "$(uname -m)" in
    x86_64 | amd64) arch="x86_64" ;;
    arm64 | aarch64 | armv8*) arch="aarch64" ;;
    *) die "unsupported CPU architecture: $(uname -m)" ;;
esac

platform="${os}-${arch}"

if [ -n "${VERSION:-}" ]; then
    tag="$VERSION"
else
    latest_url="$(curl -fsSLI -o /dev/null -w '%{url_effective}' "https://github.com/${REPO}/releases/latest")" ||
        die "failed to resolve the latest release"
    tag="${latest_url##*/}"
    case "$tag" in
        v[0-9]*) ;;
        *) die "could not determine the latest release tag (got: $tag)" ;;
    esac
fi

asset="${BIN_NAME}-${tag}-${platform}.tar.gz"
base_url="https://github.com/${REPO}/releases/download/${tag}"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

say "Installing ${BIN_NAME} ${tag} for ${platform}..."

curl -fsSL "${base_url}/${asset}" -o "${tmp}/${asset}" ||
    die "failed to download ${asset}"
curl -fsSL "${base_url}/SHA256SUMS.txt" -o "${tmp}/SHA256SUMS.txt" ||
    die "failed to download SHA256SUMS.txt"

expected="$(awk -v file="$asset" '$2 == file { print $1; exit }' "${tmp}/SHA256SUMS.txt")"
[ -n "$expected" ] || die "checksum for ${asset} not found in SHA256SUMS.txt"

if command -v sha256sum >/dev/null 2>&1; then
    actual="$(sha256sum "${tmp}/${asset}" | awk '{ print $1 }')"
elif command -v shasum >/dev/null 2>&1; then
    actual="$(shasum -a 256 "${tmp}/${asset}" | awk '{ print $1 }')"
else
    die "neither sha256sum nor shasum is available for checksum verification"
fi

if [ "$actual" != "$expected" ]; then
    die "checksum mismatch for ${asset}"
fi

tar -xzf "${tmp}/${asset}" -C "$tmp"
[ -f "${tmp}/${BIN_NAME}" ] || die "archive did not contain the ${BIN_NAME} binary"

mkdir -p "$install_dir"
if command -v install >/dev/null 2>&1; then
    install -m 755 "${tmp}/${BIN_NAME}" "${install_dir}/${BIN_NAME}"
else
    cp "${tmp}/${BIN_NAME}" "${install_dir}/${BIN_NAME}"
    chmod 755 "${install_dir}/${BIN_NAME}"
fi

if [ "$os" = "macos" ] && command -v xattr >/dev/null 2>&1; then
    xattr -d com.apple.quarantine "${install_dir}/${BIN_NAME}" 2>/dev/null || true
fi

say "Installed ${BIN_NAME} to ${install_dir}/${BIN_NAME}"

case ":${PATH}:" in
    *":${install_dir}:"*) ;;
    *)
        say ""
        say "${install_dir} is not in your PATH yet. Add it with:"
        say "  export PATH=\"${install_dir}:\$PATH\""
        ;;
esac
