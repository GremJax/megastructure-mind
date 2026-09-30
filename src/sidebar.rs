fn char_to_byte_idx(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(s.len())
}

pub struct EditText {
    pub cursor: usize,
    pub content: String,
}
impl EditText {
    pub fn char_at(&self, idx: usize) -> Option<char> {
        self.content.char_indices()
            .find(|(i, _)| *i == idx)
            .map(|(_, c)| c)
    }

    pub fn char_at_cursor(&self) -> char {
        self.char_at(self.cursor).unwrap()
    }
    pub fn char_before_cursor(&self) -> char {
        self.char_at(self.cursor - 1).unwrap()
    }

    pub fn char_idx_at_cursor(&self) -> usize {
        char_to_byte_idx(&self.content, self.cursor)
    }
    pub fn char_idx_before_cursor(&self) -> usize {
        char_to_byte_idx(&self.content, self.cursor - 1)
    }

    pub fn len(&self) -> usize {
        self.content.chars().count()
    }

    pub fn move_cusor_distance(&mut self, distance: isize) {
        let new = self.cursor as isize + distance;
        let clamped = new.clamp(0, self.len() as isize);
        self.cursor = clamped as usize;
    }

    pub fn move_cursor(&mut self, left: bool) {
        if left && self.cursor > 0 {
            self.cursor -= 1;
        } else if !left && self.cursor < self.len() {
            self.cursor += 1;
        }
    }

    pub fn snap_cursor(&mut self, left: bool) {
        if left {
            // Leading spaces
            while self.cursor > 0 {
                if self.char_before_cursor() != ' ' {
                    break;
                }
                self.cursor -= 1;
            }
            // Word
            while self.cursor > 0 {
                if self.char_before_cursor() == ' ' {
                    break;
                }
                self.cursor -= 1;
            }
        } else {
            // Leading spaces
            while self.cursor < self.len() {
                if self.char_at_cursor() != ' ' {
                    break;
                }
                self.cursor += 1;
            }
            // Word
            while self.cursor < self.len() {
                if self.char_at_cursor() == ' ' {
                    break;
                }
                self.cursor += 1;
            }
        }
    }

    pub fn delete(&mut self, left: bool) {
        if left && self.cursor > 0 {
            let byte_idx = self.char_idx_before_cursor();
            self.content.remove(byte_idx);
            self.cursor -= 1;

        } else if !left && self.cursor < self.len() {
            let byte_idx = self.char_idx_at_cursor();
            self.content.remove(byte_idx);
        }
    }

    pub fn delete_word(&mut self, left: bool) {
        if left {
            // Leading spaces
            while self.cursor > 0 {
                if self.char_before_cursor() != ' ' {
                    break;
                }
                let byte_idx = self.char_idx_before_cursor();
                self.content.remove(byte_idx);
                self.cursor -= 1;
            }
            // Word
            while self.cursor > 0 {
                if self.char_before_cursor() != ' ' {
                    break;
                }
                let byte_idx = self.char_idx_before_cursor();
                self.content.remove(byte_idx);
                self.cursor -= 1;
            }
        } else if self.cursor < self.len() {
            // Leading spaces
            while self.len() > 0 {
                if self.char_at_cursor() != ' ' {
                    break;
                }
                let byte_idx = self.char_idx_at_cursor();
                self.content.remove(byte_idx);
            }
            // Word
            while self.len() > 0 {
                if self.char_at_cursor() != ' ' {
                    break;
                }
                let byte_idx = self.char_idx_at_cursor();
                self.content.remove(byte_idx);
            }
        }
    }

    pub fn insert_char(&mut self, c: char) {
        let byte_idx = self.char_idx_at_cursor();
        self.content.insert(byte_idx, c);
        self.cursor += 1;
    }

    pub fn insert_str(&mut self, str: String) {
        for c in str.chars() {
            self.insert_char(c);
        }
    }
}

pub struct EditTextLines {
    pub cursor_y: usize,
    pub cursor_x: usize,

    pub lines: Vec<EditText>,
}
impl EditTextLines {
    pub fn line(&self) -> &EditText {
        self.lines.get(self.cursor_y).unwrap()
    }

    pub fn line_mut(&mut self) -> &mut EditText {
        self.lines.get_mut(self.cursor_y).unwrap()
    }

    pub fn real_cursor_x(&self) -> usize {
        self.cursor_x.max(self.line().len())
    }
    
}