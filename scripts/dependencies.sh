#!/bin/bash

set -e

[[ ${UID} == "0" ]] || SUDO="sudo"

# Source common apt utilities
# Handle both cases: script in subdirectory or current directory
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")" && pwd)"
if [ -f "${SCRIPT_DIR}/apt_utils.sh" ]; then
    source "${SCRIPT_DIR}/apt_utils.sh"
elif [ -f "./apt_utils.sh" ]; then
    source "./apt_utils.sh"
else
    echo "Error: apt_utils.sh not found in ${SCRIPT_DIR} or current directory" >&2
    exit 1
fi

ESSENTIAL_PACKAGES=(
    ca-certificates
    curl
    git
    gnupg
    jq
    lsb-release
    protobuf-compiler
    ripgrep
    software-properties-common
    zstd
    wget
)

# `dpkg -s` also succeeds for removed packages that left config files; match `db:Status-Status`.
function package_installed() {
    command -v dpkg-query &>/dev/null || return 1
    [[ "$(dpkg-query -W -f='${db:Status-Status}' "$1" 2>/dev/null)" == "installed" ]]
}

# Logs installed packages that have a newer candidate in the apt index. Never fails.
function report_newer_versions() {
    local package installed_version candidate_version
    for package in "$@"; do
        installed_version=$(dpkg-query -W -f='${Version}' "${package}" 2>/dev/null) || continue
        candidate_version=$(apt-cache policy "${package}" 2>/dev/null \
            | awk '/Candidate:/ {print $2}') || continue
        [[ -n "${candidate_version}" && "${candidate_version}" != "(none)" ]] || continue
        if dpkg --compare-versions "${candidate_version}" gt "${installed_version}"; then
            echo "${package}: newer version available (${installed_version} -> ${candidate_version})"
        fi
    done
}

function install_essential_deps_linux() {
    log_step "dependencies" "Checking essential Linux dependencies..."
    local package missing_packages=() installed_packages=()
    for package in "${ESSENTIAL_PACKAGES[@]}"; do
        if package_installed "${package}"; then
            installed_packages+=("${package}")
        else
            missing_packages+=("${package}")
        fi
    done

    if [ "${#missing_packages[@]}" -gt 0 ]; then
        log_step "dependencies" "Installing missing packages: ${missing_packages[*]}"
        $SUDO bash -c "$(declare -f apt_update_with_retry); $(declare -f apt_install_with_retry)"'
            set -e
            apt_update_with_retry
            for package in "$@"; do
                apt_install_with_retry -y "${package}"
            done
        ' _ "${missing_packages[@]}"
    # Best-effort and time-bounded, since an unreachable mirror can make apt hang.
    elif ! $SUDO timeout 60 apt-get update --error-on=any -o Acquire::Retries=0 \
        -o Acquire::http::Timeout=10 -o Acquire::https::Timeout=10; then
        log_step "dependencies" "apt index refresh failed, skipping the newer-version check"
        return 0
    fi

    report_newer_versions "${installed_packages[@]}" || true
    log_step "dependencies" "Essential Linux dependencies are installed"
}

function main() {
    log_step "dependencies" "Starting dependencies installation..."
    [ "$(uname)" = "Linux" ] && install_essential_deps_linux
    "${SCRIPT_DIR}/install_llvm19.sh"
    log_step "dependencies" "All dependencies installed successfully!"
}

main "$@"
