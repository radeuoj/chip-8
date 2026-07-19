use std::io::Read;

use anyhow::Result;

struct Emulator {
    registers: [u8; 16],
    memory: [u8; 4096],
    index: u16,
    pc: u16, // program counter
    stack: [u16; 16],
    sp: u8, // stack pointer
    delay_timer: u8,
    sound_timer: u8,
    keys: [bool; 16],
    video: [u8; Self::VIDEO_WIDTH as usize * Self::VIDEO_HEIGHT as usize],
    opcode: u16,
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
        };

        emulator.memory[Self::FONT_START_ADDR as usize..][..Self::FONT.len()]
            .copy_from_slice(&Self::FONT);

        emulator
    }
}

impl Emulator {
    const START_ADDR: u16 = 0x200;
    const FONT_START_ADDR: u16 = 0x50;
    const VIDEO_WIDTH: u16 = 64;
    const VIDEO_HEIGHT: u16 = 64;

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

    fn reg(&mut self, reg: u16) -> &mut u8 {
        &mut self.registers[reg as usize]
    }

    fn load_rom(&mut self, path: &str) -> Result<()> {
        let mut file = std::fs::File::open(path)?;
        file.read(&mut self.memory[Self::START_ADDR as usize..])?;

        Ok(())
    }

    /**
     * clear the screen
     */
    fn op_000e0(&mut self) {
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
        *self.reg(vx) += byte;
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
        *self.reg(vx) -= *self.reg(vy);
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
    fn op_8xy8(&mut self) {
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
            let sprite = self.memory[self.index as usize + row as usize];

            for col in 0..8 {
                let sprite_pixel = sprite & (0x80 >> col);
                let screen_pixel = self.video[((y + row) * Self::VIDEO_WIDTH + (x + col)) as usize];

                if sprite_pixel == 1 {
                    if screen_pixel == 1 {
                        *self.reg(0xF) = 1;
                    }

                    self.video[((y + row) * Self::VIDEO_WIDTH + (x + col)) as usize] ^= 1;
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
