#!/usr/bin/env python3
"""Makes src/second/{nnue,nnue_head,nnue_head_neon,nnue_layout,rel}.rs: main's own net code a second time, for a net of
another shape. Run from the repository's root; every change to the copied text is listed here, each must hit."""
import re
from pathlib import Path

SUBS = {
    "nnue.rs": [
        ("pub(crate) const H: usize = 1024;", "pub(crate) const H: usize = if cfg!(feature = \"second-as-main\") { 1024 } else { 1536 };", 1),
        ("crate::EMBEDDED_NET_FILE", "NOTHING", 5),
        ("    assert!(n == NET_BYTES", "    assert!(n == 0 || n == NET_BYTES", 1),
        ("use crate::hugemem::HugeBuf;\n", "use crate::hugemem::HugeBuf;\n/// The second net is always a file.\nconst NOTHING: &[u8] = &[];\n", 1),
    ],
    "nnue_head.rs": [
        ("pub(crate) const SKIP: bool = true;", "pub(crate) const SKIP: bool = cfg!(feature = \"second-as-main\");", 1),
        ("pub(crate) const H1: usize = 16;", "pub(crate) const H1: usize = if cfg!(feature = \"second-as-main\") { 16 } else { 32 };", 1),
    ],
    "nnue_head_neon.rs": [],
    "nnue_layout.rs": [],
    "rel.rs": [
        (re.compile(r"pub\(crate\) const EMBEDDED: &\[u8\] = \{.*?\n\};\n", re.S), "pub(crate) const EMBEDDED: &[u8] = &[];\n", 1),
        ('!EMBEDDED.is_empty() || cfg!(test)', "true", 1),
    ],
}
for name, subs in SUBS.items():
    t = Path("src", name).read_text()
    for a, b, n in subs:
        found = len(a.findall(t)) if hasattr(a, "findall") else t.count(a)
        assert found == n, (name, a, found)
        t = a.sub(lambda _: b, t) if hasattr(a, "sub") else t.replace(a, b)
    t = t.replace("crate::nnue", "crate::second::nnue").replace("crate::rel", "crate::second::rel")
    t = t.replace("#[cfg(test)]", "#[cfg(any())]")  # main's copy has the tests
    Path("src/second", name).write_text(t)
