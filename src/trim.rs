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
    const NEWLINE: u8 = b'\n';

    // Traverse `buf` from the end and keep going as long as we encounter whitespace bytes
    // and we didn't go past `start`. Then, return a slice of the original `buf` representing
    // the portion of the original buffer that doesn't include any trailing whitespaces.
    #[inline(always)]
    fn find_to_trim(start: usize, buf: &[u8], end: usize) -> &[u8] {
        let mut end = end;
        // TODO: Use SIMD here too?
        while end > start && buf[end - 1] == b' ' {
            end -= 1;
        }
        &buf[start..end]
    }

    pub fn trim(buf: &[u8]) -> Vec<u8> {
        let mut new_bytes = Vec::with_capacity(buf.len());

        let mut pos_offset = 0;
        let mut current_line_start = 0;

        // Search for newlines using memchr (should use SIMD on most platforms)
        while let Some(i) = memchr::memchr(NEWLINE, &buf[current_line_start..]) {
            let line_end_index = pos_offset + i;

            let trimmed = find_to_trim(current_line_start, &buf, line_end_index);
            new_bytes.extend_from_slice(trimmed);
            new_bytes.push(NEWLINE);

            pos_offset = line_end_index + 1;
            current_line_start = pos_offset;
        }

        // Edge case handling: a buffer without newlines
        if current_line_start < buf.len() {
            let trimmed = find_to_trim(current_line_start, buf, buf.len());
            new_bytes.extend_from_slice(trimmed);
        }

        new_bytes
    }
}
