typedef uint16_t FS_INT;

#define BLOCKSIZE 256

#define ROOT_INODE_NO 1

struct superblock {
  FS_INT magic;       // FSMAGIC
  FS_INT size;        // size of fs in blocks
  FS_INT numblocks;   // Number of data blocks
  FS_INT numinodes;   // Number of inodes.
  FS_INT numlog;      // Number of log blocks
  FS_INT logstart;    // Block number of first log block
  FS_INT inodestart;  // Block number of first inode block
  FS_INT bitmapstart; // Block number of first free map block
};

#define FSMAGIC 0x1234

#define INDIRECT 12

struct inode {
  uint8_t type;
  uint8_t major;
  uint8_t minor;
  uint8_t numlinks; // num links to this inode
  uint32_t size;
  FS_INT addr[ INDIRECT + 1 ];
};

#define DIRSIZ 16

struct dirent {
  FS_INT inodenum;
  char name[DIRSIZ];
};
