// FIXME: There are some platform specific parts that need to be moved elsewhere

#include"syscall.h"
#include"wilbur.h"

#define BANK 1

void syscall_processing(){
  // 0xf900 is common to all banks
  // this assumption may not be true on other platforms
  // e.g. 6509, 65816, 45gs02
//uint8_t hw_stack_ptr = read_ram( 0, 0xf900 );
  uint8_t hw_stack_ptr = *(volatile uint8_t*)0xf900;
  uint8_t bank = *(volatile uint8_t*)0xf901;
  uint16_t program_counter = read_ram( bank, 0x100 | hw_stack_ptr + 3 + 2 ) | (uint16_t) read_ram( bank, 0x100 | hw_stack_ptr + 3 + 3 ) << 8;
  uint8_t syscall_number = read_ram( bank, program_counter - 1 );

  char buffer[ 100 ];
  sprintf( buffer, "Caught syscall 0x%02x", syscall_number );

  console_print( buffer );

  switch( syscall_number ) {
    // exit
    case 0x02:
      {
        uint16_t retval = read_ram( bank, 0x000a ) | (uint16_t)read_ram( bank, 0x000b ) << 8;
        char buffer[ 100 ];
        sprintf( buffer, "exit() argument 0x%02x", retval );
        console_print( buffer );
        PANIC("called exit()" );
      }
    // write
    case 0x10:
      {
        uint16_t len  = read_ram( bank, 0x000e ) | (uint16_t)read_ram( bank, 0x000f ) << 8;
        uint16_t addr = read_ram( bank, 0x000c ) | (uint16_t)read_ram( bank, 0x000d ) << 8;
        for( int i = 0; i < len; i++ ) {
          int temp = read_ram( bank, addr + i );
          console_putchar( temp );
        }
      }
      break;
    default:
      console_print( "Unknown syscall" );
      break;
  }
}

void null_scheduler(){}

uint16_t after_syscall_global;
uint16_t scheduler_global;
uint16_t set_zero_page_hw_stack_global;
uint16_t switch_to_user_mode_global;

void syscall_init(){
start_of_syscall_trampoline_asm_blob:
  asm volatile(
    "jmp skip_syscall_trampoline\n"
    "cld\n"
    "pha\n"
    "txa\n"
    "pha\n"
    "tya\n"

    "pha\n"

    "tsx\n"
    "txa\n"
    "sta $f900\n" // pointer to hardware stack to 0xf900
    "inx\n"
    "inx\n"
    "inx\n"
    "inx\n"
    "lda $100,x\n"
    "and #$10\n"
    "beq handle_irq\n"

    "lda #$3e\n" // switch to kernel mode
    "sta $ff00\n"
    "lda #$f0\n" // zero page in bank 0
    "sta $d508\n"
    "lda #$00\n"
    "sta $d507\n"
    "lda #$f0\n" // hw stack in bank 0
    "sta $d50a\n"
    "lda #$01\n"
    "sta $d509\n"
    ".byte 0x20\n" // jsr
  );
syscall_processing_address_label:
  asm volatile (
    ".byte 0xff,0xff\n"
  );
after_syscall_processing:
  asm volatile (
"leave_isr:\n"
    ".byte 0xa9\n" // lda #$f1, zero page and hw stack in bank n
  //"lda #$f1\n" // zero page and hw stack in bank n
  );
set_zero_page_hw_stack_label:
  asm volatile (
    ".byte 0xf1\n"
    "sta $d508\n"
    "sta $d50a\n"
    "lda #$00\n"
    "sta $d507\n"
    "lda #$01\n"
    "sta $d509\n"
    ".byte 0xa9\n" // lda #$7f, configure MMU for user mode
  );
switch_to_user_mode_label:
  asm volatile (
    ".byte 0x7f\n"
  //"lda #$7f\n" // switch to user mode
    "sta $ff00\n"
    "lda $f900\n"
    "tax\n"
    "txs\n" // restore hardware stack pointer
    "pla\n"
    "tay\n"
    "pla\n"
    "tax\n"
    "pla\n"
    "rti\n"
    "handle_irq:\n"

    "tsx\n"
    "txa\n"
    "sta $f900\n" // pointer to hardware stack to 0xf900
    "lda #$3e\n" // switch to kernel mode
    "sta $ff00\n"
    "lda #$f0\n" // zero page and hw stack in bank 0
    "sta $d508\n"
    "sta $d50a\n"
    "lda #$00\n"
    "sta $d507\n"
    "lda #$01\n"
    "sta $d509\n"
    "lda #$01\n"
    "sta $d019\n"
    "lda $dc0d\n" // clear CIA #1
    "sta $dc0d\n"
    ".byte 0x20\n"
  );
scheduler_label:
  asm volatile (
    ".byte 0xff, 0xff\n" // scheduler
    "lda #$00\n"
    "beq leave_isr\n"

    "skip_syscall_trampoline:\n"
  ); // no constraints
end_of_syscall_trampoline_asm_blob:

  memcpy( (uint8_t*)0xf800, &&start_of_syscall_trampoline_asm_blob + 3, &&end_of_syscall_trampoline_asm_blob - &&start_of_syscall_trampoline_asm_blob - 3 );  

  // syscall dispatch
  *(volatile uint16_t*)(0xf800 + &&syscall_processing_address_label - &&start_of_syscall_trampoline_asm_blob - 3) = (uint16_t)syscall_processing;

  set_zero_page_hw_stack_global = 0xf800 + &&set_zero_page_hw_stack_label - &&start_of_syscall_trampoline_asm_blob - 3;

  switch_to_user_mode_global = 0xf800 + &&switch_to_user_mode_label - &&start_of_syscall_trampoline_asm_blob - 3;

  scheduler_global = 0xf800 + &&scheduler_label - &&start_of_syscall_trampoline_asm_blob - 3;
  *(volatile uint16_t*)scheduler_global = (uint16_t)null_scheduler;

  // interrupt vector
  *(volatile uint16_t*)0xfffe = 0xf800;

  after_syscall_global = 0xf800 + &&after_syscall_processing - &&start_of_syscall_trampoline_asm_blob - 3;

  console_print("Installed syscall trampoline");
}

void init(){
  // put the hardware stack at 0
  write_ram( BANK, 0xf900, 0 );

  // first user program in bank 1
  write_ram( 1, 0xf901, 1 );

  // cpu flags
  write_ram( BANK, 0x0104, 0x20 );

  // start address
  write_ram( BANK, 0x0105, 0x18 );
  write_ram( BANK, 0x0106, 0x1c );

#ifdef C256
  // jump to desired bank
  *(volatile uint8_t*)switch_to_user_mode_global = BANK << 6 | 0x3f;

  // set zero page and hw stack
  *(volatile uint8_t*)set_zero_page_hw_stack_global = BANK;
#endif

  *(uint16_t*)((volatile uint8_t*)&&jump_to_trampoline_label+1) = after_syscall_global;

jump_to_trampoline_label:
  asm volatile(
    "jmp $ffff\n"
    ::: "a","x","y","c","v"
  );
}
