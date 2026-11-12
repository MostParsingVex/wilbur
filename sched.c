#include"wilbur.h"
#include<string.h>
enum procstate { UNUSED, EMBRYO, SLEEPING, RUNNABLE, RUNNING, ZOMBIE };

struct context {
  uint8_t sp;
  uint8_t bank;
};

//FIXME This should probably be a struct of arrays
struct proc {
  int pid;
  char name[16];
  enum procstate state;
  struct proc *parent;
  struct context process_context;
};

#define NPROC 2

struct proc process_table[NPROC];

void sched_init(){
  console_print("Round robin scheduler");
}

void rr_scheduler(){
  uint8_t bank = *(volatile uint8_t*)0xf901;
  process_table[bank-1].process_context.sp = *(volatile uint8_t*)0xf900;

  *(volatile uint8_t*)0xf838 = (bank ^ 0x03) | 0xf0;
  *(volatile uint8_t*)0xf842 = (bank ^ 0x03) | 0xf0;
  *(volatile uint8_t*)0xf84c = (bank << 6 ^ 0xc0) | 0x3f;
  bank ^= 0x3;
  *(volatile uint8_t*)0xf901 = bank;
  *(volatile uint8_t*)0xf900 = process_table[bank-1].process_context.sp;

}

void sched_start(){
  // put the hardware stack at 0
  write_ram( 1, 0xf900, 0 );

  // first user program in bank 1
  write_ram( 1, 0xf901, 1 );

  // cpu regs
  write_ram( 1, 0x0101, 0 );
  write_ram( 1, 0x0102, 0 );
  write_ram( 1, 0x0103, 0 );

  // cpu flags
  write_ram( 1, 0x0104, 0x20 );

  // start address
  write_ram( 1, 0x0105, 0x18 );
  write_ram( 1, 0x0106, 0x1c );

#ifdef C256
  // jump to desired bank
  *(volatile uint8_t*)(0xf846+6) = 1 << 6 | 0x3f;

  // set zero page
  *(volatile uint8_t*)(0xf832+6) = 1 | 0xf0;

  // set hw stack
  *(volatile uint8_t*)(0xf83c+6) = 1 | 0xf0;
#endif

  // put the hardware stack at 0
//write_ram( 2, 0xf900, 0 );

  // cpu regs
  write_ram( 2, 0x0101, 0 );
  write_ram( 2, 0x0102, 0 );
  write_ram( 2, 0x0103, 0 );

  // cpu flags
  write_ram( 2, 0x0104, 0x20 );

  // start address
  write_ram( 2, 0x0105, 0x18 );
  write_ram( 2, 0x0106, 0x1c );

  *(volatile uint16_t*)0xf885 = (uint16_t)rr_scheduler;

  process_table[0].state = process_table[1].state = RUNNABLE;
  strcpy( process_table[0].name, "99bugs" );
  strcpy( process_table[1].name, "hello2" );
  process_table[0].pid = 1;
  process_table[1].pid = 2;
  process_table[0].process_context.sp = 0;
  process_table[1].process_context.sp = 0;
  process_table[0].process_context.bank = 1;
  process_table[1].process_context.bank = 2;

  asm volatile(
    "jmp $f837\n"
    ::: "a","x","y","c","v"
  );
}
