typedef uint16_t fs_int;

#define BLOCKSIZE 256

#define ROOT_INODE_NO 1

struct superblock {
  fs_int magic;       // FSMAGIC
  fs_int size;        // size of fs in block
  fs_int numblocks;   // Number of data blocks
  fs_int numinodes;   // Number of inodes.
  fs_int numlog;      // Number of log blocks
  fs_int logstart;    // Block number of first log block
  fs_int inodestart;  // Block number of first inode block
  fs_int bitmapstart; // Block number of first free map block
};

#define FSMAGIC 0x1234

#define INDIRECT 12

struct inode {
  uint8_t type;
  uint8_t major;
  uint8_t minor;
  uint8_t numlinks; // num links to this inode
  uint32_t size;
  fs_int addr[ INDIRECT + 1 ];
};

#define DIRSIZ 16

struct dirent {
  fs_int inodenum;
  char name[DIRSIZ];
};
