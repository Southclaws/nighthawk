#!/usr/bin/env bash
# curl -fsSL https://raw.githubusercontent.com/Southclaws/nighthawk/main/install.sh | bash
# NIGHTHAWK_VERSION selects a release tag. NIGHTHAWK_INSTALL sets the prefix.

set -euo pipefail

fail() {
    printf 'Nighthawk installer: %s\n' "$*" >&2
    exit 1
}

download() {
    curl -fsSL --proto '=https' --retry 2 "$1" -o "$2"
}

main() {
    case "$(uname -s)" in
        Darwin) os=macos ;;
        Linux) os=linux ;;
        *) fail "Expected macOS or Linux. On Windows use install.ps1." ;;
    esac
    case "$(uname -m)" in
        arm64|aarch64) arch=arm64 ;;
        x86_64|amd64) arch=x86_64 ;;
        *) fail "Unsupported CPU: $(uname -m)" ;;
    esac

    prefix=${NIGHTHAWK_INSTALL:-"$HOME/.local"}
    [[ $prefix == /* ]] || fail 'NIGHTHAWK_INSTALL must be an absolute path.'
    bin="$prefix/bin"
    share="$prefix/share/nighthawk"
    releases=https://github.com/Southclaws/nighthawk/releases
    version=${NIGHTHAWK_VERSION:-}
    tag_pattern='v[0-9]+\.[0-9]+(\.[0-9]+)?'
    sums="$releases/latest/download/SHA256SUMS"
    if [[ -n $version ]]; then
        [[ $version =~ ^$tag_pattern$ ]] || fail 'Expected a release tag such as v1.2.'
        sums="$releases/download/$version/SHA256SUMS"
    fi

    mkdir -p "$bin" "$share"
    tmp=$(mktemp -d "$bin/.nighthawk.XXXXXXXX")
    trap 'rm -rf "$tmp"' EXIT

    # The checksum list identifies the exact release even if latest changes mid-install.
    download "$sums" "$tmp/SHA256SUMS"
    pattern="^nighthawk-($tag_pattern)-$os-${arch}[.]tar[.]gz$"
    expected=
    while read -r hash name; do
        if [[ $name =~ $pattern ]]; then
            tag=${BASH_REMATCH[1]}
            [[ -z $expected ]] || fail "Ambiguous release for $os-$arch."
            [[ -z $version || $version == "$tag" ]] || fail "Expected $version, found $tag."
            expected=$hash
            asset=$name
        fi
    done < "$tmp/SHA256SUMS"
    [[ $expected =~ ^[[:xdigit:]]{64}$ ]] || fail "Missing checksum for $os-$arch."

    echo "Downloading $asset"
    download "$releases/download/$tag/$asset" "$tmp/$asset"
    if command -v sha256sum >/dev/null; then
        actual=$(sha256sum "$tmp/$asset")
    else
        actual=$(shasum -a 256 "$tmp/$asset")
    fi
    [[ ${actual%% *} == "$expected" ]] || fail "Checksum mismatch for $asset."

    tar -xzf "$tmp/$asset" -C "$tmp"
    bundle="$tmp/${asset%.tar.gz}"
    exe="$bundle/nighthawk"
    [[ -f $exe && ! -L $exe ]] || fail "Missing executable in $asset."
    chmod +x "$exe"
    reported=$("$exe" --version) || fail 'Downloaded nighthawk failed its version check.'
    [[ $reported == "nighthawk ${tag#v}" || $reported == "nighthawk ${tag#v}.0" ]] ||
        fail "Expected $tag, got $reported."

    # Preserve edits to the studies on reinstall. Replace the CLI on its own filesystem.
    mv "$exe" "$tmp/nighthawk"
    if [[ ! -e $share/$tag ]]; then
        mv "$bundle" "$share/$tag"
    fi
    [[ ! -d $bin/nighthawk ]] || fail "$bin/nighthawk is a directory."
    mv -f "$tmp/nighthawk" "$bin/nighthawk"

    echo "Installed $reported at $bin/nighthawk"
    echo "Examples, manual and licenses: $share/$tag"
    echo "For non-commercial use. Includes Mixbox 2.0 by Secret Weapons (CC BY-NC 4.0)."
    if [[ :$PATH: != *":$bin:"* ]]; then
        # Print literal shell variables for the user's startup file.
        # shellcheck disable=SC2016
        case "${SHELL:-}" in
            */fish) printf 'Add to PATH with: fish_add_path "%s"\n' "$bin" ;;
            */nu) printf 'Add to env.nu: $env.PATH = ($env.PATH | prepend "%s")\n' "$bin" ;;
            *) printf 'Add to your shell profile: export PATH="%s:$PATH"\n' "$bin" ;;
        esac
    fi
    echo "Get started with nighthawk init study or nighthawk guide."
}

main
