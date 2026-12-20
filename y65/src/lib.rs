use std::io::{self, Read, Write};

pub trait Mapper {
    fn get(&mut self, addr: usize) -> u8;
    fn set(&mut self, addr: usize, val: u8);
}

pub struct TestMapper {
    pub ram: [u8; 65536],
}

impl Mapper for TestMapper {
    fn get(&mut self, addr: usize) -> u8 {
        self.ram[addr]
    }
    fn set(&mut self, addr: usize, val: u8) {
        self.ram[addr] = val;
    }
}

pub struct EhBasicMapper {
    pub ram: [u8; 65536],
}

impl Mapper for EhBasicMapper {
    fn get(&mut self, addr: usize) -> u8 {
        if addr == 0xf004 {
            if let Some(result) = io::BufReader::new(io::stdin()).bytes().next() {
                result.unwrap_or_default()
            } else {
                0x00
            }
        } else {
            self.ram[addr]
        }
    }
    fn set(&mut self, addr: usize, val: u8) {
        if addr == 0xf001 {
            print!("{}", val as char);
            io::stdout().flush().unwrap();
        } else {
            self.ram[addr] = val;
        }
    }
}

pub struct WilburMapper {
    pub ram: [u8; 65536],
}

pub struct M6502<'a> {
    pub a: u8,
    pub x: u8,
    pub y: u8,
    pub pc: u16,
    pub sp: u8,
    pub flags: u8,
    pub ram: &'a mut dyn Mapper,
    pub c: u64,
}

impl M6502<'_> {
    fn brk(&mut self) {
        let temppc = (self.pc as u32 + 2) as u16;
        self.ram.set(0x100 | self.sp as usize, (temppc >> 8) as u8);
        self.ram
            .set(0x100 | ((self.sp as usize + 0xff) & 0xff), temppc as u8);
        self.ram.set(
            0x100 | ((self.sp as usize + 0xfe) & 0xff),
            self.flags | 0x10,
        );
        self.sp = (self.sp as u16 + 0xfd) as u8;
        self.pc = self.ram.get(0xfffe) as u16 | (self.ram.get(0xffff) as u16) << 8;
        self.flags |= 0x4;
        self.c += 7;
    }
    fn nop(&mut self) {
        self.c += 2;
        self.pc = (self.pc as u32 + 1) as u16;
    }
    fn adc(&mut self, address: usize) {
        let mut temp: u16;
        let nf: bool;
        let of: bool;
        let zf: bool;
        if (self.flags & 0x8) == 8 {
            let mut al = (self.a & 0x0f) + (self.ram.get(address) & 0x0f) + self.flags % 2;
            if al >= 0x0a {
                al = ((al + 6) & 0x0f) + 0x10;
            }
            temp = (self.a & 0xf0) as u16 + (self.ram.get(address) & 0xf0) as u16 + al as u16;
            zf = (self.a as u16 + self.ram.get(address) as u16 + self.flags as u16 % 2) as u8 == 0;
            let temp2 = (self.a & 0xf0) as i8 as i16
                + (self.ram.get(address) & 0xf0) as i8 as i16
                + al as i16;
            of = !(-128..128).contains(&temp2);
            nf = (temp2 & 0x80) == 0x80;
            if temp >= 0xa0 {
                temp += 0x60;
            }
        } else {
            temp = self.a as u16 + self.ram.get(address) as u16 + self.flags as u16 % 2;
            nf = (temp & 0x80) == 0x80;
            of = (!(self.a ^ self.ram.get(address)) & (self.a ^ temp as u8) & 0x80) == 0x80;
            zf = temp as u8 == 0;
        }
        let cf = temp > 255;
        self.a = temp as u8;
        self.flags &= 0x3c;
        self.flags |= (nf as u8) << 7 | (of as u8) << 6 | (zf as u8) << 1 | cf as u8;
    }
    fn adcd8(&mut self) {
        let address = (self.pc as usize + 1) & 0xffff;
        self.adc(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 2;
    }
    fn adca8(&mut self) {
        let address = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        self.adc(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 3;
    }
    fn adca8x(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let address = (zpaddr + self.x as usize) & 0xff;
        self.adc(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 4;
    }
    fn adca16(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = addrlo + (addrhi << 8);
        self.adc(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4;
    }
    fn adca16y(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let crosspage = addrlo + self.y as usize > 0xff;
        let address = (addrlo + (addrhi << 8) + self.y as usize) & 0xffff;
        self.adc(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4 + crosspage as u64;
    }
    fn adca16x(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let crosspage = addrlo + self.x as usize > 0xff;
        let address = (addrlo + (addrhi << 8) + self.x as usize) & 0xffff;
        self.adc(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4 + crosspage as u64;
    }
    fn adcpa8x(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrlo = self.ram.get((zpaddr + self.x as usize) & 0xff) as usize;
        let addrhi = self.ram.get((zpaddr + self.x as usize + 1) & 0xff) as usize;
        let address = addrlo + (addrhi << 8);
        self.adc(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 6;
    }
    fn adcpa8y(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrlo = self.ram.get(zpaddr) as usize;
        let addrhi = self.ram.get((zpaddr + 1) & 0xff) as usize;
        let crosspage = addrlo + self.y as usize > 255;
        let address = (addrlo + self.y as usize + addrhi * 256) & 0xffff;
        self.adc(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 5 + crosspage as u64;
    }
    fn sbc(&mut self, address: usize) {
        let mut temp = self.a as u16 + !self.ram.get(address) as u16 + (self.flags as u16 & 1);
        let nf = (temp & 0x80) == 0x80;
        let of = ((self.a ^ self.ram.get(address)) & (self.a ^ temp as u8) & 0x80) == 0x80;
        let zf = temp as u8 == 0;
        let cf = temp > 255;
        if (self.flags & 0x8) == 0x8 {
            let mut al = (self.a & 0xf) as i16
                - (self.ram.get(address) & 0xf) as i16
                - (!self.flags & 1) as i16;
            if al < 0 {
                al = ((al - 6) & 0xf) - 0x10;
            }
            temp = ((self.a & 0xf0) as i16 - (self.ram.get(address) & 0xf0) as i16 + al) as u16;
            if (self.a & 0xf0) as i16 + al < (self.ram.get(address) & 0xf0) as i16 {
                temp = (temp as i16 - 0x60) as u16;
            }
        }
        self.a = temp as u8;
        self.flags &= 0x3c;
        self.flags |= (nf as u8) << 7 | (of as u8) << 6 | (zf as u8) << 1 | cf as u8;
    }
    fn sbcd8(&mut self) {
        let address = (self.pc as usize + 1) & 0xffff;
        self.sbc(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 2;
    }
    fn sbca8(&mut self) {
        let address = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        self.sbc(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 3;
    }
    fn sbca8x(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let address = (zpaddr + self.x as usize) & 0xff;
        self.sbc(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 4;
    }
    fn sbca16(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = addrlo + (addrhi << 8);
        self.sbc(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4;
    }
    fn sbca16x(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let crosspage = addrlo + self.x as usize > 0xff;
        let address = (addrlo + (addrhi << 8) + self.x as usize) & 0xffff;
        self.sbc(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4 + crosspage as u64;
    }
    fn sbca16y(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let crosspage = addrlo + self.y as usize > 0xff;
        let address = (addrlo + (addrhi << 8) + self.y as usize) & 0xffff;
        self.sbc(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4 + crosspage as u64;
    }
    fn sbcpa8x(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrlo = self.ram.get((zpaddr + self.x as usize) & 0xff) as usize;
        let addrhi = self.ram.get((zpaddr + self.x as usize + 1) & 0xff) as usize;
        let address = addrlo + (addrhi << 8);
        self.sbc(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 6;
    }
    fn sbcpa8y(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrlo = self.ram.get(zpaddr) as usize;
        let addrhi = self.ram.get((zpaddr + 1) & 0xff) as usize;
        let crosspage = addrlo + self.y as usize > 255;
        let address = (addrlo + (addrhi << 8) + self.y as usize) & 0xffff;
        self.sbc(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 5 + crosspage as u64;
    }
    fn and(&mut self, address: usize) {
        let arg = self.ram.get(address);
        let temp = self.a & arg;
        let nf = (temp & 0x80) == 0x80;
        let zf = temp == 0;
        self.a = temp;
        self.flags &= 0x7d;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1;
    }
    fn andd8(&mut self) {
        let address = (self.pc as usize + 1) & 0xffff;
        self.and(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 2;
    }
    fn anda8(&mut self) {
        let address = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        self.and(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 3;
    }
    fn anda8x(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let address = (zpaddr + self.x as usize) & 0xff;
        self.and(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 4;
    }
    fn anda16(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = addrlo + (addrhi << 8);
        self.and(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4;
    }
    fn anda16x(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let crosspage = addrlo + self.x as usize > 0xff;
        let address = (addrlo + (addrhi << 8) + self.x as usize) & 0xffff;
        self.and(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4 + crosspage as u64;
    }
    fn anda16y(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let crosspage = addrlo + self.y as usize > 0xff;
        let address = (addrlo + (addrhi << 8) + self.y as usize) & 0xffff;
        self.and(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4 + crosspage as u64;
    }
    fn andpa8x(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrlo = self.ram.get((zpaddr + self.x as usize) & 0xff) as usize;
        let addrhi = self.ram.get((zpaddr + self.x as usize + 1) & 0xff) as usize;
        let address = addrlo + (addrhi << 8);
        self.and(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 6;
    }
    fn andpa8y(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrlo = self.ram.get(zpaddr) as usize;
        let addrhi = self.ram.get((zpaddr + 1) & 0xff) as usize;
        let crosspage = addrlo + self.y as usize > 255;
        let address = (addrlo + (addrhi << 8) + self.y as usize) & 0xffff;
        self.and(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 5 + crosspage as u64;
    }
    fn eor(&mut self, address: usize) {
        let arg = self.ram.get(address);
        let temp = self.a ^ arg;
        let nf = (temp & 0x80) == 0x80;
        let zf = temp == 0;
        self.a = temp;
        self.flags &= 0x7d;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1;
    }
    fn eord8(&mut self) {
        let address = (self.pc as usize + 1) & 0xffff;
        self.eor(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 2;
    }
    fn eora8(&mut self) {
        let address = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        self.eor(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 3;
    }
    fn eora8x(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let address = (zpaddr + self.x as usize) & 0xff;
        self.eor(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 4;
    }
    fn eora16(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = addrlo + (addrhi << 8);
        self.eor(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4;
    }
    fn eora16x(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let crosspage = addrlo + self.x as usize > 0xff;
        let address = (addrlo + (addrhi << 8) + self.x as usize) & 0xffff;
        self.eor(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4 + crosspage as u64;
    }
    fn eora16y(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let crosspage = addrlo + self.y as usize > 0xff;
        let address = (addrlo + (addrhi << 8) + self.y as usize) & 0xffff;
        self.eor(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4 + crosspage as u64;
    }
    fn eorpa8x(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrlo = self.ram.get((zpaddr + self.x as usize) & 0xff) as usize;
        let addrhi = self.ram.get((zpaddr + self.x as usize + 1) & 0xff) as usize;
        let address = addrlo + (addrhi << 8);
        self.eor(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 6;
    }
    fn eorpa8y(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrlo = self.ram.get(zpaddr) as usize;
        let addrhi = self.ram.get((zpaddr + 1) & 0xff) as usize;
        let crosspage = addrlo + self.y as usize > 255;
        let address = (addrlo + (addrhi << 8) + self.y as usize) & 0xffff;
        self.eor(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 5 + crosspage as u64;
    }
    fn or(&mut self, address: usize) {
        let arg = self.ram.get(address);
        let temp = self.a | arg;
        let nf = (temp & 0x80) == 0x80;
        let zf = temp == 0;
        self.a = temp;
        self.flags &= 0x7d;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1;
    }
    fn orad8(&mut self) {
        let address = (self.pc as usize + 1) & 0xffff;
        self.or(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 2;
    }
    fn oraa8(&mut self) {
        let address = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        self.or(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 3;
    }
    fn oraa8x(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let address = (zpaddr + self.x as usize) & 0xff;
        self.or(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 4;
    }
    fn oraa16(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = addrlo + (addrhi << 8);
        self.or(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4;
    }
    fn oraa16x(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let crosspage = addrlo + self.x as usize > 0xff;
        let address = (addrlo + (addrhi << 8) + self.x as usize) & 0xffff;
        self.or(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4 + crosspage as u64;
    }
    fn oraa16y(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let crosspage = addrlo + self.y as usize > 0xff;
        let address = (addrlo + (addrhi << 8) + self.y as usize) & 0xffff;
        self.or(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4 + crosspage as u64;
    }
    fn orapa8x(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrlo = self.ram.get((zpaddr + self.x as usize) & 0xff) as usize;
        let addrhi = self.ram.get((zpaddr + self.x as usize + 1) & 0xff) as usize;
        let address = addrlo + (addrhi << 8);
        self.or(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 6;
    }
    fn orapa8y(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrlo = self.ram.get(zpaddr) as usize;
        let addrhi = self.ram.get((zpaddr + 1) & 0xff) as usize;
        let crosspage = addrlo + self.y as usize > 255;
        let address = (addrlo + (addrhi << 8) + self.y as usize) & 0xffff;
        self.or(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 5 + crosspage as u64;
    }
    fn asl(&mut self, address: usize) {
        let mut temp = self.ram.get(address);
        let cf = (temp & 0x80) == 0x80;
        temp <<= 1;
        let nf = (temp & 0x80) == 0x80;
        let zf = temp == 0;
        self.ram.set(address, temp);
        self.flags &= 0x7c;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1 | cf as u8;
    }
    fn asla(&mut self) {
        let temp = self.a << 1;
        let nf = (temp & 0x80) == 0x80;
        let zf = temp == 0;
        let cf = (self.a & 0x80) == 0x80;
        self.a = temp;
        self.flags &= 0x7c;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1 | cf as u8;
        self.pc = (self.pc as u32 + 1) as u16;
        self.c += 2;
    }
    fn asla8(&mut self) {
        let address = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        self.asl(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 5;
    }
    fn asla8x(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let address = (zpaddr + self.x as usize) & 0xff;
        self.asl(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 6;
    }
    fn asla16(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = addrlo + (addrhi << 8);
        self.asl(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 6;
    }
    fn asla16x(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = (addrlo + (addrhi << 8) + self.x as usize) & 0xffff;
        self.asl(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 7;
    }
    fn rol(&mut self, address: usize) {
        let mut temp = self.ram.get(address);
        let cf = (temp & 0x80) == 0x80;
        temp = temp << 1 | self.flags & 1;
        let nf = (temp & 0x80) == 0x80;
        let zf = temp == 0;
        self.ram.set(address, temp);
        self.flags &= 0x7c;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1 | cf as u8;
    }
    fn rola(&mut self) {
        let temp = self.a << 1 | self.flags & 1;
        let nf = (temp & 0x80) == 0x80;
        let zf = temp == 0;
        let cf = (self.a & 0x80) == 0x80;
        self.a = temp;
        self.flags &= 0x7c;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1 | cf as u8;
        self.pc = (self.pc as u32 + 1) as u16;
        self.c += 2;
    }
    fn rola8(&mut self) {
        let address = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        self.rol(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 5;
    }
    fn rola8x(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let address = (zpaddr + self.x as usize) & 0xff;
        self.rol(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 6;
    }
    fn rola16(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = addrlo + (addrhi << 8);
        self.rol(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 6;
    }
    fn rola16x(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = (addrlo + (addrhi << 8) + self.x as usize) & 0xffff;
        self.rol(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 7;
    }
    fn lsr(&mut self, address: usize) {
        let arg = self.ram.get(address);
        let cf = (arg & 1) == 1;
        let temp = arg >> 1;
        let nf = (temp & 0x80) == 0x80;
        let zf = temp == 0;
        self.ram.set(address, temp);
        self.flags &= 0x7c;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1 | cf as u8;
    }
    fn lsra(&mut self) {
        let cf = (self.a & 1) == 1;
        let temp = self.a >> 1;
        let nf = (temp & 0x80) == 0x80;
        let zf = temp == 0;
        self.a = temp;
        self.flags &= 0x7c;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1 | cf as u8;
        self.pc = (self.pc as u32 + 1) as u16;
        self.c += 2;
    }
    fn lsra8(&mut self) {
        let address = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        self.lsr(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 5;
    }
    fn lsra8x(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let address = (zpaddr + self.x as usize) & 0xff;
        self.lsr(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 6;
    }
    fn lsra16(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = addrlo + (addrhi << 8);
        self.lsr(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 6;
    }
    fn lsra16x(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = (addrlo + (addrhi << 8) + self.x as usize) & 0xffff;
        self.lsr(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 7;
    }
    fn ror(&mut self, address: usize) {
        let mut temp = self.ram.get(address);
        let cf = (temp & 1) == 1;
        temp = temp >> 1 | self.flags << 7;
        let nf = (temp & 0x80) == 0x80;
        let zf = temp == 0;
        self.ram.set(address, temp);
        self.flags &= 0x7c;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1 | cf as u8;
    }
    fn rora(&mut self) {
        let cf = (self.a & 1) == 1;
        let temp = self.a >> 1 | self.flags << 7;
        let nf = (temp & 0x80) == 0x80;
        let zf = temp == 0;
        self.a = temp;
        self.flags &= 0x7c;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1 | cf as u8;
        self.pc = (self.pc as u32 + 1) as u16;
        self.c += 2;
    }
    fn rora8(&mut self) {
        let address = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        self.ror(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 5;
    }
    fn rora8x(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let address = (zpaddr + self.x as usize) & 0xff;
        self.ror(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 6;
    }
    fn rora16(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = addrlo + (addrhi << 8);
        self.ror(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 6;
    }
    fn rora16x(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = (addrlo + (addrhi << 8) + self.x as usize) & 0xffff;
        self.ror(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 7;
    }
    fn cmp(&mut self, arg: u8) {
        let temp = self.a as u16 + !arg as u16 + 1;
        let nf = (temp & 0x80) == 0x80;
        let zf = temp as u8 == 0;
        let cf = temp > 255;
        self.flags &= 0x7c;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1 | cf as u8;
    }
    fn cmpd8(&mut self) {
        let address = (self.pc as usize + 1) & 0xffff;
        let arg = self.ram.get(address);
        self.cmp(arg);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 2;
    }
    fn cmpa8(&mut self) {
        let address = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let arg = self.ram.get(address);
        self.cmp(arg);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 3;
    }
    fn cmpa8x(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let address = (zpaddr + self.x as usize) & 0xff;
        let arg = self.ram.get(address);
        self.cmp(arg);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 4;
    }
    fn cmpa16(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = addrlo + (addrhi << 8);
        let arg = self.ram.get(address);
        self.cmp(arg);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4;
    }
    fn cmpa16x(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let crosspage = addrlo + self.x as usize > 0xff;
        let address = (addrlo + (addrhi << 8) + self.x as usize) & 0xffff;
        let arg = self.ram.get(address);
        self.cmp(arg);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4 + crosspage as u64;
    }
    fn cmpa16y(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let crosspage = addrlo + self.y as usize > 0xff;
        let address = (addrlo + (addrhi << 8) + self.y as usize) & 0xffff;
        let arg = self.ram.get(address);
        self.cmp(arg);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4 + crosspage as u64;
    }
    fn cmppa8x(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrlo = self.ram.get((zpaddr + self.x as usize) & 0xff) as usize;
        let addrhi = self.ram.get((zpaddr + self.x as usize + 1) & 0xff) as usize;
        let address = addrlo + (addrhi << 8);
        let arg = self.ram.get(address);
        self.cmp(arg);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 6;
    }
    fn cmppa8y(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrlo = self.ram.get(zpaddr) as usize;
        let addrhi = self.ram.get((zpaddr + 1) & 0xff) as usize;
        let crosspage = addrlo + self.y as usize > 255;
        let address = (addrlo + (addrhi << 8) + self.y as usize) & 0xffff;
        let arg = self.ram.get(address);
        self.cmp(arg);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 5 + crosspage as u64;
    }
    fn cpx(&mut self, address: usize) {
        let arg = self.ram.get(address);
        let temp = self.x as u16 + !arg as u16 + 1;
        let nf = (temp & 0x80) == 0x80;
        let zf = temp as u8 == 0;
        let cf = temp > 255;
        self.flags &= 0x7c;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1 | cf as u8;
    }
    fn cpxd8(&mut self) {
        let address = (self.pc as usize + 1) & 0xffff;
        self.cpx(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 2;
    }
    fn cpxa8(&mut self) {
        let address = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        self.cpx(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 3;
    }
    fn cpxa16(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = addrlo + (addrhi << 8);
        self.cpx(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4;
    }
    fn cpy(&mut self, address: usize) {
        let arg = self.ram.get(address);
        let temp = self.y as u16 + !arg as u16 + 1;
        let nf = (temp & 0x80) == 0x80;
        let zf = temp as u8 == 0;
        let cf = temp > 255;
        self.flags &= 0x7c;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1 | cf as u8;
    }
    fn cpyd8(&mut self) {
        let address = (self.pc as usize + 1) & 0xffff;
        self.cpy(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 2;
    }
    fn cpya8(&mut self) {
        let address = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        self.cpy(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 3;
    }
    fn cpya16(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = addrlo + (addrhi << 8);
        self.cpy(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4;
    }
    fn lda(&mut self, address: usize) {
        self.a = self.ram.get(address);
        let zf = self.a == 0;
        let nf = self.a > 127;
        self.flags &= 0x7d;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1;
    }
    fn ldad8(&mut self) {
        self.a = self.ram.get((self.pc as usize + 1) & 0xffff);
        let zf = self.a == 0;
        let nf = self.a > 127;
        self.flags &= 0x7d;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1;
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 2;
    }
    fn ldaa8(&mut self) {
        let address = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        self.lda(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 3;
    }
    fn ldaa8x(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let address = (zpaddr + self.x as usize) & 0xff;
        self.lda(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 4;
    }
    fn ldaa16(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = addrlo + (addrhi << 8);
        self.lda(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4;
    }
    fn ldaa16x(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let crosspage = addrlo + self.x as usize > 0xff;
        let address = (addrlo + (addrhi << 8) + self.x as usize) & 0xffff;
        self.lda(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4 + crosspage as u64;
    }
    fn ldaa16y(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let crosspage = addrlo + self.y as usize > 0xff;
        let address = (addrlo + (addrhi << 8) + self.y as usize) & 0xffff;
        self.lda(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4 + crosspage as u64;
    }
    fn ldapa8x(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrlo = self.ram.get((zpaddr + self.x as usize) & 0xff) as usize;
        let addrhi = self.ram.get((zpaddr + self.x as usize + 1) & 0xff) as usize;
        let address = addrlo + (addrhi << 8);
        self.lda(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 6;
    }
    fn ldapa8y(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrlo = self.ram.get(zpaddr) as usize;
        let addrhi = self.ram.get((zpaddr + 1) & 0xff) as usize;
        let crosspage = addrlo + self.y as usize > 255;
        let address = (addrlo + self.y as usize + addrhi * 256) & 0xffff;
        self.lda(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 5 + crosspage as u64;
    }
    fn ldx(&mut self, address: usize) {
        self.x = self.ram.get(address);
        let zf = self.x == 0;
        let nf = self.x > 127;
        self.flags &= 0x7d;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1;
    }
    fn ldxd8(&mut self) {
        self.x = self.ram.get((self.pc as usize + 1) & 0xffff);
        let zf = self.x == 0;
        let nf = self.x > 127;
        self.flags &= 0x7d;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1;
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 2;
    }
    fn ldxa8(&mut self) {
        let address = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        self.ldx(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 3;
    }
    fn ldxa8y(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let address = (zpaddr + self.y as usize) & 0xff;
        self.ldx(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 4;
    }
    fn ldxa16(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = addrlo + (addrhi << 8);
        self.ldx(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4;
    }
    fn ldxa16y(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let crosspage = addrlo + self.y as usize > 0xff;
        let address = (addrlo + (addrhi << 8) + self.y as usize) & 0xffff;
        self.ldx(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4 + crosspage as u64;
    }
    fn ldy(&mut self, address: usize) {
        self.y = self.ram.get(address);
        let zf = self.y == 0;
        let nf = self.y > 127;
        self.flags &= 0x7d;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1;
    }
    fn ldyd8(&mut self) {
        self.y = self.ram.get((self.pc as usize + 1) & 0xffff);
        let zf = self.y == 0;
        let nf = self.y > 127;
        self.flags &= 0x7d;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1;
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 2;
    }
    fn ldya8(&mut self) {
        let address = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        self.ldy(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 3;
    }
    fn ldya8x(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let address = (zpaddr + self.x as usize) & 0xff;
        self.ldy(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 4;
    }
    fn ldya16(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = addrlo + (addrhi << 8);
        self.ldy(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4;
    }
    fn ldya16x(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let crosspage = addrlo + self.x as usize > 0xff;
        let address = (addrlo + (addrhi << 8) + self.x as usize) & 0xffff;
        self.ldy(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4 + crosspage as u64;
    }
    fn staa8(&mut self) {
        let address = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        self.ram.set(address, self.a);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 3;
    }
    fn staa8x(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let address = (zpaddr + self.x as usize) & 0xff;
        self.ram.set(address, self.a);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 4;
    }
    fn staa16(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = addrlo + (addrhi << 8);
        self.ram.set(address, self.a);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4;
    }
    fn staa16x(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = (addrlo + (addrhi << 8) + self.x as usize) & 0xffff;
        self.ram.set(address, self.a);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 5;
    }
    fn staa16y(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = (addrlo + (addrhi << 8) + self.y as usize) & 0xffff;
        self.ram.set(address, self.a);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 5;
    }
    fn stapa8x(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrlo = self.ram.get((zpaddr + self.x as usize) & 0xff) as usize;
        let addrhi = self.ram.get((zpaddr + self.x as usize + 1) & 0xff) as usize;
        let address = addrlo + (addrhi << 8);
        self.ram.set(address, self.a);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 6;
    }
    fn stapa8y(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrlo = self.ram.get(zpaddr) as usize;
        let addrhi = self.ram.get((zpaddr + 1) & 0xff) as usize;
        let address = (addrlo + self.y as usize + addrhi * 256) & 0xffff;
        self.ram.set(address, self.a);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 6;
    }
    fn stxa8(&mut self) {
        let address = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        self.ram.set(address, self.x);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 3;
    }
    fn stxa8y(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let address = (zpaddr + self.y as usize) & 0xff;
        self.ram.set(address, self.x);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 4;
    }
    fn stxa16(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = addrlo + (addrhi << 8);
        self.ram.set(address, self.x);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4;
    }
    fn stya8(&mut self) {
        let address = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        self.ram.set(address, self.y);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 3;
    }
    fn stya8x(&mut self) {
        let zpaddr = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let address = (zpaddr + self.x as usize) & 0xff;
        self.ram.set(address, self.y);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 4;
    }
    fn stya16(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = addrlo + (addrhi << 8);
        self.ram.set(address, self.y);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4;
    }
    fn dec(&mut self, address: usize) {
        let temp = (self.ram.get(address) as u16 + 0xff) as u8;
        self.ram.set(address, temp);
        let zf = temp == 0;
        let nf = (temp & 0x80) == 0x80;
        self.flags &= 0x7d;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1;
    }
    fn deca8(&mut self) {
        let address = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        self.dec(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 5;
    }
    fn deca8x(&mut self) {
        let address =
            (self.ram.get((self.pc as usize + 1) & 0xffff) as usize + self.x as usize) & 0xff;
        self.dec(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 6;
    }
    fn deca16(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = addrlo | addrhi << 8;
        self.dec(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 6;
    }
    fn deca16x(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = ((addrlo | addrhi << 8) + self.x as usize) & 0xffff;
        self.dec(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 7;
    }
    fn inc(&mut self, address: usize) {
        let temp = (self.ram.get(address) as u16 + 1) as u8;
        self.ram.set(address, temp);
        let zf = temp == 0;
        let nf = (temp & 0x80) == 0x80;
        self.flags &= 0x7d;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1;
    }
    fn inca8(&mut self) {
        let address = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        self.inc(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 5;
    }
    fn inca8x(&mut self) {
        let address =
            (self.ram.get((self.pc as usize + 1) & 0xffff) as usize + self.x as usize) & 0xff;
        self.inc(address);
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 6;
    }
    fn inca16(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = addrlo | addrhi << 8;
        self.inc(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 6;
    }
    fn inca16x(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = ((addrlo | addrhi << 8) + self.x as usize) & 0xffff;
        self.inc(address);
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 7;
    }
    fn dex(&mut self) {
        self.x = (self.x as u16 + 0xff) as u8;
        let zf = self.x == 0;
        let nf = (self.x & 0x80) == 0x80;
        self.flags &= 0x7d;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1;
        self.pc = (self.pc as u32 + 1) as u16;
        self.c += 2;
    }
    fn dey(&mut self) {
        self.y = (self.y as u16 + 0xff) as u8;
        self.pc = (self.pc as u32 + 1) as u16;
        let zf = self.y == 0;
        let nf = (self.y & 0x80) == 0x80;
        self.flags &= 0x7d;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1;
        self.c += 2;
    }
    fn inx(&mut self) {
        self.x = (self.x as u16 + 1) as u8;
        let zf = self.x == 0;
        let nf = (self.x & 0x80) == 0x80;
        self.flags &= 0x7d;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1;
        self.pc = (self.pc as u32 + 1) as u16;
        self.c += 2;
    }
    fn iny(&mut self) {
        self.y = (self.y as u16 + 1) as u8;
        let zf = self.y == 0;
        let nf = (self.y & 0x80) == 0x80;
        self.flags &= 0x7d;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1;
        self.pc = (self.pc as u32 + 1) as u16;
        self.c += 2;
    }
    fn jmpa16(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        self.pc = (addrlo + (addrhi << 8)) as u16;
        self.c += 3;
    }
    fn jmppa16(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;

        // NMOS 6502 JMP bug
        if addrlo == 0xff {
            self.pc = self.ram.get(addrhi << 8) as u16;
        } else {
            self.pc = self.ram.get(addrlo + (addrhi << 8) + 1) as u16;
        }
        self.pc = (self.pc << 8) + self.ram.get(addrlo + (addrhi << 8)) as u16;
        self.c += 5;
    }
    fn jsra16(&mut self) {
        let temppc = (self.pc as u32 + 2) as u16;

        // addrlo needs to be read here in case stack push results in
        // self modifying code
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        self.ram.set(0x100 | self.sp as usize, (temppc >> 8) as u8);
        self.ram
            .set(0x100 | ((self.sp as usize + 0xff) & 0xff), temppc as u8);
        self.sp = (self.sp as u16 + 0xfe) as u8;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        self.pc = (addrlo + (addrhi << 8)) as u16;
        self.c += 6;
    }
    fn rti(&mut self) {
        self.sp = (self.sp as u16 + 1) as u8;
        self.flags &= 0x30;
        self.flags |= self.ram.get(0x100 | self.sp as usize) & 0xcf;
        self.sp = (self.sp as u16 + 1) as u8;
        let addrlo = self.ram.get(0x100 | self.sp as usize) as u16;
        self.sp = (self.sp as u16 + 1) as u8;
        let addrhi = self.ram.get(0x100 | self.sp as usize) as u16;
        self.pc = addrlo | addrhi << 8;
        self.c += 6;
    }
    fn rts(&mut self) {
        self.sp = (self.sp as u16 + 1) as u8;
        let addrlo = self.ram.get(0x100 | self.sp as usize) as u16;
        self.sp = (self.sp as u16 + 1) as u8;
        let addrhi = self.ram.get(0x100 | self.sp as usize) as u16;
        self.pc = ((addrlo | addrhi << 8) as u32 + 1) as u16;
        self.c += 6;
    }
    fn branch(&mut self, condition: bool) {
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 2;
        if condition {
            let address = (self.pc as usize + 0xffff) & 0xffff;
            let temp = (self.pc as i32 + (self.ram.get(address) as i8 as i32 + 0x10000)) as u16;
            self.c += 1 + (temp >> 8 != self.pc >> 8) as u64;
            self.pc = temp;
        }
    }
    fn bcc(&mut self) {
        self.branch((self.flags & 1) == 0);
    }
    fn bcs(&mut self) {
        self.branch((self.flags & 1) == 1);
    }
    fn bne(&mut self) {
        self.branch((self.flags & 2) == 0);
    }
    fn beq(&mut self) {
        self.branch((self.flags & 2) == 2);
    }
    fn bpl(&mut self) {
        self.branch((self.flags & 128) == 0);
    }
    fn bmi(&mut self) {
        self.branch((self.flags & 128) == 128);
    }
    fn bvc(&mut self) {
        self.branch((self.flags & 64) == 0);
    }
    fn bvs(&mut self) {
        self.branch((self.flags & 64) == 64);
    }
    fn bita8(&mut self) {
        let address = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let temp = self.ram.get(address);
        let zf = (temp & self.a) == 0;
        self.flags &= 0x3d;
        self.flags |= temp & 0xc0 | (zf as u8) << 1;
        self.pc = (self.pc as u32 + 2) as u16;
        self.c += 3;
    }
    fn bita16(&mut self) {
        let addrlo = self.ram.get((self.pc as usize + 1) & 0xffff) as usize;
        let addrhi = self.ram.get((self.pc as usize + 2) & 0xffff) as usize;
        let address = addrlo + (addrhi << 8);
        let temp = self.ram.get(address);
        let zf = (temp & self.a) == 0;
        self.flags &= 0x3d;
        self.flags |= temp & 0xc0 | (zf as u8) << 1;
        self.pc = (self.pc as u32 + 3) as u16;
        self.c += 4;
    }
    fn pha(&mut self) {
        self.ram.set(0x100 | self.sp as usize, self.a);
        self.sp = (self.sp as u16 + 0xff) as u8;
        self.pc = (self.pc as u32 + 1) as u16;
        self.c += 3;
    }
    fn php(&mut self) {
        self.ram.set(0x100 | self.sp as usize, self.flags | 0x30);
        self.sp = (self.sp as u16 + 0xff) as u8;
        self.pc = (self.pc as u32 + 1) as u16;
        self.c += 3;
    }
    fn pla(&mut self) {
        self.sp = (self.sp as u16 + 1) as u8;
        self.a = self.ram.get(0x100 | self.sp as usize);
        let zf = self.a == 0;
        let nf = (self.a & 0x80) == 0x80;
        self.flags &= 0x7d;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1;
        self.pc = (self.pc as u32 + 1) as u16;
        self.c += 4;
    }
    fn plp(&mut self) {
        self.sp = (self.sp as u16 + 1) as u8;
        self.flags &= 0x30;
        self.flags |= self.ram.get(0x100 | self.sp as usize) & 0xcf;
        self.pc = (self.pc as u32 + 1) as u16;
        self.c += 4;
    }
    fn clc(&mut self) {
        self.flags &= 0xfe;
        self.pc = (self.pc as u32 + 1) as u16;
        self.c += 2;
    }
    fn cld(&mut self) {
        self.flags &= 0xf7;
        self.pc = (self.pc as u32 + 1) as u16;
        self.c += 2;
    }
    fn cli(&mut self) {
        self.flags &= 0xfb;
        self.pc = (self.pc as u32 + 1) as u16;
        self.c += 2;
    }
    fn clv(&mut self) {
        self.flags &= 0xbf;
        self.pc = (self.pc as u32 + 1) as u16;
        self.c += 2;
    }
    fn sec(&mut self) {
        self.flags |= 1;
        self.pc = (self.pc as u32 + 1) as u16;
        self.c += 2;
    }
    fn sed(&mut self) {
        self.flags |= 8;
        self.pc = (self.pc as u32 + 1) as u16;
        self.c += 2;
    }
    fn sei(&mut self) {
        self.flags |= 4;
        self.pc = (self.pc as u32 + 1) as u16;
        self.c += 2;
    }
    fn tax(&mut self) {
        self.x = self.a;
        let zf = self.x == 0;
        let nf = (self.x & 0x80) == 0x80;
        self.flags &= 0x7d;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1;
        self.pc = (self.pc as u32 + 1) as u16;
        self.c += 2;
    }
    fn tay(&mut self) {
        self.y = self.a;
        let zf = self.y == 0;
        let nf = (self.y & 0x80) == 0x80;
        self.flags &= 0x7d;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1;
        self.pc = (self.pc as u32 + 1) as u16;
        self.c += 2;
    }
    fn tsx(&mut self) {
        self.x = self.sp;
        let zf = self.x == 0;
        let nf = (self.x & 0x80) == 0x80;
        self.flags &= 0x7d;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1;
        self.pc = (self.pc as u32 + 1) as u16;
        self.c += 2;
    }
    fn txa(&mut self) {
        self.a = self.x;
        let zf = self.a == 0;
        let nf = (self.a & 0x80) == 0x80;
        self.flags &= 0x7d;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1;
        self.pc = (self.pc as u32 + 1) as u16;
        self.c += 2;
    }
    fn txs(&mut self) {
        self.sp = self.x;
        self.pc = (self.pc as u32 + 1) as u16;
        self.c += 2;
    }
    fn tya(&mut self) {
        self.a = self.y;
        let zf = self.a == 0;
        let nf = (self.a & 0x80) == 0x80;
        self.flags &= 0x7d;
        self.flags |= (nf as u8) << 7 | (zf as u8) << 1;
        self.pc = (self.pc as u32 + 1) as u16;
        self.c += 2;
    }
    pub fn step(&mut self) {
        match self.ram.get(self.pc as usize) {
            0x00 => self.brk(),
            0x01 => self.orapa8x(),

            0x05 => self.oraa8(),
            0x06 => self.asla8(),

            0x08 => self.php(),
            0x09 => self.orad8(),
            0x0a => self.asla(),

            0x0d => self.oraa16(),
            0x0e => self.asla16(),

            0x10 => self.bpl(),
            0x11 => self.orapa8y(),

            0x15 => self.oraa8x(),
            0x16 => self.asla8x(),

            0x18 => self.clc(),
            0x19 => self.oraa16y(),

            0x1d => self.oraa16x(),
            0x1e => self.asla16x(),

            0x20 => self.jsra16(),
            0x21 => self.andpa8x(),

            0x24 => self.bita8(),
            0x25 => self.anda8(),
            0x26 => self.rola8(),

            0x28 => self.plp(),
            0x29 => self.andd8(),
            0x2a => self.rola(),

            0x2c => self.bita16(),
            0x2d => self.anda16(),
            0x2e => self.rola16(),

            0x30 => self.bmi(),
            0x31 => self.andpa8y(),

            0x35 => self.anda8x(),
            0x36 => self.rola8x(),

            0x38 => self.sec(),
            0x39 => self.anda16y(),

            0x3d => self.anda16x(),
            0x3e => self.rola16x(),

            0x40 => self.rti(),
            0x41 => self.eorpa8x(),

            0x45 => self.eora8(),
            0x46 => self.lsra8(),

            0x48 => self.pha(),
            0x49 => self.eord8(),
            0x4a => self.lsra(),

            0x4c => self.jmpa16(),
            0x4d => self.eora16(),
            0x4e => self.lsra16(),

            0x50 => self.bvc(),
            0x51 => self.eorpa8y(),

            0x55 => self.eora8x(),
            0x56 => self.lsra8x(),

            0x58 => self.cli(),
            0x59 => self.eora16y(),

            0x5d => self.eora16x(),
            0x5e => self.lsra16x(),

            0x60 => self.rts(),
            0x61 => self.adcpa8x(),

            0x65 => self.adca8(),
            0x66 => self.rora8(),

            0x68 => self.pla(),
            0x69 => self.adcd8(),
            0x6a => self.rora(),

            0x6c => self.jmppa16(),
            0x6d => self.adca16(),
            0x6e => self.rora16(),

            0x70 => self.bvs(),
            0x71 => self.adcpa8y(),

            0x75 => self.adca8x(),
            0x76 => self.rora8x(),

            0x78 => self.sei(),
            0x79 => self.adca16y(),

            0x7d => self.adca16x(),
            0x7e => self.rora16x(),

            0x81 => self.stapa8x(),

            0x84 => self.stya8(),
            0x85 => self.staa8(),
            0x86 => self.stxa8(),

            0x88 => self.dey(),

            0x8a => self.txa(),

            0x8c => self.stya16(),
            0x8d => self.staa16(),
            0x8e => self.stxa16(),

            0x90 => self.bcc(),
            0x91 => self.stapa8y(),

            0x94 => self.stya8x(),
            0x95 => self.staa8x(),
            0x96 => self.stxa8y(),

            0x98 => self.tya(),
            0x99 => self.staa16y(),
            0x9a => self.txs(),

            0x9d => self.staa16x(),

            0xa0 => self.ldyd8(),
            0xa1 => self.ldapa8x(),
            0xa2 => self.ldxd8(),

            0xa4 => self.ldya8(),
            0xa5 => self.ldaa8(),
            0xa6 => self.ldxa8(),

            0xa8 => self.tay(),
            0xa9 => self.ldad8(),
            0xaa => self.tax(),

            0xac => self.ldya16(),
            0xad => self.ldaa16(),
            0xae => self.ldxa16(),

            0xb0 => self.bcs(),
            0xb1 => self.ldapa8y(),

            0xb4 => self.ldya8x(),
            0xb5 => self.ldaa8x(),
            0xb6 => self.ldxa8y(),

            0xb8 => self.clv(),
            0xb9 => self.ldaa16y(),
            0xba => self.tsx(),

            0xbc => self.ldya16x(),
            0xbd => self.ldaa16x(),
            0xbe => self.ldxa16y(),

            0xc0 => self.cpyd8(),
            0xc1 => self.cmppa8x(),

            0xc4 => self.cpya8(),
            0xc5 => self.cmpa8(),
            0xc6 => self.deca8(),

            0xc8 => self.iny(),
            0xc9 => self.cmpd8(),
            0xca => self.dex(),

            0xcc => self.cpya16(),
            0xcd => self.cmpa16(),
            0xce => self.deca16(),

            0xd0 => self.bne(),
            0xd1 => self.cmppa8y(),

            0xd5 => self.cmpa8x(),
            0xd6 => self.deca8x(),

            0xd8 => self.cld(),
            0xd9 => self.cmpa16y(),

            0xdd => self.cmpa16x(),
            0xde => self.deca16x(),

            0xe0 => self.cpxd8(),
            0xe1 => self.sbcpa8x(),

            0xe4 => self.cpxa8(),
            0xe5 => self.sbca8(),
            0xe6 => self.inca8(),

            0xe8 => self.inx(),
            0xe9 => self.sbcd8(),
            0xea => self.nop(),

            0xec => self.cpxa16(),
            0xed => self.sbca16(),
            0xee => self.inca16(),

            0xf0 => self.beq(),
            0xf1 => self.sbcpa8y(),

            0xf5 => self.sbca8x(),
            0xf6 => self.inca8x(),

            0xf8 => self.sed(),
            0xf9 => self.sbca16y(),

            0xfd => self.sbca16x(),
            0xfe => self.inca16x(),

            _ => panic!(
                "Opcode {:#04x} not implemented",
                self.ram.get(self.pc as usize)
            ),
        }
    }
}
