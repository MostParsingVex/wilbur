#include<stdio.h>
#include<stdlib.h>
#include<stdint.h>
#include<fcntl.h>
#include"fs.h"

int main(int argc, char**argv){
  if (argc < 3) {
    printf( "Usage: %s fs.img <size in bytes> files...\n", *argv);
    return 1;
  }

  char *imagename = argv[1];
  uint32_t fssize = strtol( argv[2], 0, 10 );

  int fd = open( imagename, O_WRONLY );

}
