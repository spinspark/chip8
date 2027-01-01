struct KeyCount;

impl KeyCount {
    pub const U8: u8 = 16;
    pub const USIZE: usize = Self::U8 as usize;
}

#[derive(Debug, Clone, Default)]
pub struct Keypad {
    keys: [bool; KeyCount::USIZE],
    waiting_key: Option<u8>,
}

impl Keypad {
    pub const fn set(&mut self, idx: usize, pressed: bool) {
        if idx < KeyCount::USIZE {
            self.keys[idx] = pressed;
        }
    }

    pub fn clear(&mut self) {
        self.keys.fill(false);
        self.waiting_key = None;
    }

    pub const fn is_pressed(&self, idx: u8) -> bool {
        idx < KeyCount::U8 && self.keys[idx as usize]
    }

    pub fn first_pressed(&self) -> Option<u8> {
        (0..KeyCount::U8).find(|&key| self.is_pressed(key))
    }

    pub fn wait_for_release(&mut self) -> Option<u8> {
        match self.waiting_key {
            None => {
                self.waiting_key = self.first_pressed();
                None
            }
            Some(key) if self.is_pressed(key) => None,
            Some(key) => {
                self.waiting_key = None;
                Some(key)
            }
        }
    }
}
