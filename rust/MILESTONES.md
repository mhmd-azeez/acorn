# Milestones: from blob to Linux

Current state: the blob runs. RAM at guest `0x1000`, vCPU init with `KVM_ARM_TARGET_GENERIC_V8`
and PSCI 0.2, PC set with `KVM_SET_ONE_REG`, MMIO writes printed, `SYSTEM_OFF` handled.

## Fixed layout for every milestone below

| what | address | notes |
|---|---|---|
| RAM | `0x4000_0000` | 256 MiB |
| kernel `Image` | `0x4020_0000` | 2 MiB aligned, entry is this plus `text_offset` |
| initramfs | `0x4800_0000` | cpio, newc format |
| DTB | `0x4FF0_0000` | 8-byte aligned, must stay below 2 MiB in size |
| UART | `0x0900_0000` | `ns16550a` |
| GIC distributor | `0x0800_0000` | KVM's vGIC, not emulated by us |
| GIC redistributor | `0x080A_0000` | one 0x20000 block per vCPU |

Command line:

```
console=ttyS0 earlycon=uart8250,mmio,0x09000000 keep_bootcon rdinit=/init panic=-1 loglevel=8
```

Nothing may overlap `[load, load + image_size)`. `image_size` includes `.bss`, so it is
larger than the file.

## Entry state

- `x0` = DTB address
- `x1`, `x2`, `x3` = 0
- `PSTATE` = `0x3c5` (EL1h, DAIF masked)
- PC = load address + `text_offset` from the header

## 1. First output from the kernel

Goal: the kernel banner on stdout, then a hang. The hang is success.

- Decompress the kernel. Ubuntu's `vmlinuz` is gzip; the file you want is the uncompressed `Image`.
- Parse the 64-byte header: `text_offset` at `0x08`, `image_size` at `0x10`, magic
  `0x644d5241` at `0x38`. Assert the magic.
- Load the image at `0x4020_0000`, set entry state, run.
- DTB with only `/memory`, `/cpus/cpu@0`, `/chosen` (bootargs, `stdout-path`), and one
  `ns16550a` node. `/cpus/cpu@0` needs `enable-method = "psci"` and a `/psci` node
  (`compatible = "arm,psci-0.2"`, `method = "hvc"`).
- UART stub: write offset `0` prints the byte; read offset `5` returns `0x60`; keep writes to
  offsets 1, 3, 4, 7 in a `[u8; 8]` so probe is happy.

Verify: `Booting Linux on physical CPU 0x0`.

If nothing prints: DTB inside the image span, wrong `text_offset`, `x0` not set, or PSTATE.
Dump PC via `get_one_reg` and compare against the entry address.

## 2. Survive `rest_init`

Goal: boot output continues past the delay-loop calibration instead of stalling.

- Add `/timer` with `compatible = "arm,armv8-timer"` and interrupts `<1 13 4>, <1 14 4>, <1 11 4>, <1 10 4>`.
- Add `/intc` with `compatible = "arm,gic-v3"`, `#interrupt-cells = <3>`, and the dist/redist regs.
- Create the vGIC in KVM: `KVM_CREATE_DEVICE` with `KVM_DEV_TYPE_ARM_VGIC_V3`, set
  `KVM_DEV_ARM_VGIC_GRP_ADDR` for dist and redist, then `KVM_DEV_ARM_VGIC_CTRL_INIT`.
- Timer interrupts are PPIs; they need no vGIC device of our own, only the DTB node.

Verify: log walks past `Calibrating delay loop` and `sched_clock`.

If it stalls there: GIC addresses in the DTB do not match what KVM was told, or the redist
size is wrong (0x20000 per vCPU).

## 3. Reach an init

Goal: `Run /init as init process`, your program's output, then a clean PSCI power off.

- Build a static `/init` (a few lines: write a string, then reboot with `POWER_OFF`).
- Package with `cpio -H newc`. Static binary, mode 0755, include `/dev/console` (5:1) if you
  want the kernel's init to have one.
- Put `linux,initrd-start` and `linux,initrd-end` in `/chosen`, both 64-bit cells, matching
  the real guest addresses.
- `rdinit=/init` in bootargs.

Verify: PID 1's message on the console, and `KVM_EXIT_SYSTEM_EVENT` with shutdown type.

If the kernel runs init but you see no userland output: the 16550 probe failed. Add
`keep_bootcon` and look for `ttyS0 at MMIO` in the log.

## 4. Optional, after boot works

- Move from `earlycon` to the real console driver: implement the remaining 16550 registers
  properly so `/dev/ttyS0` exists without `keep_bootcon`.
- Add a second vCPU: `KVM_ARM_VCPU_INIT` with `KVM_ARM_VCPU_POWER_OFF`, then `KVM_ARM_VCPU_POWER_ON`
  from the PSCI `CPU_ON` handler.
- Virtio: MMIO transport plus `virtio-blk` or `virtio-console`. This is the first real device
  model and the first time the guest writes descriptors you must validate.

## Reading list

- `arch/arm64/booting.rst` in the kernel tree: the entry contract above.
- Firecracker `src/vmm/src/arch/aarch64/fdt.rs` and `gic/gicv3.rs`: the DTB and vGIC setup this
  plan copies.
- vmm-reference `src/vmm/src/arch/aarch64/`: same, in a smaller codebase.
- QEMU `virt` machine: addresses above match it, so a QEMU-generated DTB is a reference to
  diff yours against (`dtc -I dtb -O dts`).
