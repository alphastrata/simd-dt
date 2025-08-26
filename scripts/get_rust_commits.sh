#!/bin/bash

# This script clones the Rust repository and extracts the commit timestamps.

set -e

REPO_DIR="rust-repo"
OUTPUT_FILE="test_data/rust-commit-history.txt"

# Create the test_data directory if it doesn't exist
mkdir -p test_data

# Clone the Rust repository if it doesn't exist
if [ ! -d "$REPO_DIR" ]; then
    echo "Cloning the Rust repository..."
    git clone --bare https://github.com/rust-lang/rust.git "$REPO_DIR"
else
    echo "Rust repository already exists. Fetching updates..."
    (cd "$REPO_DIR" && git fetch)
fi

# Extract the commit timestamps
echo "Extracting commit timestamps..."
(cd "$REPO_DIR" && git log --format="%ct" > "../$OUTPUT_FILE")

echo "Done. Timestamps saved to $OUTPUT_FILE"
