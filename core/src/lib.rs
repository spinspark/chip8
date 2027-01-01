mod instructions;

const MEMORY_SIZE: usize = 4096;
const REGISTER_COUNT: usize = 16;
const STACK_SIZE: usize = 16;
const FONT_SET_SIZE: usize = 80;
const DEFAULT_SEED: u64 = 0x1234_5678_9abc_def0;

pub struct Display;

impl Display {
    const RAW_WIDTH: u8 = 64;
    const RAW_HEIGHT: u8 = 32;

    pub const WIDTH_U8: u8 = Self::RAW_WIDTH;
    pub const WIDTH_USIZE: usize = Self::RAW_WIDTH as usize;
    pub const WIDTH_U32: u32 = Self::RAW_WIDTH as u32;
    pub const WIDTH_F32: f32 = Self::RAW_WIDTH as f32;

    pub const HEIGHT_U8: u8 = Self::RAW_HEIGHT;
    pub const HEIGHT_USIZE: usize = Self::RAW_HEIGHT as usize;
    pub const HEIGHT_U32: u32 = Self::RAW_HEIGHT as u32;
    pub const HEIGHT_F32: f32 = Self::RAW_HEIGHT as f32;
}

struct StartAddr;

impl StartAddr {
    pub const U16: u16 = 0x200;
    pub const USIZE: usize = Self::U16 as usize;
}

struct KeyCount;

impl KeyCount {
    pub const U8: u8 = 16;
    pub const USIZE: usize = Self::U8 as usize;
}

const FONT_SET: [u8; FONT_SET_SIZE] = [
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

#[derive(Debug, Clone)]
pub struct Chip8 {
    memory: [u8; MEMORY_SIZE],
    framebuffer: [bool; Display::WIDTH_USIZE * Display::HEIGHT_USIZE],
    registers: [u8; REGISTER_COUNT],
    index: u16,
    pc: u16,
    stack: [u16; STACK_SIZE],
    sp: u8,
    delay_timer: u8,
    sound_timer: u8,
    rng_state: u64,
    quirks: Quirks,
    keypad: [bool; KeyCount::USIZE],
    pressed_key: Option<usize>,
}

impl Chip8 {
    #[must_use]
    pub fn new() -> Self {
        Self::with_seed(DEFAULT_SEED)
    }

    #[must_use]
    pub fn with_seed(seed: u64) -> Self {
        let mut memory = [0; MEMORY_SIZE];
        memory[..FONT_SET_SIZE].copy_from_slice(&FONT_SET[..]);

        Self {
            memory,
            framebuffer: [false; Display::WIDTH_USIZE * Display::HEIGHT_USIZE],
            registers: [0; REGISTER_COUNT],
            index: 0,
            pc: StartAddr::U16,
            stack: [0; STACK_SIZE],
            sp: 0,
            delay_timer: 0,
            sound_timer: 0,
            rng_state: seed,
            quirks: Quirks::default(),
            keypad: [false; KeyCount::USIZE],
            pressed_key: None,
        }
    }

    pub fn reset(&mut self) {
        self.memory.fill(0);
        self.memory[..FONT_SET_SIZE].copy_from_slice(&FONT_SET[..]);
        self.framebuffer.fill(false);
        self.registers.fill(0);
        self.index = 0;
        self.pc = StartAddr::U16;
        self.stack.fill(0);
        self.sp = 0;
        self.delay_timer = 0;
        self.sound_timer = 0;
        self.keypad.fill(false);
        self.pressed_key = None;
    }

    /// Loads a program into the emulator's memory
    ///
    /// # Errors
    ///
    /// This function will return a [`LoadError`] if the program is too large to fit in memory.
    pub fn load_program(&mut self, data: &[u8]) -> Result<(), LoadError> {
        let max = MEMORY_SIZE - StartAddr::USIZE;
        if data.len() > max {
            return Err(LoadError::ProgramTooLarge {
                size: data.len(),
                max,
            });
        }

        self.memory[StartAddr::USIZE..(StartAddr::USIZE + data.len())].copy_from_slice(data);
        Ok(())
    }

    #[must_use]
    pub const fn is_beeping(&self) -> bool {
        self.sound_timer > 0
    }

    #[must_use]
    pub const fn framebuffer(&self) -> &[bool] {
        &self.framebuffer
    }

    #[must_use]
    pub const fn quirks(&self) -> Quirks {
        self.quirks
    }

    pub const fn set_quirks(&mut self, quirks: Quirks) {
        self.quirks = quirks;
    }

    pub const fn set_key(&mut self, idx: usize, pressed: bool) {
        if idx < KeyCount::USIZE {
            self.keypad[idx] = pressed;
        }
    }

    /// Runs a single cycle of the emulator by fetching, decoding, and executing an instruction.
    ///
    /// # Errors
    ///
    /// This function will return an [`ExecuteError`] if:
    ///
    /// * **`UndefinedInstruction`** - The fetched 16-bit opcode does not match any valid CHIP-8 instruction.
    /// * **`StackOverflow`** - A subroutine call (`0x2NNN`) is executed, but the call stack is already at maximum capacity.
    /// * **`StackUnderflow`** - A return instruction (`0x00EE`) is executed, but the call stack is already empty.
    pub fn emulate(&mut self) -> Result<(), ExecuteError> {
        // Fetch
        let opcode = self.fetch();

        // Decode and Execute
        self.execute(opcode)?;

        Ok(())
    }

    pub const fn tick_timers(&mut self) {
        if self.delay_timer > 0 {
            self.delay_timer -= 1;
        }

        if self.sound_timer > 0 {
            self.sound_timer -= 1;
        }
    }

    const fn fetch(&mut self) -> u16 {
        let high_byte = self.read_mem(self.pc) as u16;
        let low_byte = self.read_mem(self.pc + 1) as u16;
        let opcode = (high_byte << 8) | low_byte;
        self.pc = (self.pc + 2) & 0x0FFF;
        opcode
    }

    #[inline]
    pub(crate) const fn read_mem(&self, addr: u16) -> u8 {
        self.memory[(addr & 0x0FFF) as usize]
    }

    #[inline]
    pub(crate) const fn write_mem(&mut self, addr: u16, val: u8) {
        self.memory[(addr & 0x0FFF) as usize] = val;
    }

    fn execute(&mut self, opcode: u16) -> Result<(), ExecuteError> {
        let op = (opcode & 0xF000) >> 12;
        let x = (opcode & 0x0F00) >> 8;
        let vx = x as usize;
        let vy = ((opcode & 0x00F0) >> 4) as usize;
        let n = (opcode & 0x000F) as u8;
        let kk = (opcode & 0x00FF) as u8;
        let nnn = opcode & 0x0FFF;
        match (op, vx, vy, n) {
            (0x0, 0x0, 0xE, 0x0) => self.op_00e0(),
            (0x0, 0x0, 0xE, 0xE) => self.op_00ee()?,
            (0x1, _, _, _) => self.op_1nnn(nnn),
            (0x2, _, _, _) => self.op_2nnn(nnn)?,
            (0x3, _, _, _) => self.op_3xkk(vx, kk),
            (0x4, _, _, _) => self.op_4xkk(vx, kk),
            (0x5, _, _, 0x0) => self.op_5xy0(vx, vy),
            (0x6, _, _, _) => self.op_6xkk(vx, kk),
            (0x7, _, _, _) => self.op_7xkk(vx, kk),
            (0x8, _, _, 0x0) => self.op_8xy0(vx, vy),
            (0x8, _, _, 0x1) => self.op_8xy1(vx, vy),
            (0x8, _, _, 0x2) => self.op_8xy2(vx, vy),
            (0x8, _, _, 0x3) => self.op_8xy3(vx, vy),
            (0x8, _, _, 0x4) => self.op_8xy4(vx, vy),
            (0x8, _, _, 0x5) => self.op_8xy5(vx, vy),
            (0x8, _, _, 0x6) => self.op_8xy6(vx, vy),
            (0x8, _, _, 0x7) => self.op_8xy7(vx, vy),
            (0x8, _, _, 0xE) => self.op_8xye(vx, vy),
            (0x9, _, _, 0x0) => self.op_9xy0(vx, vy),
            (0xA, _, _, _) => self.op_annn(nnn),
            (0xB, _, _, _) => self.op_bnnn(vx, nnn),
            (0xC, _, _, _) => self.op_cxkk(vx, kk),
            (0xD, _, _, _) => self.op_dxyn(vx, vy, n),
            (0xE, _, 0x9, 0xE) => self.op_ex9e(vx),
            (0xE, _, 0xA, 0x1) => self.op_exa1(vx),
            (0xF, _, 0x0, 0x7) => self.op_fx07(vx),
            (0xF, _, 0x0, 0xA) => self.op_fx0a(vx),
            (0xF, _, 0x1, 0x5) => self.op_fx15(vx),
            (0xF, _, 0x1, 0x8) => self.op_fx18(vx),
            (0xF, _, 0x1, 0xE) => self.op_fx1e(vx),
            (0xF, _, 0x2, 0x9) => self.op_fx29(vx),
            (0xF, _, 0x3, 0x3) => self.op_fx33(vx),
            (0xF, _, 0x5, 0x5) => self.op_fx55(x),
            (0xF, _, 0x6, 0x5) => self.op_fx65(x),
            _ => return Err(ExecuteError::UndefinedInstruction(opcode)),
        }
        Ok(())
    }
}

impl Default for Chip8 {
    fn default() -> Self {
        Self::new()
    }
}

#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quirks {
    /// The AND, OR and XOR opcodes (`8xy1`, `8xy2` and `8xy3`) reset the flags register to zero.
    pub vf_reset: bool,
    /// The save and load opcodes (`Fx55` and `Fx65`) increment the index register.
    pub memory: bool,
    /// Sprites drawn at the bottom edge of the screen get clipped instead of wrapping around the screen.
    pub clip: bool,
    /// The shift opcodes (`8xy6` and `8xyE`) only operate on vX instead of storing the shifted version of vY in vX.
    pub shift: bool,
    /// The jump instruction (`Bnnn`) doesn't use v0, but vX instead where X is the highest nibble of nnn.
    pub jump: bool,
    /// The get key instruction (`Fx0A`) waits for a key press and key up.
    pub release: bool,
}

impl Quirks {
    /// Original 1977 RCA COSMAC VIP behaviour
    pub const CHIP8: Self = Self {
        vf_reset: true,
        memory: true,
        clip: true,
        shift: false,
        jump: false,
        release: true,
    };

    /// 1991 SUPER-CHIP 1.1 behaviour
    pub const SCHIP: Self = Self {
        vf_reset: false,
        memory: false,
        clip: true,
        shift: true,
        jump: true,
        release: false,
    };

    /// 2014 XO-CHIP behaviour
    pub const XO_CHIP: Self = Self {
        vf_reset: false,
        memory: true,
        clip: false,
        shift: false,
        jump: false,
        release: false,
    };
}

impl Default for Quirks {
    fn default() -> Self {
        Self::CHIP8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadError {
    ProgramTooLarge { size: usize, max: usize },
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::ProgramTooLarge { size, max } => write!(
                f,
                "Program size ({size} bytes) exceeds maximum ({max} bytes)"
            ),
        }
    }
}

impl std::error::Error for LoadError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecuteError {
    UndefinedInstruction(u16),
    StackOverflow,
    StackUnderflow,
}

impl std::fmt::Display for ExecuteError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::UndefinedInstruction(opcode) => write!(f, "Undefined instruction {opcode:#06x}"),
            Self::StackOverflow => write!(f, "Stack overflow"),
            Self::StackUnderflow => write!(f, "Stack underflow"),
        }
    }
}

impl std::error::Error for ExecuteError {}
