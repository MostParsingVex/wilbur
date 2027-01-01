#include<stdio.h>
#include<stdlib.h>
#include<stdint.h>
#include<fcntl.h>
#include<unistd.h>
#include"fs.h"

// This is currently little endian only

int main(int argc, char**argv){
  if (argc < 3) {
    printf( "Usage: %s fs.img <size in bytes> files...\n", *argv);
    return 1;
  }

/*
Filesystem layout
  +-------------+
  | boot block  |
  +-------------+
  | superblock  |
  +-------------+
  | journal     |
  +-------------+
  | inodes      |
  +-------------+
  | bitmap      |
  +-------------+
  | data blocks |
  +-------------+
*/

  char *imagename = argv[1];
  uint32_t fssize = strtol( argv[2], 0, 10 );

  FS_INT num_blocks = fssize / BLOCKSIZE;

  struct superblock super;
  super.magic = FSMAGIC;
  super.size = num_blocks;
  super.numblocks = 0;
  super.logstart = 2;
  super.numlog = 10; // reserve 10 blocks for journal
  super.numinodes = ( super.size - super.logstart - super.numlog ) / 100;
  super.inodestart = super.logstart + super.numlog;
  super.bitmapstart = super.inodestart + super.numinodes;

  FS_INT bitmapsize = num_blocks / 8;

  

  super.numblocks = 0;

  int fd = open( imagename, O_WRONLY );



  close( fd );
}
