CC=~/llvm-mos/bin/mos-c128-clang
CFLAGS=-Oz -flto -fnonreentrant -Wall -DC256
LDFLAGS=-I../drivers -I../kernel

all: vdc_test mmu_test syscall_test sched_test

vdc_test: vdc_test.c ../drivers/vdc.c ../drivers/vdc.h
	$(CC) vdc_test.c ../drivers/vdc.c -o vdc_test $(CFLAGS) $(LDFLAGS)

mmu_test: mmu_test.c ../drivers/vdc.c ../drivers/vdc.h ../drivers/mmu.c
	$(CC) mmu_test.c ../drivers/mmu.c ../drivers/vdc.c -o mmu_test $(CFLAGS) $(LDFLAGS)

syscall_test: syscall_test.c ../drivers/vdc.c ../drivers/vdc.h ../drivers/mmu.c ../kernel/syscall.c
	$(CC) syscall_test.c ../drivers/mmu.c ../drivers/vdc.c ../kernel/syscall.c -o syscall_test $(CFLAGS) $(LDFLAGS)

sched_test: sched_test.c ../kernel/sched.c ../drivers/vdc.c ../drivers/vdc.h ../drivers/mmu.c ../kernel/syscall.c
	$(CC) sched_test.c ../kernel/sched.c ../drivers/mmu.c ../drivers/vdc.c ../kernel/syscall.c -o sched_test $(CFLAGS) $(LDFLAGS)

clean:
	$(RM) -f *.o vdc_test mmu_test syscall_test sched_test
