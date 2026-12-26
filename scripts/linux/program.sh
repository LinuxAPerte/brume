#!/bin/sh
# Builds the program of every package and the one of the installer, target/linux/brume and brume-setup, in a container of Ubuntu 22.04: a program needs a C library
# at least as recent as the one of the system that built it. The folders of the container have no name of an account.
# Needs docker, and the Rust of this computer.
set -eu
cd "$(dirname "$0")/../.."
rust=$(rustc --print sysroot)
mkdir -p target/linux/build target/linux/cargo "$HOME/.cargo/registry"

docker build --network host --tag brume-build - << 'END'
FROM ubuntu:22.04
RUN apt-get update && apt-get install -y --no-install-recommends \
    build-essential pkg-config libgtk-4-dev libwebkitgtk-6.0-dev
END
# The libraries were already fetched: nothing else of the computer nor of the network is needed.
cargo fetch --locked --target x86_64-unknown-linux-gnu
build() {
    docker run --rm --network none --user "$(id -u):$(id -g)" \
        --volume "$rust:/rust:ro" --volume "$PWD/target/linux/cargo:/cargo" --volume "$HOME/.cargo/registry:/cargo/registry" \
        --volume "$PWD:/brume:ro" --volume "$PWD/target/linux/build:/build" --workdir /brume \
        --env CARGO_HOME=/cargo --env CARGO_TARGET_DIR=/build --env CARGO_BUILD_JOBS --env PATH=/rust/bin:/usr/bin:/bin \
        brume-build cargo build --release --locked --offline --package "$1"
    cp "target/linux/build/release/$1" target/linux
}
build brume
build brume-setup
