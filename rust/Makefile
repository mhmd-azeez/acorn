VM := nest
BLOB := images/blob.bin
TARGET := /tmp/acorn-target

.PHONY: all build run clean blob dtb init initrd

all: run

blob:
	limactl shell $(VM) -- sh -c 'gcc -c ../c/blob.S -o /tmp/blob.o && objcopy -O binary /tmp/blob.o $(BLOB)'

dtb:
	@test -f images/initrd.cpio || { echo "no images/initrd.cpio: run 'make initrd' first"; exit 1; }
	@end=$$(printf '0x%x' $$((0x48000000 + $$(stat -f%z images/initrd.cpio)))); \
	sed "s/@INITRD_END@/$$end/" images/linux.dts.in > images/linux.dts; \
	limactl shell $(VM) -- dtc -I dts -O dtb -o images/linux.dtb images/linux.dts

build:
	limactl shell $(VM) -- env CARGO_TARGET_DIR=/tmp/acorn-target cargo build

run:
	limactl shell $(VM) -- env CARGO_TARGET_DIR=/tmp/acorn-target cargo run -- blob

run-linux:
	limactl shell $(VM) -- env CARGO_TARGET_DIR=/tmp/acorn-target cargo run -- linux
# guest /init: static, so it runs in an initramfs with no libc
init:
	limactl shell $(VM) -- env CARGO_TARGET_DIR=$(TARGET) RUSTFLAGS="-C target-feature=+crt-static" cargo build --release --bin init --target aarch64-unknown-linux-gnu

initrd: init
	limactl shell $(VM) -- sh -c 'rm -rf /tmp/initrd && mkdir -p /tmp/initrd && cp $(TARGET)/aarch64-unknown-linux-gnu/release/init /tmp/initrd/init && chmod +x /tmp/initrd/init && cd /tmp/initrd && find . | cpio -o -H newc > $(CURDIR)/images/initrd.cpio'

clean:
	limactl shell $(VM) -- rm -rf /tmp/acorn-target
