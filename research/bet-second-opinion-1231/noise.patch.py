"""noise.patch.py SRC: RUSTDUCK_ENOISE=s adds -1, 0 or +1 centipawn to every net evaluation, fixed by position and s (from judge-check-1229). Unset: nothing."""
import sys
f = sys.argv[1] + '/src/evalcache.rs'; s = open(f).read(); a = "        if let Ok(e) = i16::try_from(eval) {"; assert s.count(a) == 1
open(f, 'w').write(s.replace(a, """        static S: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
        let s = *S.get_or_init(|| std::env::var("RUSTDUCK_ENOISE").ok().and_then(|v| v.parse().ok()).unwrap_or(0));
        let eval = if s == 0 { eval } else { eval + ((key ^ s.wrapping_mul(0xD6E8_FEB8_6659_FD93)).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) as i32 % 3 - 1 };
        if let Ok(e) = i16::try_from(eval) {"""))
