use kvm_bindings::{KVM_ARM_IRQ_TYPE_SPI, KVM_ARM_TARGET_GENERIC_V8, KVM_ARM_VCPU_PSCI_0_2, KVM_DEV_ARM_VGIC_CTRL_INIT, KVM_DEV_ARM_VGIC_GRP_ADDR, KVM_DEV_ARM_VGIC_GRP_CTRL, KVM_REG_ARM_CORE, KVM_REG_ARM64, KVM_REG_SIZE_U64, KVM_SYSTEM_EVENT_SHUTDOWN, KVM_VGIC_V3_ADDR_TYPE_DIST, KVM_VGIC_V3_ADDR_TYPE_REDIST, kvm_create_device, kvm_device_attr, kvm_device_type_KVM_DEV_TYPE_ARM_VGIC_V3, kvm_regs, kvm_userspace_memory_region, kvm_vcpu_init};
use kvm_ioctls::{Kvm, VcpuExit};
use vm_memory::{Bytes, GuestAddress, GuestMemoryBackend, GuestMemoryMmap};
use vm_superio::{Serial, Trigger};
use std::{mem::offset_of};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> Result<()> {
    println!("Safe Acorn!");
   
    let path = std::env::args().nth(1).ok_or("usage: acorn <image>")?;

    match path.as_str() {
        "blob" => run_blob(),
        "linux" => run_linux(),
        other => return Err(format!("unknown image: {other}").into()),
    }
}

fn run_blob() -> Result<()> { 

    let image = std::fs::read("images/blob.bin")?;

    let kvm = Kvm::new()?;
    assert_eq!(kvm.get_api_version(), 12);

    if !kvm.check_extension(kvm_ioctls::Cap::UserMemory) {
        return Err("KVM_CAP_USER_MEMORY not available".into());
    }

    let vm = kvm.create_vm()?;
    
    let mem: GuestMemoryMmap = GuestMemoryMmap::from_ranges(&[(GuestAddress(0x1000), 0x1000)])?;
    mem.write_slice(&image, GuestAddress(0x1000))?;
    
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

    loop {
        match vcpu.run()? {
            VcpuExit::MmioWrite(addr, data) => println!("{addr:#x}, {}", data[0] as char),
            VcpuExit::SystemEvent(t, _) if t == KVM_SYSTEM_EVENT_SHUTDOWN => break,
        other => return Err(format!("unexpected exit: {other:?}").into()),
        }
    }


    Ok(())
}

fn run_linux() -> Result<()> {

    let image = std::fs::read("images/linux.bin")?;

    let kvm = Kvm::new()?;
    assert_eq!(kvm.get_api_version(), 12);

    if !kvm.check_extension(kvm_ioctls::Cap::UserMemory) {
        return Err("KVM_CAP_USER_MEMORY not available".into());
    }

    let vm = std::sync::Arc::new(kvm.create_vm()?);

    let dtb = std::fs::read("images/linux.dtb")?;

    const GUEST_REGION_START: u64 = 0x4000_0000;
    const GUEST_REGION_SIZE: u64 = 256 << 20;
    const KERNEL_ADDR: u64 = 0x4020_0000;
    const DBT_ADDR: u64 = 0x4FF0_0000;
    const INIT_ADDR: u64 = 0x4800_0000;

    let init = std::fs::read("images/initrd.cpio")?;
    
    let mem: GuestMemoryMmap = GuestMemoryMmap::from_ranges(&[(GuestAddress(GUEST_REGION_START), GUEST_REGION_SIZE as usize)])?;
    mem.write_slice(&image, GuestAddress(KERNEL_ADDR))?;
    mem.write_slice(&dtb, GuestAddress(DBT_ADDR))?;
    mem.write_slice(&init, GuestAddress(INIT_ADDR))?; 
    
    let region = kvm_userspace_memory_region {
        slot: 0,
        flags: 0,
        guest_phys_addr: GUEST_REGION_START,
        memory_size: GUEST_REGION_SIZE,
        userspace_addr: mem.get_host_address(GuestAddress(GUEST_REGION_START))? as u64,
    };

    unsafe { vm.set_user_memory_region(region)? };

    let mut vcpu = vm.create_vcpu(0)?;

    // seems to be order sensitive, only worked after i moved the gic stuff after create_vcpu
    let mut dev = kvm_create_device { 
        type_: kvm_device_type_KVM_DEV_TYPE_ARM_VGIC_V3,
        fd: 0,
        flags: 0 
    };
    
    let gic = vm.create_device(&mut dev)?;

    let dist: u64 = 0x0800_0000;
    gic.set_device_attr(&kvm_device_attr {
        flags: 0,
        group: KVM_DEV_ARM_VGIC_GRP_ADDR,
        attr: KVM_VGIC_V3_ADDR_TYPE_DIST as u64,
        addr: &dist as *const u64 as u64, // pointer to the value, not the vlaue
    })?;

    let redist: u64 = 0x080A_0000;
    gic.set_device_attr(&kvm_device_attr {
        flags: 0,
        group: KVM_DEV_ARM_VGIC_GRP_ADDR,
        attr: KVM_VGIC_V3_ADDR_TYPE_REDIST as u64,
        addr: &redist as *const u64 as u64, // pointer to the value, not the vlaue
    })?;

    gic.set_device_attr(&kvm_device_attr {
        flags: 0,
        group: KVM_DEV_ARM_VGIC_GRP_CTRL,
        attr: KVM_DEV_ARM_VGIC_CTRL_INIT as u64,
        addr: 0, // no payload for CTRL
    })?;


    let mut init = kvm_vcpu_init {
        target: KVM_ARM_TARGET_GENERIC_V8,
        ..Default::default()
    };

    init.features[0] = 1u32 << KVM_ARM_VCPU_PSCI_0_2;
    vcpu.vcpu_init(&init)?;

    // alpine doesnt have text_offset, but maybe we should handle it properly
    vcpu.set_one_reg(core_reg(offset_of!(kvm_regs, regs.pc)), &KERNEL_ADDR.to_ne_bytes())?;
    vcpu.set_one_reg(core_reg(offset_of!(kvm_regs, regs)), &DBT_ADDR.to_ne_bytes())?;
    vcpu.set_one_reg(core_reg(offset_of!(kvm_regs, regs.pstate)), &0x3c5u64.to_ne_bytes())?;

    const UART_BASE: u64 = 0x0900_0000;
    const UART_IRQ: u32 = (KVM_ARM_IRQ_TYPE_SPI << 24) | (32 + 1); // SPI 1 is INTID 33

    let mut serial = Serial::new(
        GicIrq { vm: vm.clone(), irq: UART_IRQ },
        std::io::stdout(),
    );

    loop {
        match vcpu.run()? {
            VcpuExit::MmioWrite(addr, data) if (UART_BASE..UART_BASE + 8).contains(&addr) => {
                for &byte in data {
                    serial.write((addr - UART_BASE) as u8, byte)?;
                }
            }
            VcpuExit::MmioRead(addr, data) if (UART_BASE..UART_BASE + 8).contains(&addr) => {
                data.fill(serial.read((addr - UART_BASE) as u8));
            }
            VcpuExit::MmioWrite(_, _) | VcpuExit::MmioRead(_, _) => {}
            VcpuExit::SystemEvent(_, _) => break,
            other => return Err(format!("unexpected exit: {other:?}").into()),
        }
    }

    Ok(())
}

/// Raises the UART's GIC line. The DTB marks SPI 1 as edge-triggered, so a
/// pulse is enough: the GIC latches it until the guest acknowledges via IIR.
struct GicIrq {
    vm: std::sync::Arc<kvm_ioctls::VmFd>,
    irq: u32,
}

impl Trigger for GicIrq {
    type E = kvm_ioctls::Error;

    fn trigger(&self) -> std::result::Result<(), Self::E> {
        self.vm.set_irq_line(self.irq, true)?;
        self.vm.set_irq_line(self.irq, false)
    }
}

fn core_reg(offset_bytes: usize) -> u64 {
    KVM_REG_ARM64 | KVM_REG_SIZE_U64 | KVM_REG_ARM_CORE as u64 | (offset_bytes as u64 / 4)
}
