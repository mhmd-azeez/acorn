use kvm_bindings::{KVM_ARM_TARGET_GENERIC_V8, KVM_ARM_VCPU_PSCI_0_2, KVM_REG_ARM_CORE, KVM_REG_ARM64, KVM_REG_SIZE_U64, KVM_SYSTEM_EVENT_SHUTDOWN, kvm_regs, kvm_userspace_memory_region, kvm_vcpu_init};
use kvm_ioctls::{Kvm, VcpuExit};
use vm_memory::{Bytes, GuestAddress, GuestMemoryBackend, GuestMemoryMmap};
use std::{mem::offset_of};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

// arm64 instructions, 4 bytes each, little-endian; see c/blob.S
const CODE: [u8; 32] = [
    0x01, 0x00, 0x84, 0xd2, // movz x1, #0x2000   dest addr
    0x40, 0x00, 0x80, 0x52, // movz w0, #2        addend
    0x00, 0x00, 0x00, 0x0b, // add  w0, w0, w0    2+2
    0x00, 0xc0, 0x00, 0x11, // add  w0, w0, #48   '0' + 4
    0x20, 0x00, 0x00, 0x39, // strb w0, [x1]      MMIO exit
    0x00, 0x80, 0xb0, 0x52, // movz w0, #0x8400, lsl 16
    0x00, 0x01, 0x80, 0x72, // movk w0, #8        SYSTEM_OFF
    0x02, 0x00, 0x00, 0xd4, // hvc  #0            power off
];

fn main() -> Result<()> {
    println!("Safe Acorn!");

    let kvm = Kvm::new()?;
    assert_eq!(kvm.get_api_version(), 12);

    if !kvm.check_extension(kvm_ioctls::Cap::UserMemory) {
        return Err("KVM_CAP_USER_MEMORY not available".into());
    }

    let vm = kvm.create_vm()?;
    
    let mem: GuestMemoryMmap = GuestMemoryMmap::from_ranges(&[(GuestAddress(0x1000), 0x1000)])?;
    mem.write_slice(&CODE, GuestAddress(0x1000))?;
    
    let region = kvm_userspace_memory_region {
        slot: 0,
        flags: 0,
        guest_phys_addr: 0x1000,
        memory_size: 0x1000,
        userspace_addr: mem.get_host_address(GuestAddress(0x1000))? as u64,
    };

    unsafe { vm.set_user_memory_region(region)? };

    let mut vcpu = vm.create_vcpu(0)?;

    let mut init = kvm_vcpu_init {
        target: KVM_ARM_TARGET_GENERIC_V8,
        ..Default::default()
    };

    init.features[0] = 1u32 << KVM_ARM_VCPU_PSCI_0_2;
    vcpu.vcpu_init(&init)?;

    // yay, we dont need to do the run mmap

    let pc: u64 = 0x1000;
    let id = KVM_REG_ARM64
        | KVM_REG_SIZE_U64
        | KVM_REG_ARM_CORE as u64
        | (offset_of!(kvm_regs, regs.pc) as u64 / 4);

    vcpu.set_one_reg(id, &pc.to_ne_bytes())?;


    match vcpu.run()? {
        VcpuExit::MmioWrite(addr, data) => println!("{addr:#x}, {}", data[0] as char),
        VcpuExit::SystemEvent(t, _) if t == KVM_SYSTEM_EVENT_SHUTDOWN => return Ok(()),
        other => return Err(format!("unexpected exit: {other:?}").into()),
    }


    Ok(())
}
