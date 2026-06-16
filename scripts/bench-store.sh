#!/usr/bin/env sh
set -eu

cargo test partitioned_store_many_comments_perf -- --ignored --nocapture
