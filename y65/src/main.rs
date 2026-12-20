use std::env;
use std::fs;

use y65::WilburMapper;
use y65::M6502;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() > 2 {
        let file_path = &args[1];

        let mut my6502 = M6502 {
            a: 0,
            x: 0,
            y: 0,
            pc: 0, // to be initialized below
            sp: 0xfd,
            flags: 0xf7,
            ram: &mut WilburMapper { ram: [0; 65536] },
            c: 0,
        };

        match fs::read(file_path) {
            Ok(bytes) => {
                let address = &args[2];

                match address.parse::<u16>() {
                    Ok(num) => {
                        for (i, b) in bytes.iter().enumerate() {
                            my6502.ram.set(i + num as usize, *b);
                        }

                        // syscall entry
                        
                        my6502.pc =
                            my6502.ram.get(0xfffc) as u16 | (my6502.ram.get(0xfffd) as u16) << 8;

                        loop {
                            my6502.step();
                        }
                    }
                    Err(e) => {
                        eprintln!("Error parsing '{}': {}", address, e);
                    }
                }
            }
            Err(e) => {
                eprintln!("Error reading file {}: {}", file_path, e);
            }
        }
    }
    println!("Usage: {} <rom image> <load address in decimal>", args[0]);
}
