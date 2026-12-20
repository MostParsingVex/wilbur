CC=~/llvm-mos/bin/mos-c128-clang
CFLAGS=-Oz -flto -fnonreentrant -Wall -DC256
LDFLAGS=-I../drivers -I.

all: wilbur

wilbur: wilbur.c ../drivers/vdc.c ../drivers/vdc.h ../drivers/mmu.c
	$(CC) wilbur.c ../drivers/vdc.c ../drivers/mmu.c -o wilbur $(CFLAGS) $(LDFLAGS)

clean:
	$(RM) -f *.o wilbur
