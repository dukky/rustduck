# seedpatch.py SRC [log] : research builds only. RUSTDUCK_ZSEED changes every Zobrist number, a neutral disturbance (other buckets, other partners in them).
# At 1M nodes in 64 MB that changes nothing (hardly any two positions share a bucket), so
# RUSTDUCK_ENOISE=s adds -1, 0 or +1 centipawn to every net evaluation, fixed by position and s: neutral, but another tree.
# With "log" (the tree-log build of team-cores-1228): name positions by the unseeded keys and keep the last tree in a file, so that trees of two processes can be compared.
import sys
src,*log=sys.argv[1:]
def sub(f,*pairs):
    s=open(f).read()
    for a,b in pairs: assert s.count(a)==1,(f,a,s.count(a)); s=s.replace(a,b)
    open(f,'w').write(s)
sub(src+'/src/tt.rs',("""    pub(crate) fn new() -> Self {
        let mut seed = 0x9e3779b97f4a7c15u64;
""","""    pub(crate) fn new() -> Self {
        static Z: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
        Self::seeded(*Z.get_or_init(|| std::env::var("RUSTDUCK_ZSEED").ok().and_then(|v| v.parse().ok()).unwrap_or(0)))
    }

    pub(crate) fn seeded(extra: u64) -> Self {
        let mut seed = 0x9e3779b97f4a7c15u64 ^ extra.wrapping_mul(0xD6E8_FEB8_6659_FD93);
"""))
sub(src+'/src/evalcache.rs',("        if let Ok(e) = i16::try_from(eval) {","""        static S: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
        let s = *S.get_or_init(|| std::env::var("RUSTDUCK_ENOISE").ok().and_then(|v| v.parse().ok()).unwrap_or(0));
        let eval = if s == 0 { eval } else { eval + ((key ^ s.wrapping_mul(0xD6E8_FEB8_6659_FD93)).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) as i32 % 3 - 1 };
        if let Ok(e) = i16::try_from(eval) {"""))
if log:
    sub(src+'/src/search.rs',("crate::lab::Visit { key, depth,","crate::lab::Visit { key: crate::lab::plain_key(board), depth,"))
    sub(src+'/src/lab.rs',("    let last = std::mem::replace(&mut *LAST.lock().unwrap(), set.clone());\n","""    let last = match std::env::var("TEAMSET_IN") {
        Ok(f) => std::fs::read_to_string(f).unwrap().lines().map(|l| { let (k, d) = l.split_once(' ').unwrap(); (k.parse().unwrap(), d.parse().unwrap()) }).collect(),
        _ => std::mem::replace(&mut *LAST.lock().unwrap(), set.clone()),
    };
    if let Ok(f) = std::env::var("TEAMSET_OUT") {
        std::fs::write(f, set.iter().map(|(k, d)| format!("{k} {d}\\n")).collect::<String>()).unwrap();
    }
"""),("const N: usize = 1 << 15;","""pub(crate) fn plain_key(board: &crate::Board) -> u64 {
    static Z: std::sync::OnceLock<crate::tt::Zobrist> = std::sync::OnceLock::new();
    crate::tt::board_hash(board, Z.get_or_init(|| crate::tt::Zobrist::seeded(0)))
}

const N: usize = 1 << 15;"""))
