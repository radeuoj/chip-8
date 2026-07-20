use std::{io::Read, time::{Duration, Instant}};

use anyhow::{Context, Result};

pub struct Emulator {
    registers: [u8; 16],
    memory: [u8; 4096],
    index: u16,
    pc: u16, // program counter
    stack: [u16; 16],
    sp: u8, // stack pointer
    delay_timer: u8,
    sound_timer: u8,
    pub keys: [bool; 16],
    pub video: [u32; Self::VIDEO_WIDTH as usize * Self::VIDEO_HEIGHT as usize],
    opcode: u16,
    last_delay: Instant,
}

impl Default for Emulator {
    fn default() -> Self {
        let mut emulator = Self {
            registers: [0; _],
            memory: [0; _],
            index: 0,
            pc: Self::START_ADDR,
            stack: [0; _],
            sp: 0,
            delay_timer: 0,
            sound_timer: 0,
            keys: [false; _],
            video: [0; _],
            opcode: 0,
            last_delay: Instant::now(),
        };

        emulator.memory[Self::FONT_START_ADDR as usize..][..Self::FONT.len()]
            .copy_from_slice(&Self::FONT);

        emulator
    }
}

type OpFunc = fn(&mut Emulator);

impl Emulator {
    const START_ADDR: u16 = 0x200;
    const FONT_START_ADDR: u16 = 0x50;
    pub const VIDEO_WIDTH: u16 = 64;
    pub const VIDEO_HEIGHT: u16 = 32;

    const FONT: [u8; 80] = [
        0xF0, 0x90, 0x90, 0x90, 0xF0, // 0
        0x20, 0x60, 0x20, 0x20, 0x70, // 1
        0xF0, 0x10, 0xF0, 0x80, 0xF0, // 2
        0xF0, 0x10, 0xF0, 0x10, 0xF0, // 3
        0x90, 0x90, 0xF0, 0x10, 0x10, // 4
        0xF0, 0x80, 0xF0, 0x10, 0xF0, // 5
        0xF0, 0x80, 0xF0, 0x90, 0xF0, // 6
        0xF0, 0x10, 0x20, 0x40, 0x40, // 7
        0xF0, 0x90, 0xF0, 0x90, 0xF0, // 8
        0xF0, 0x90, 0xF0, 0x10, 0xF0, // 9
        0xF0, 0x90, 0xF0, 0x90, 0x90, // A
        0xE0, 0x90, 0xE0, 0x90, 0xE0, // B
        0xF0, 0x80, 0x80, 0x80, 0xF0, // C
        0xE0, 0x90, 0x90, 0x90, 0xE0, // D
        0xF0, 0x80, 0xF0, 0x80, 0xF0, // E
        0xF0, 0x80, 0xF0, 0x80, 0x80, // F
    ];

    const TABLE: [OpFunc; 16] = [
        Self::table_0,
        Self::op_1nnn,
        Self::op_2nnn,
        Self::op_3xkk,
        Self::op_4xkk,
        Self::op_5xy0,
        Self::op_6xkk,
        Self::op_7xkk,
        Self::table_8,
        Self::op_9xy0,
        Self::op_annn,
        Self::op_bnnn,
        Self::op_cxkk,
        Self::op_dxyn,
        Self::table_e,
        Self::table_f,
    ];

    const TABLE_0: [OpFunc; 15] = {
        let mut table: [OpFunc; 15] = [Self::op_null; _];
        table[0x0] = Self::op_00e0;
        table[0xE] = Self::op_00ee;

        table
    };

    const TABLE_8: [OpFunc; 15] = [
        Self::op_8xy0,
        Self::op_8xy1,
        Self::op_8xy2,
        Self::op_8xy3,
        Self::op_8xy4,
        Self::op_8xy5,
        Self::op_8xy6,
        Self::op_8xy7,
        Self::op_null,
        Self::op_null,
        Self::op_null,
        Self::op_null,
        Self::op_null,
        Self::op_null,
        Self::op_8xye,
    ];

    const TABLE_E: [OpFunc; 15] = {
        let mut table: [OpFunc; 15] = [Self::op_null; _];
        table[0x1] = Self::op_exa1;
        table[0xE] = Self::op_ex9e;

        table
    };

    const TABLE_F: [OpFunc; 0x66] = {
        let mut table: [OpFunc; 0x66] = [Self::op_null; _];
        table[0x07] = Self::op_fx07;
        table[0x0A] = Self::op_fx0a;
        table[0x15] = Self::op_fx15;
        table[0x18] = Self::op_fx18;
        table[0x1E] = Self::op_fx1e;
        table[0x29] = Self::op_fx29;
        table[0x33] = Self::op_fx33;
        table[0x55] = Self::op_fx55;
        table[0x65] = Self::op_fx65;

        table
    };

    const DELAY_DURATION: Duration = Duration::from_nanos(1_000_000_000 / 60);

    fn reg(&mut self, reg: u16) -> &mut u8 {
        &mut self.registers[reg as usize]
    }

    pub fn load_rom(&mut self, path: &str) -> Result<()> {
        let mut file = std::fs::File::open(path).context("rom not found")?;
        file.read(&mut self.memory[Self::START_ADDR as usize..])?;

        Ok(())
    }

    pub fn cycle(&mut self) {
        self.opcode = ((self.memory[self.pc as usize] as u16) << 8) |
            self.memory[self.pc as usize + 1] as u16;

        self.pc += 2;

        Self::TABLE[(self.opcode as usize & 0xF000) >> 12](self);

        let now = Instant::now();
        while now - self.last_delay >= Self::DELAY_DURATION {
            if self.delay_timer > 0 {
                self.delay_timer -= 1;
            }

            if self.sound_timer > 0 {
                self.sound_timer -= 1;
            }

            self.last_delay += Self::DELAY_DURATION;
        }
    }

    fn table_0(&mut self) {
        Self::TABLE_0[self.opcode as usize & 0x000F](self);
    }

    fn table_8(&mut self) {
        Self::TABLE_8[self.opcode as usize & 0x000F](self);
    }

    fn table_e(&mut self) {
        Self::TABLE_E[self.opcode as usize & 0x000F](self);
    }

    fn table_f(&mut self) {
        Self::TABLE_F[self.opcode as usize & 0x00FF](self);
    }

    fn op_null(&mut self) {
        unreachable!("null op should not be called");
    }

    /**
     * clear the screen
     */
    fn op_00e0(&mut self) {
        self.video.fill(0);
    }

    /**
     * return
     */
    fn op_00ee(&mut self) {
        self.sp -= 1;
        self.pc = self.stack[self.sp as usize];
    }

    /**
     * jump to nnn
     */
    fn op_1nnn(&mut self) {
        let addr = self.opcode & 0x0FFF;
        self.pc = addr;
    }

    /**
     * call nnn
     */
    fn op_2nnn(&mut self) {
        let addr = self.opcode & 0x0FFF;
        self.stack[self.sp as usize] = self.pc;
        self.sp += 1;
        self.pc = addr;
    }

    /**
     * skip if vx = kk
     */
    fn op_3xkk(&mut self) {
        let vx = (self.opcode & 0x0F00) >> 8;
        let byte = (self.opcode & 0x00FF) as u8;

        if *self.reg(vx) == byte {
            self.pc += 2;
        }
    }

    /**
     * skip if vx != kk
     */
    fn op_4xkk(&mut self) {
        let vx = (self.opcode & 0x0F00) >> 8;
        let byte = (self.opcode & 0x00FF) as u8;

        if *self.reg(vx) != byte {
            self.pc += 2;
        }
    }

    /**
     * skip if vx = vy
     */
    fn op_5xy0(&mut self) {
        let vx = (self.opcode & 0x0F00) >> 8;
        let vy = (self.opcode & 0x00F0) >> 4;

        if *self.reg(vx) == *self.reg(vy) {
            self.pc += 2;
        }
    }

    /**
     * set vx = kk
     */
    fn op_6xkk(&mut self) {
        let vx = (self.opcode & 0x0F00) >> 8;
        let byte = (self.opcode & 0x00FF) as u8;
        *self.reg(vx) = byte;
    }

    /**
     * add kk to vx
     */
    fn op_7xkk(&mut self) {
        let vx = (self.opcode & 0x0F00) >> 8;
        let byte = (self.opcode & 0x00FF) as u8;
        *self.reg(vx) = self.reg(vx).wrapping_add(byte);
    }

    /**
     * set vx = vy
     */
    fn op_8xy0(&mut self) {
        let vx = (self.opcode & 0x0F00) >> 8;
        let vy = (self.opcode & 0x00F0) >> 4;
        *self.reg(vx) = *self.reg(vy);
    }

    /**
     * set vx = vx | vy
     */
    fn op_8xy1(&mut self) {
        let vx = (self.opcode & 0x0F00) >> 8;
        let vy = (self.opcode & 0x00F0) >> 4;
        *self.reg(vx) |= *self.reg(vy);
    }

    /**
     * set vx = vx & vy
     */
    fn op_8xy2(&mut self) {
        let vx = (self.opcode & 0x0F00) >> 8;
        let vy = (self.opcode & 0x00F0) >> 4;
        *self.reg(vx) &= *self.reg(vy);
    }

    /**
     * set vx = vx ^ vy
     */
    fn op_8xy3(&mut self) {
        let vx = (self.opcode & 0x0F00) >> 8;
        let vy = (self.opcode & 0x00F0) >> 4;
        *self.reg(vx) ^= *self.reg(vy);
    }

    /**
     * set vx = vx + vy
     * set vf = carry
     */
    fn op_8xy4(&mut self) {
        let vx = (self.opcode & 0x0F00) >> 8;
        let vy = (self.opcode & 0x00F0) >> 4;

        let sum = *self.reg(vx) as u16 + *self.reg(vy) as u16;
        *self.reg(0xF) = (sum > 0xFF) as u8;
        *self.reg(vx) = sum as u8;
    }

    /**
     * set vx = vx - vy
     * set vf = not borrow
     */
    fn op_8xy5(&mut self) {
        let vx = (self.opcode & 0x0F00) >> 8;
        let vy = (self.opcode & 0x00F0) >> 4;

        *self.reg(0xF) = (*self.reg(vx) > *self.reg(vy)) as u8;
        *self.reg(vx) = self.reg(vx).wrapping_sub(*self.reg(vy));
    }

    /**
     * set vx = vx >> 1
     * set vf = lsb
     */
    fn op_8xy6(&mut self) {
        let vx = (self.opcode & 0x0F00) >> 8;

        *self.reg(0xF) = *self.reg(vx) & 1;
        *self.reg(vx) >>= 1;
    }

    /**
     * set vx = vy - vx
     * set vf = not borrow
     */
    fn op_8xy7(&mut self) {
        let vx = (self.opcode & 0x0F00) >> 8;
        let vy = (self.opcode & 0x00F0) >> 4;

        *self.reg(0xF) = (*self.reg(vy) > *self.reg(vx)) as u8;
        *self.reg(vx) = *self.reg(vy) - *self.reg(vx);
    }

    /**
     * set vx = vx << 1
     * set vf = msb
     */
    fn op_8xye(&mut self) {
        let vx = (self.opcode & 0x0F00) >> 8;

        *self.reg(0xF) = *self.reg(vx) >> 7;
        *self.reg(vx) <<= 1;
    }

    /**
     * skip if vx != vy
     */
    fn op_9xy0(&mut self) {
        let vx = (self.opcode & 0x0F00) >> 8;
        let vy = (self.opcode & 0x00F0) >> 4;

        if *self.reg(vx) != *self.reg(vy) {
            self.pc += 2;
        }
    }

    /**
     * set i = nnn
     */
    fn op_annn(&mut self) {
        let addr = self.opcode & 0x0FFF;
        self.index = addr;
    }

    /**
     * jump to nnn + v0
     */
    fn op_bnnn(&mut self) {
        let addr = self.opcode & 0x0FFF;
        self.pc = *self.reg(0) as u16 + addr;
    }

    /**
     * set vx = random & kk
     */
    fn op_cxkk(&mut self) {
        let vx = (self.opcode & 0x0F00) >> 8;
        let byte = self.opcode & 0x00FF;
        *self.reg(vx) = rand::random::<u8>() & byte as u8;
    }

    /**
     * display n-byte sprite starting at addr i at (vx, vy)
     * set vf = collision
     */
    fn op_dxyn(&mut self) {
        let vx = (self.opcode & 0x0F00) >> 8;
        let vy = (self.opcode & 0x00F0) >> 4;
        let n = self.opcode & 0x000F;

        let x = *self.reg(vx) as u16 % Self::VIDEO_WIDTH;
        let y = *self.reg(vy) as u16 % Self::VIDEO_HEIGHT;

        *self.reg(0xF) = 0;

        for row in 0..n {
            if y + row >= Self::VIDEO_HEIGHT { break }
            let sprite = self.memory[self.index as usize + row as usize];

            for col in 0..8 {
                if x + col >= Self::VIDEO_WIDTH { break }
                let sprite_pixel = sprite & (0x80 >> col);
                let screen_pixel = self.video[((y + row) * Self::VIDEO_WIDTH + (x + col)) as usize];

                if sprite_pixel != 0 {
                    if screen_pixel != 0 {
                        *self.reg(0xF) = 1;
                    }

                    self.video[((y + row) * Self::VIDEO_WIDTH + (x + col)) as usize] ^= 0xFFFFFFFF;
                }
            }
        }
    }

    /**
     * skip if keys[vx] is pressed
     */
    fn op_ex9e(&mut self) {
        let vx = (self.opcode & 0x0F00) >> 8;
        let key = *self.reg(vx);

        if self.keys[key as usize] {
            self.pc += 2;
        }
    }

    /**
     * skip if keys[vx] is not pressed
     */
    fn op_exa1(&mut self) {
        let vx = (self.opcode & 0x0F00) >> 8;
        let key = *self.reg(vx);

        if !self.keys[key as usize] {
            self.pc += 2;
        }
    }

    /**
     * set vx = delay timer
     */
    fn op_fx07(&mut self) {
        let vx = (self.opcode & 0x0F00) >> 8;
        *self.reg(vx) = self.delay_timer;
    }

    /**
     * wait for a key press
     * set vx to value of key
     */
    fn op_fx0a(&mut self) {
        let vx = (self.opcode & 0x0F00) >> 8;

        for i in 0..16 {
            if self.keys[i] {
                *self.reg(vx) = i as u8;
                return;
            }
        }

        self.pc -= 2;
    }

    /**
     * set delay timer = vx
     */
    fn op_fx15(&mut self) {
        let vx = (self.opcode & 0x0F00) >> 8;
        self.delay_timer = *self.reg(vx);
    }

    /**
     * set sound timer = vx
     */
    fn op_fx18(&mut self) {
        let vx = (self.opcode & 0x0F00) >> 8;
        self.sound_timer = *self.reg(vx);
    }

    /**
     * add vx to i
     */
    fn op_fx1e(&mut self) {
        let vx = (self.opcode & 0x0F00) >> 8;
        self.index += *self.reg(vx) as u16;
    }

    /**
     * set i = location of sprite for digit vx
     */
    fn op_fx29(&mut self) {
        let vx = (self.opcode & 0x0F00) >> 8;
        let digit = *self.reg(vx) as u16;
        self.index = Self::FONT_START_ADDR + 5 * digit;
    }

    /**
     * store decimal repr of vx at i, i + 1 and i + 2
     */
    fn op_fx33(&mut self) {
        let vx = (self.opcode & 0x0F00) >> 8;
        let mut val = *self.reg(vx);
        let index = self.index as usize;

        self.memory[index + 2] = val % 10;
        val /= 10;

        self.memory[index + 1] = val % 10;
        val /= 10;

        self.memory[index] = val % 10;
    }

    /**
     * store registers v0..=vx in memory starting at i
     */
    fn op_fx55(&mut self) {
        let vx = (self.opcode & 0x0F00) >> 8;

        for i in 0..=vx {
            self.memory[(self.index + i) as usize] = *self.reg(i);
        }
    }

    /**
     * read registers v0..=vx in memory starting at i
     */
    fn op_fx65(&mut self) {
        let vx = (self.opcode & 0x0F00) >> 8;

        for i in 0..=vx {
            *self.reg(i) = self.memory[(self.index + i) as usize];
        }
    }
}
