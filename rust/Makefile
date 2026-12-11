VM := nest
BLOB := images/blob.bin

.PHONY: all build run clean blob

all: run

blob:
	limactl shell $(VM) -- sh -c 'gcc -c ../c/blob.S -o /tmp/blob.o && objcopy -O binary /tmp/blob.o $(BLOB)'

build:
	limactl shell $(VM) -- env CARGO_TARGET_DIR=/tmp/oak-target cargo build

run:
	limactl shell $(VM) -- env CARGO_TARGET_DIR=/tmp/oak-target cargo run -- images/blob.bin

clean:
	limactl shell $(VM) -- rm -rf /tmp/oak-target
