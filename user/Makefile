CC=~/llvm-mos/bin/mos-c128-clang
CFLAGS=-Oz -flto -fnonreentrant -Wall -DC256

all: hello_wilbur hello2 99bugs

hello_wilbur: hello_wilbur.c user.h
	$(CC) hello_wilbur.c -o hello_wilbur $(CFLAGS)

hello2: hello2.c user.h
	$(CC) hello2.c -o hello2 $(CFLAGS)

99bugs: 99bugs.c user.h
	$(CC) 99bugs.c -o 99bugs $(CFLAGS)

clean:
	$(RM) -f *.o hello_wilbur hello2 99bugs
