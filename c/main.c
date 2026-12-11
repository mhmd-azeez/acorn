#include <stdio.h>
#include <stdio.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <fcntl.h>
#include <unistd.h>
#include <err.h>
#include <stddef.h>

#include <sys/ioctl.h>
#include <sys/mman.h>

#include <linux/kvm.h>   /* generic ioctls and struct kvm_run */
#include <asm/kvm.h>     /* arm64: kvm_vcpu_init, kvm_regs, KVM_REG_ARM_CORE */

int main(void) {
	printf("ACORN\n");

	/* arm64 instructions, 4 bytes each, little-endian; see c/blob.S */
	const uint8_t code[] = {
		0x01, 0x00, 0x84, 0xd2, /* movz x1, #0x2000   dest addr */
		0x40, 0x00, 0x80, 0x52, /* movz w0, #2        addend */
		0x00, 0x00, 0x00, 0x0b, /* add  w0, w0, w0    2+2 */
		0x00, 0xc0, 0x00, 0x11, /* add  w0, w0, #48   '0' + 4 */
		0x20, 0x00, 0x00, 0x39, /* strb w0, [x1]      MMIO exit */
		0x00, 0x80, 0xb0, 0x52, /* movz w0, #0x8400, lsl 16 */
		0x00, 0x01, 0x80, 0x72, /* movk w0, #8        SYSTEM_OFF */
		0x02, 0x00, 0x00, 0xd4, /* hvc  #0            power off */
	};

	int kvm = open("/dev/kvm", O_RDWR | O_CLOEXEC);
	if (kvm == -1) {
		err(1, "OPEN /dev/kvm");
	}

	int ret = ioctl(kvm, KVM_GET_API_VERSION, NULL);
	if (ret == -1) {
		err(1, "KVM_GET_API_VERSION");
	} else if (ret != 12) {
		errx(1, "KVM_GET_API_VERSION %d, expected 12", ret);
	}

	ret = ioctl(kvm, KVM_CHECK_EXTENSION, KVM_CAP_USER_MEMORY);
	if (ret == -1) {
		err(1, "KVM_CHECK_EXTENSION");
	} else if (!ret) {
		errx(1, "Required extension KVM_CAP_USER_MEMORY is not available");
	}

	int vmfd = ioctl(kvm, KVM_CREATE_VM, (unsigned long)0);
	if (vmfd < 0) {
		err(1, "KVM_CREATE_VM");
	}

	void *mem = mmap(NULL, 0x1000, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANONYMOUS, -1, 0);
	if (mem == MAP_FAILED) {
		err(1, "mmap");
	}

	memcpy(mem, code, sizeof(code));

	struct kvm_userspace_memory_region region = {
		.slot = 0,
		.guest_phys_addr = 0x1000,
		.memory_size = 0x1000,
		.userspace_addr = (uint64_t)mem,
	};

    ret = ioctl(vmfd, KVM_SET_USER_MEMORY_REGION, &region);
	if (ret == -1) {
		err(1, "KVM_SET_USER_MEMORY_REGION");
	}

	int vcpufd = ioctl(vmfd, KVM_CREATE_VCPU, (unsigned long)0);
	if (vcpufd < 0) {
		err(1, "KVM_CREATE_VCPU");
	}

	struct kvm_vcpu_init init = { .target = KVM_ARM_TARGET_GENERIC_V8 };
	init.features[0] |= 1 << KVM_ARM_VCPU_PSCI_0_2;
	if (ioctl(vcpufd, KVM_ARM_VCPU_INIT, &init) == -1) {
		err(1, "KVM_ARM_VCPU_INIT");
	}

	int vcpu_mmap_size = ioctl(kvm, KVM_GET_VCPU_MMAP_SIZE, NULL);
	if (vcpu_mmap_size == -1) {
		err(1, "KVM_GET_VCPU_MMAP_SIZE");
	}

	void *runmap = mmap(NULL, vcpu_mmap_size, PROT_READ | PROT_WRITE, MAP_SHARED, vcpufd, 0);
	if (runmap == MAP_FAILED) {
		err(1, "mmap run");
	}

	struct kvm_run *run = runmap;

	// arm64 specific
	uint64_t pc = 0x1000;
	struct kvm_one_reg reg = {
		.id = KVM_REG_ARM64 | KVM_REG_SIZE_U64 | KVM_REG_ARM_CORE | KVM_REG_ARM_CORE_REG(regs.pc),
		.addr = (uint64_t)&pc,
	};
	ret = ioctl(vcpufd, KVM_SET_ONE_REG, &reg);
	if (ret == -1) {
		err(1, "KVM_SET_ONE_REG pc");
	}


	while (1) {
		ret = ioctl(vcpufd, KVM_RUN, NULL);
		if (ret == -1) {
			err(1, "KVM_RUN");
		}

		switch (run->exit_reason) {
			case KVM_EXIT_MMIO:
				printf("MMIO at %#llx: %c\n",
						(unsigned long long)run->mmio.phys_addr,
						run->mmio.data[0]);
				break;

			case KVM_EXIT_SYSTEM_EVENT:
				printf("powered off\n");
				return 0;

			case KVM_EXIT_FAIL_ENTRY:
				errx(1, "KVM_EXIT_FAIL_ENTRY: hardware_entry_failure_reason = 0x%llx",
						(unsigned long long)run->fail_entry.hardware_entry_failure_reason);

			case KVM_EXIT_INTERNAL_ERROR:
				errx(1, "KVM_EXIT_INTERNAL_ERROR: suberror = 0x%x",
						run->internal.suberror);

			default:
				errx(1, "unhandled exit reason %u", run->exit_reason);
		}




	}



	return 0;
}
