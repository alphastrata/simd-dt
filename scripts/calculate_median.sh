#!/bin/bash

# This script calculates the median timestamp from the commit history file.

set -e

INPUT_FILE="test_data/rust-commit-history.txt"

if [ ! -f "$INPUT_FILE" ]; then
    echo "Error: Commit history file not found. Please run scripts/get_rust_commits.sh first."
    exit 1
fi

# Sort the file numerically and use awk to find the median.
MEDIAN=$(sort -n "$INPUT_FILE" | awk '{ a[i++] = $0 } END { print a[int(i/2)] }')

echo "Median timestamp: $MEDIAN"
