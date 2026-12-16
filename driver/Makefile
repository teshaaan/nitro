# Builds our patched acer-wmi driver as a loadable kernel module.
# You don't run this directly: build.sh and DKMS use it. (The kernel's own
# build system reads Kbuild, next to this file.)

KDIR ?= /lib/modules/$(shell uname -r)/build

# Some kernels are built with clang instead of gcc. Use the same one.
LLVM_FLAG := $(if $(shell grep -s '^CONFIG_CC_IS_CLANG=y' $(KDIR)/.config),LLVM=1,)

all:
	$(MAKE) -C $(KDIR) M=$(CURDIR) $(LLVM_FLAG) modules

clean:
	$(MAKE) -C $(KDIR) M=$(CURDIR) $(LLVM_FLAG) clean
