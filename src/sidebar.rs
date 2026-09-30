fn char_to_byte_idx(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(s.len())
}

pub struct EditText {
    pub content: String,
}
impl EditText {
    pub fn char_at(&self, idx: usize) -> Option<char> {
        self.content.char_indices()
            .find(|(i, _)| *i == idx)
            .map(|(_, c)| c)
    }

    pub fn char_at_cursor(&self, cursor: &usize) -> char {
        self.char_at(*cursor).unwrap()
    }
    pub fn char_before_cursor(&self, cursor: &usize) -> char {
        self.char_at(*cursor - 1).unwrap()
    }

    pub fn char_idx_at_cursor(&self, cursor: &usize) -> usize {
        char_to_byte_idx(&self.content, *cursor)
    }
    pub fn char_idx_before_cursor(&self, cursor: &usize) -> usize {
        char_to_byte_idx(&self.content, *cursor - 1)
    }

    pub fn len(&self) -> usize {
        self.content.chars().count()
    }

    pub fn move_cursor(&self, left: bool, cursor: &mut usize) {
        if left && *cursor > 0 {
            *cursor -= 1;
        } else if !left && *cursor < self.len() {
            *cursor += 1;
        }
    }

    pub fn snap_cursor(&self, left: bool, cursor: &mut usize) {
        if left {
            // Leading spaces
            while *cursor > 0 {
                if self.char_before_cursor(cursor) != ' ' {
                    break;
                }
                *cursor -= 1;
            }
            // Word
            while *cursor > 0 {
                if self.char_before_cursor(cursor) == ' ' {
                    break;
                }
                *cursor -= 1;
            }
        } else {
            // Leading spaces
            while *cursor < self.len() {
                if self.char_at_cursor(cursor) != ' ' {
                    break;
                }
                *cursor += 1;
            }
            // Word
            while *cursor < self.len() {
                if self.char_at_cursor(cursor) == ' ' {
                    break;
                }
                *cursor += 1;
            }
        }
    }

    pub fn delete(&mut self, left: bool, cursor: &mut usize) {
        if left && *cursor > 0 {
            let byte_idx = self.char_idx_before_cursor(cursor);
            self.content.remove(byte_idx);
            *cursor -= 1;

        } else if !left && *cursor < self.len() {
            let byte_idx = self.char_idx_at_cursor(cursor);
            self.content.remove(byte_idx);
        }
    }

    pub fn delete_word(&mut self, left: bool, cursor: &mut usize) {
        if left {
            // Leading spaces
            while *cursor > 0 {
                if self.char_before_cursor(cursor) != ' ' {
                    break;
                }
                let byte_idx = self.char_idx_before_cursor(cursor);
                self.content.remove(byte_idx);
                *cursor -= 1;
            }
            // Word
            while *cursor > 0 {
                if self.char_before_cursor(cursor) != ' ' {
                    break;
                }
                let byte_idx = self.char_idx_before_cursor(cursor);
                self.content.remove(byte_idx);
                *cursor -= 1;
            }
        } else if *cursor < self.len() {
            // Leading spaces
            while self.len() > 0 {
                if self.char_at_cursor(cursor) != ' ' {
                    break;
                }
                let byte_idx = self.char_idx_at_cursor(cursor);
                self.content.remove(byte_idx);
            }
            // Word
            while self.len() > 0 {
                if self.char_at_cursor(cursor) != ' ' {
                    break;
                }
                let byte_idx = self.char_idx_at_cursor(cursor);
                self.content.remove(byte_idx);
            }
        }
    }

    pub fn insert_char(&mut self, c: char, cursor: &mut usize) {
        let byte_idx = self.char_idx_at_cursor(cursor);
        self.content.insert(byte_idx, c);
        *cursor += 1;
    }

    pub fn insert_str(&mut self, str: String, cursor: &mut usize) {
        for c in str.chars() {
            self.insert_char(c, cursor);
        }
    }
}

pub struct EditTextSingle {
    pub cursor: usize,
    pub content: EditText,
}
impl EditTextSingle {
    pub fn char_at(&self, idx: usize) -> Option<char> {
        self.content.char_at(idx)
    }

    pub fn char_at_cursor(&self) -> char {
        self.content.char_at_cursor(&self.cursor)
    }
    pub fn char_before_cursor(&self) -> char {
        self.content.char_before_cursor(&self.cursor)
    }

    pub fn char_idx_at_cursor(&self) -> usize {
        self.content.char_idx_at_cursor(&self.cursor)
    }
    pub fn char_idx_before_cursor(&self) -> usize {
        self.content.char_idx_before_cursor(&self.cursor)
    }

    pub fn len(&self) -> usize {
        self.content.len()
    }

    pub fn move_cursor(&mut self, left: bool) {
        self.content.move_cursor(left, &mut self.cursor)
    }

    pub fn snap_cursor(&mut self, left: bool) {
        self.content.snap_cursor(left, &mut self.cursor)
    }

    pub fn delete(&mut self, left: bool) {
        self.content.delete(left, &mut self.cursor)
    }

    pub fn delete_word(&mut self, left: bool) {
        self.content.delete_word(left, &mut self.cursor)
    }

    pub fn insert_char(&mut self, c: char) {
        self.content.insert_char(c, &mut self.cursor)
    }

    pub fn insert_str(&mut self, str: String) {
        self.content.insert_str(str, &mut self.cursor)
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

    pub fn lines_count(&self) -> usize {
        self.lines.len()
    }

    pub fn real_cursor_x(&self) -> usize {
        self.cursor_x.min(self.line().len())
    }

    pub fn fix_cursor_x(&mut self) {
        self.cursor_x = self.real_cursor_x()
    }

    pub fn char_at_cursor(&self) -> char {
        let line = self.line();
        line.char_at_cursor(&self.real_cursor_x())
    }
    pub fn char_before_cursor(&self) -> char {
        let line = self.line();
        line.char_before_cursor(&self.real_cursor_x())
    }

    pub fn char_idx_at_cursor(&self) -> usize {
        let line = self.line();
        line.char_idx_at_cursor(&self.real_cursor_x())
    }
    pub fn char_idx_before_cursor(&self) -> usize {
        let line = self.line();
        line.char_idx_before_cursor(&self.real_cursor_x())
    }

    pub fn total_len(&self) -> usize {
        self.lines.iter()
            .map(|l| l.len())
            .sum()
    }

    pub fn move_cursor_y(&mut self, up: bool) {
        if up && self.cursor_y > 0 {
            self.cursor_y -= 1;
        } else if !up && self.cursor_y < self.lines_count() {
            self.cursor_y += 1;
        }
    }
    pub fn snap_cursor_y(&mut self, up: bool) {
        if up {
            self.cursor_y = 0;
            self.cursor_x = 0;
        } else {
            self.cursor_y = self.lines_count();
            self.cursor_x = self.line().len();
        }
    }

    pub fn move_cursor_x(&mut self, left: bool) {
        self.fix_cursor_x();
        let mut cursor_x = self.cursor_x;
        self.line().move_cursor(left, &mut cursor_x);
        self.cursor_x = cursor_x;
    }
    pub fn snap_cursor_x(&mut self, left: bool) {
        self.fix_cursor_x();
        let mut cursor_x = self.cursor_x;
        self.line().snap_cursor(left, &mut cursor_x);
        self.cursor_x = cursor_x;
    }

    pub fn delete(&mut self, left: bool) {
        self.fix_cursor_x();
        let mut cursor_x = self.cursor_x;
        self.line_mut().delete(left, &mut cursor_x);
        self.cursor_x = cursor_x;
    }
    pub fn delete_word(&mut self, left: bool) {
        self.fix_cursor_x();
        let mut cursor_x = self.cursor_x;
        self.line_mut().delete_word(left, &mut cursor_x);
        self.cursor_x = cursor_x;
    }

    pub fn insert_char(&mut self, c: char) {
        self.fix_cursor_x();
        let mut cursor_x = self.cursor_x;
        self.line_mut().insert_char(c, &mut cursor_x);
        self.cursor_x = cursor_x;
    }
    pub fn insert_str(&mut self, str: String) {
        self.fix_cursor_x();
        let mut cursor_x = self.cursor_x;
        self.line_mut().insert_str(str, &mut cursor_x);
        self.cursor_x = cursor_x;
    }
}