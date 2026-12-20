.PHONY: all kernel tests user

all: kernel tests user

kernel:
	$(MAKE) -C kernel

tests:
	$(MAKE) -C tests

user:
	$(MAKE) -C user

clean:
	$(MAKE) -C kernel clean
	$(MAKE) -C tests clean
	$(MAKE) -C user clean
