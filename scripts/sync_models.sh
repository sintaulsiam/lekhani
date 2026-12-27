#!/usr/bin/env bash
# ══════════════════════════════════════════════════════════════════════════════
# Lekhani Dictionary & Model Sync Script (Single Source of Truth: lekhani-engine)
# ══════════════════════════════════════════════════════════════════════════════
# Synchronizes runtime binary models and dictionary assets from lekhani-engine
# into this repository's local data/dictionaries/ directory for builds/packaging.
#
# Usage:
#   ./scripts/sync_models.sh          # Pull from lekhani-engine -> local (default)
#   ./scripts/sync_models.sh --check  # Verify MD5 parity without copying
#   ./scripts/sync_models.sh --push   # Push local -> lekhani-engine
# ══════════════════════════════════════════════════════════════════════════════

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
LOCAL_DIR="$REPO_ROOT/data/dictionaries"
ENGINE_DIR="${LEKHANI_ENGINE_DATA:-$REPO_ROOT/../lekhani-engine/data}/dictionaries"

ACTION="${1:---pull}"

# Excluded from desktop sync (~7.3 MB dead weight):
# - dictionary.json / phonetic_overrides.json: desktop runtime loads compiled
#   dictionary.bin / phonetic_overrides.bin exclusively (JSONs stay in
#   lekhani-engine as source files for training/eval tools).
# - english_dict.bin: unused by desktop crates and lekhani-engine runtime.
SYNC_FILES=(
    "dictionary.bin"
    "bengali_lm.bin"
    "english_lm.bin"
    "bengali_gru_v2.bin"
    "bengali_vocab_v2.json"
    "bengali_embeddings.bin"
    "phonetic_overrides.bin"
    "pragyan_unit_lm.bin"
    "seq2seq_transliterator_int8.bin"
    "autocorrect.json"
    "suffix.json"
    "rank_weights_v2.json"
)

if [ ! -d "$ENGINE_DIR" ]; then
    echo "ERROR: lekhani-engine dictionaries directory not found: $ENGINE_DIR" >&2
    exit 1
fi

mkdir -p "$LOCAL_DIR"

check_sync() {
    local all_matched=true
    printf "\n%-32s | %-10s | %-10s | %-8s\n" "File" "Engine" "Local" "Status"
    printf -- "---------------------------------+------------+------------+---------\n"

    for file in "${SYNC_FILES[@]}"; do
        local src="$ENGINE_DIR/$file"
        local dst="$LOCAL_DIR/$file"
        local e_md5="MISSING"
        local l_md5="MISSING"

        if [ -f "$src" ]; then
            e_md5=$(md5sum "$src" | awk '{print substr($1,1,10)}')
        fi
        if [ -f "$dst" ]; then
            l_md5=$(md5sum "$dst" | awk '{print substr($1,1,10)}')
        fi

        local status="MISMATCH"
        if [ "$e_md5" = "$l_md5" ] && [ "$e_md5" != "MISSING" ]; then
            status="MATCH"
        else
            all_matched=false
        fi

        printf "%-32s | %-10s | %-10s | %-8s\n" "$file" "$e_md5" "$l_md5" "$status"
    done
    echo ""
    if [ "$all_matched" = true ]; then
        echo "OK: All models and dictionaries match lekhani-engine."
    else
        echo "WARN: Some files differ or are missing."
        return 1
    fi
}

case "$ACTION" in
    --check|-c)
        check_sync
        ;;
    --pull|-p)
        echo "Pulling models from lekhani-engine ($ENGINE_DIR -> $LOCAL_DIR)..."
        for file in "${SYNC_FILES[@]}"; do
            if [ -f "$ENGINE_DIR/$file" ]; then
                cp -f "$ENGINE_DIR/$file" "$LOCAL_DIR/$file"
            else
                echo "SKIP: $file (missing in lekhani-engine)"
            fi
        done
        check_sync
        ;;
    --push)
        echo "Pushing models to lekhani-engine ($LOCAL_DIR -> $ENGINE_DIR)..."
        for file in "${SYNC_FILES[@]}"; do
            if [ -f "$LOCAL_DIR/$file" ]; then
                cp -f "$LOCAL_DIR/$file" "$ENGINE_DIR/$file"
            else
                echo "SKIP: $file (missing locally)"
            fi
        done
        check_sync
        ;;
    *)
        echo "Usage: $0 [--pull|--check|--push]" >&2
        exit 1
        ;;
esac
