#!/usr/bin/env bash
set -euo pipefail

REPO="dipankar/imagine-cli"
BINARY_NAME="imagine"
INSTALL_DIR="${INSTALL_DIR:-$HOME/.local/bin}"

info() { printf "\033[1;34m==>\033[0m %s\n" "$1"; }
success() { printf "\033[1;32m==>\033[0m %s\n" "$1"; }
warn() { printf "\033[1;33m==>\033[0m %s\n" "$1"; }
error() { printf "\033[1;31m==>\033[0m %s\n" "$1" >&2; }

detect_platform() {
    local os arch
    os="$(uname -s)"
    arch="$(uname -m)"

    case "$os" in
        Linux)  os="linux" ;;
        Darwin) os="darwin" ;;
        *)      error "Unsupported OS: $os"; return 1 ;;
    esac

    case "$arch" in
        x86_64|amd64)   arch="x86_64" ;;
        aarch64|arm64)  arch="aarch64" ;;
        *)              error "Unsupported architecture: $arch"; return 1 ;;
    esac

    echo "${os}-${arch}"
}

install_from_release() {
    info "Attempting to install from GitHub release..."

    if ! command -v curl &>/dev/null && ! command -v wget &>/dev/null; then
        warn "Neither curl nor wget found, skipping release download"
        return 1
    fi

    local platform
    platform="$(detect_platform)" || return 1

    # Fetch latest release tag
    local latest_url="https://api.github.com/repos/${REPO}/releases/latest"
    local release_json

    if command -v curl &>/dev/null; then
        release_json="$(curl -fsSL "$latest_url" 2>/dev/null)" || { warn "No releases found"; return 1; }
    else
        release_json="$(wget -qO- "$latest_url" 2>/dev/null)" || { warn "No releases found"; return 1; }
    fi

    local tag
    tag="$(echo "$release_json" | grep '"tag_name"' | head -1 | sed 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/')"

    if [ -z "$tag" ]; then
        warn "Could not determine latest release tag"
        return 1
    fi

    info "Latest release: $tag"

    # Try common binary asset naming patterns
    local asset_names=(
        "${BINARY_NAME}-${tag}-${platform}"
        "${BINARY_NAME}-${platform}"
        "${BINARY_NAME}-${tag}-${platform}.tar.gz"
        "${BINARY_NAME}-${platform}.tar.gz"
    )

    local download_url=""
    for name in "${asset_names[@]}"; do
        local try_url="https://github.com/${REPO}/releases/download/${tag}/${name}"
        if command -v curl &>/dev/null; then
            if curl -fsSL --head "$try_url" &>/dev/null; then
                download_url="$try_url"
                break
            fi
        else
            if wget -q --spider "$try_url" 2>/dev/null; then
                download_url="$try_url"
                break
            fi
        fi
    done

    if [ -z "$download_url" ]; then
        warn "No prebuilt binary found for platform: $platform"
        return 1
    fi

    info "Downloading from $download_url"

    local tmpdir
    tmpdir="$(mktemp -d)"
    trap "rm -rf '$tmpdir'" EXIT

    local tmpfile="${tmpdir}/${BINARY_NAME}"

    if command -v curl &>/dev/null; then
        curl -fsSL -o "$tmpfile" "$download_url"
    else
        wget -qO "$tmpfile" "$download_url"
    fi

    # Handle tarball vs raw binary
    if file "$tmpfile" | grep -q "gzip"; then
        tar -xzf "$tmpfile" -C "$tmpdir"
        # Find the binary in extracted files
        local extracted
        extracted="$(find "$tmpdir" -name "$BINARY_NAME" -type f ! -name "*.tar.gz" | head -1)"
        if [ -z "$extracted" ]; then
            error "Could not find $BINARY_NAME in archive"
            return 1
        fi
        tmpfile="$extracted"
    fi

    mkdir -p "$INSTALL_DIR"
    chmod +x "$tmpfile"
    mv "$tmpfile" "${INSTALL_DIR}/${BINARY_NAME}"

    success "Installed $BINARY_NAME $tag to ${INSTALL_DIR}/${BINARY_NAME}"
    return 0
}

install_from_source() {
    info "Building from source..."

    if ! command -v cargo &>/dev/null; then
        error "Rust toolchain not found. Install it from https://rustup.rs"
        exit 1
    fi

    # Determine source directory
    local src_dir=""

    # Check if we're inside the repo checkout
    if [ -f "Cargo.toml" ] && grep -q 'name = "imagine-api"' Cargo.toml 2>/dev/null; then
        src_dir="."
    elif [ -f "$(dirname "$0")/Cargo.toml" ] && grep -q 'name = "imagine-api"' "$(dirname "$0")/Cargo.toml" 2>/dev/null; then
        src_dir="$(dirname "$0")"
    else
        # Clone the repo
        info "Cloning ${REPO}..."
        local tmpdir
        tmpdir="$(mktemp -d)"
        trap "rm -rf '$tmpdir'" EXIT
        git clone --depth 1 "https://github.com/${REPO}.git" "$tmpdir"
        src_dir="$tmpdir"
    fi

    info "Compiling (release mode)..."
    cargo build --release --manifest-path "${src_dir}/Cargo.toml"

    local built_binary="${src_dir}/target/release/${BINARY_NAME}"
    if [ ! -f "$built_binary" ]; then
        error "Build succeeded but binary not found at $built_binary"
        exit 1
    fi

    mkdir -p "$INSTALL_DIR"
    cp "$built_binary" "${INSTALL_DIR}/${BINARY_NAME}"
    chmod +x "${INSTALL_DIR}/${BINARY_NAME}"

    success "Built and installed $BINARY_NAME to ${INSTALL_DIR}/${BINARY_NAME}"
}

main() {
    echo ""
    echo "  imagine - Give your AI agent the ability to see and create."
    echo ""

    # Try release first, fall back to source
    if install_from_release; then
        true
    else
        warn "Release install failed, falling back to building from source"
        echo ""
        install_from_source
    fi

    echo ""

    # Check PATH
    if ! echo "$PATH" | tr ':' '\n' | grep -qx "$INSTALL_DIR"; then
        warn "$INSTALL_DIR is not in your PATH. Add it:"
        echo ""
        echo "  export PATH=\"${INSTALL_DIR}:\$PATH\""
        echo ""
    fi

    # Verify
    if command -v "$BINARY_NAME" &>/dev/null; then
        success "$("$BINARY_NAME" --version)"
    else
        success "Installed to ${INSTALL_DIR}/${BINARY_NAME}"
    fi

    echo ""
    echo "  Next steps:"
    echo "    export OPENROUTER_API_KEY=\"sk-or-...\""
    echo "    imagine models list"
    echo "    imagine install-skill    # for Claude Code integration"
    echo ""
}

main "$@"
