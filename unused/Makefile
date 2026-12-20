CC=~/llvm-mos/bin/mos-c128-clang
CFLAGS=-Oz -flto -fnonreentrant -Wall -DC256

all: hello_wilbur

hello_wilbur: hello_wilbur.c user.h
	$(CC) hello_wilbur.c -o hello_wilbur $(CFLAGS)

clean:
	$(RM) -f *.o hello_wilbur
