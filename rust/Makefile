VM := nest

.PHONY: all build run clean

all: run

build:
	limactl shell $(VM) -- env CARGO_TARGET_DIR=/tmp/oak-target cargo build

run:
	limactl shell $(VM) -- env CARGO_TARGET_DIR=/tmp/oak-target cargo run

clean:
	limactl shell $(VM) -- rm -rf /tmp/oak-target
