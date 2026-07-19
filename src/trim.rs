pub mod v1 {
    fn is_whitespace_leading_to_newline(i: usize, buf: &[u8]) -> bool {
        let mut j = i;

        while let Some(current_byte) = buf.get(j) {
            // Found a newline? exit
            if *current_byte == b'\n' {
                break;
            }

            // No whitespace, exit
            if !current_byte.is_ascii_whitespace() {
                return false;
            }

            // Found, keep going..
            j += 1;
        }

        true
    }

    pub fn trim(buf: &[u8]) -> Vec<u8> {
        let mut new_bytes = Vec::new();

        // TODO:
        // Easier algo:
        // Every time we find a whitespace, if it's close (on the right) to another newline
        // (or connected to a newline via series of whitespaces) then skip this byte.
        for (i, _) in buf.iter().enumerate() {
            let current_byte = buf[i];

            // Newline?
            if current_byte == b'\n' {
                new_bytes.push(current_byte);
                continue;
            }

            // FIXME: This is currently O(n**2) because we loop inside a loop.
            // I tried in v2 to get smarter, but I still didn't manage to fully
            // avoid the extra looping from the back.
            if !is_whitespace_leading_to_newline(i, buf) {
                new_bytes.push(current_byte);
            }
        }

        new_bytes
    }
}

pub mod v2 {
    use std::collections::VecDeque;

    pub fn trim(buf: &[u8]) -> VecDeque<u8> {
        let mut i = 0;
        let mut new_bytes = VecDeque::with_capacity(buf.len());

        let is_whitespace =
            |bytes: &VecDeque<u8>, index| bytes.get(index).is_some_and(|b| *b == b' ');

        while let Some(current_byte) = buf.get(i) {
            new_bytes.push_back(*current_byte);

            // Did we finish reading the current line?
            let next_byte = buf.get(i + 1);
            let reached_eol = next_byte.is_none() || next_byte.is_some_and(|v| *v == b'\n');

            // Navigate from the end and remove consecutive whitespaces
            if reached_eol {
                let mut j = new_bytes.len() - 1;
                let mut found_whitespace = is_whitespace(&new_bytes, j);

                while found_whitespace {
                    new_bytes.pop_back();

                    if j <= 0 {
                        break;
                    }

                    j -= 1;
                    found_whitespace = is_whitespace(&new_bytes, j);
                }
            }

            i += 1;
        }

        new_bytes
    }
}
