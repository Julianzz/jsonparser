#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(s) = std::str::from_utf8(data) {
        // Fuzz the parser: it should never panic, only return Result
        let _ = jsonparse::parse(s);
    }
});
