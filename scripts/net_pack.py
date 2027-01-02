#!/usr/bin/env python3
"""Write a net file in the compact 8-bit form the engine also reads (src/nnue.rs,
`unpack_i8`), or back to plain i16; with the relation rows of a net trained with --rel.

Compact form: b"RDN8", one byte shift, the output shifts (u16, 2 bits per output
bucket; `nnue-trainer outfit` writes them, this script writes 0 and refuses to
unpack others: the plain form cannot hold them), one zero byte, the feature weights as
i8 (weight = byte << shift), then the rest of the plain file unchanged. Exact
only when every feature weight fits: shift 0 for nets trained with --ft-clip,
shift 2 for i8x4 nets (QAT, all weights multiples of 4). Refuses otherwise. A net that is
compact already is taken as it is.

Relation rows: the trainer writes them as i16 to `<net>.rel`; the engine wants one byte each and a header with a
checksum of the net (src/rel.rs), in net/rel.bin or directly behind the net. If the source has rows, in either form, so
has the result: behind the net, or in the file given with --rel. --unpack writes `<dst>.rel` for the trainer.

  python3 scripts/net_pack.py net.bin packed.bin --hidden 1536 --kb 16
  python3 scripts/net_pack.py net.bin net/nnue.bin --kb 64 --rel net/rel.bin
  python3 scripts/net_pack.py packed.bin plain.bin --kb 16 --unpack
"""
import argparse
import array
import os
import struct
import sys
import zlib

MAGIC = b"RDN8"
REL_MAGIC = b"RDRL"
# The relation rows, and behind them, each or not, in this order: those for triples through one blocker (--xray,
# docs/xray-inputs.md), for the pawn pairs of either set (--pawn-pairs, docs/pawn-pairs.md), and for the 72 facts of files
# (--hot files, docs/cheap-inputs-2027-01-01.md). The sum tells which: {rows: (first pair row, pair rows)}.
REL_ROWS = 75040
XRAY_ROWS = 55296
PAIR_ROWS = {"near": 906, "files": 1488}
FILE_ROWS = 72
PIECE_ROWS = 392  # behind those of files: kings, mobility, loose pieces (--hot files,king,mob,loose --hot-side right)
KINDS = {REL_ROWS + x + n + f: (REL_ROWS + x, n) for x in (0, XRAY_ROWS) for n in (0, *PAIR_ROWS.values()) for f in (0, FILE_ROWS, FILE_ROWS + PIECE_ROWS)}
REL_ROW_COUNTS = tuple(KINDS)
assert len(KINDS) == 18
REL_WIDTHS = (256, 512)
# --pawns-direct (docs/pawn-pairs-speed.md): 2 x 906 rows of 16 i16 behind the relation rows; in the trainer's `.thr` file they
# follow the 768 + 1,048 rows of --threats and --pawns.
THREAT_ROWS = 14616
DIRECT_AT = 2 * 16 * (768 + 1048)
DIRECT_BYTES = 2 * 16 * 2 * PAIR_ROWS["near"]
# In the header's byte of column numbers: the facts of files lie on the columns that relations and pairs leave (--hot-side
# right), not on the relations'. Their number does not show it, and an engine that took the wrong side would play on.
FILES_BEHIND = 8
# The facts of pieces feed only the 32 columns of each half next to the pairs' (--piece-cols 32).
PIECES_NARROW = 16
REL_HEADER = struct.Struct("<4sBBHII")  # magic, version, columns of pawn pairs / 32 (0: all) + 16 x the same of triples through a blocker, columns, rows, Adler-32 of the net and the rows


def direct_rows(thr):
    """The rows for the head's first layer (--pawns-direct) of the trainer's `.thr` file: the engine's form."""
    if len(thr) != 2 * 16 * THREAT_ROWS:
        raise ValueError(f"{len(thr)} bytes are not {THREAT_ROWS} rows of 16 i16")
    return thr[DIRECT_AT : DIRECT_AT + DIRECT_BYTES]


def only_first(rows, half, n, what):
    """The header's number for rows on the first `n` columns of each half only; the others must be empty."""
    if n not in (64, 128) or any(any(rows[i + n : i + half]) for i in range(0, len(rows), half)):
        raise ValueError(f"{what} on more than {n} columns")
    return n // 32


def files_side(rows, half, pair_cols, side):
    """The header's mark for the 72 rows of facts of files; `side`: the trainer's --hot-side, left if it was not given."""
    if side not in ("left", "right"):
        raise ValueError("facts of files beside pawn pairs: say on which columns (--files-side left|right, the trainer's --hot-side)")
    near = any(any(rows[i : i + pair_cols]) for i in range(0, len(rows), half))
    far = any(any(rows[i + pair_cols : i + half]) for i in range(0, len(rows), half))
    if side == "left":
        if far and not near:
            raise ValueError(f"facts of files: nothing on the first {pair_cols} columns of each half, so trained with --hot-side right")
        return 0
    if pair_cols == 256:
        raise ValueError("facts of files on the right need pawn pairs on 64 or 128 columns, which leave them some")
    if near:
        raise ValueError(f"facts of files on the first {pair_cols} columns of each half, which are the pawn pairs'")
    return FILES_BEHIND


def rows_to_engine(raw, net, direct=b"", pair_cols=256, xray_cols=256, files=None):
    """The engine's file of relation rows from the trainer's i16 values, for the net file `net` (bytes); behind them
    `direct_rows`, if any. `pair_cols`, `xray_cols`, `files`: the trainer's --pair-cols, --xray-cols and
    --hot-side."""
    shape = [(n, c) for n in REL_ROW_COUNTS for c in REL_WIDTHS if len(raw) == 2 * n * c]
    if not shape:
        raise ValueError(f"{len(raw)} bytes are not {' or '.join(map(str, REL_ROW_COUNTS))} relation rows of {' or '.join(map(str, REL_WIDTHS))} i16")
    count, cols = shape[0]
    v = array.array("h")
    v.frombytes(raw)
    if sys.byteorder != "little":
        v.byteswap()
    if min(v) < -127 or max(v) > 127:
        raise ValueError(f"relation rows go from {min(v)} to {max(v)}, beyond 127: train with --rel-clip 127")
    if len(direct) not in (0, DIRECT_BYTES) or direct and count != REL_ROWS:
        raise ValueError("rows for the first layer: not all, or together with pawn pairs for the accumulators")
    body = array.array("b", v).tobytes() + direct
    narrow = 0
    first, n = KINDS[count]
    if n and pair_cols != 256:
        # The engine then keeps these columns only; the others must be empty.
        narrow = only_first(v[first * cols : (first + n) * cols], cols // 2, pair_cols, "pawn pairs")
    if first > REL_ROWS and xray_cols != 256:
        narrow |= only_first(v[REL_ROWS * cols : first * cols], cols // 2, xray_cols, "triples through a blocker") << 4
    if count > first + n and (n or files is not None):
        narrow |= files_side(v[(first + n) * cols :], cols // 2, pair_cols if n else 256, files)
    at = first + n + FILE_ROWS
    if count > at:
        # Not what the rows say by themselves: an engine is built for one width.
        half, v3 = cols // 2, v[at * cols :]
        if not any(any(v3[i : i + pair_cols]) or any(v3[i + pair_cols + 32 : i + half]) for i in range(0, len(v3), half)):
            narrow |= PIECES_NARROW
    return REL_HEADER.pack(REL_MAGIC, 1, narrow, cols, count, zlib.adler32(body, zlib.adler32(net))) + body


def rows_to_trainer(rows, net):
    """The reverse; checks that they belong to `net`."""
    magic, version, narrow, cols, n, check = REL_HEADER.unpack_from(rows)
    body = rows[REL_HEADER.size:]
    if (magic, version) != (REL_MAGIC, 1) or not {narrow & 7, narrow >> 4 & 14} <= {0, 2, 4} or n not in REL_ROW_COUNTS or len(body) not in (n * cols, n * cols + DIRECT_BYTES):
        raise ValueError("not a file of relation rows")
    if narrow & FILES_BEHIND and (n == sum(KINDS[n]) or not narrow & 7):
        raise ValueError("facts of files marked as behind narrow pawn pairs, but the file lacks one of them")
    if zlib.adler32(body, zlib.adler32(net)) != check:
        raise ValueError("these relation rows belong to another net")
    v = array.array("h", array.array("b", body[: n * cols]))
    if sys.byteorder != "little":
        v.byteswap()
    return v.tobytes()


def split_joined(data):
    """(net, engine rows or None) of a net file."""
    for count, cols, more in ((n, c, m) for n in REL_ROW_COUNTS for c in REL_WIDTHS for m in (0, DIRECT_BYTES)):
        at = len(data) - REL_HEADER.size - count * cols - more
        if at > 0 and data[at:at + 4] == REL_MAGIC:
            return data[:at], data[at:]
    return data, None


def read_net(path):
    """(net, trainer rows or None) of a net file and what stands beside it."""
    with open(path, "rb") as f:
        net, rows = split_joined(f.read())
    side = f"{path}.rel"
    if rows is not None:
        return net, rows_to_trainer(rows, net)
    if os.path.exists(side):
        with open(side, "rb") as f:
            return net, f.read()
    return net, None


def rel_columns(rows):
    """Columns of rows in the engine's form; 0 for none."""
    return REL_HEADER.unpack_from(rows)[3] if rows else 0


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("src")
    ap.add_argument("dst")
    ap.add_argument("--hidden", type=int, default=1536)
    ap.add_argument("--kb", type=int, help="king buckets x expert bands (e.g. 16, or 64 for kb16m-e4/s4)")
    ap.add_argument("--unpack", action="store_true")
    ap.add_argument("--rel", help="write the relation rows here, not behind the net (empty file: there are none)")
    ap.add_argument("--pair-cols", type=int, default=256, help="of a net trained with this switch")
    ap.add_argument("--xray-cols", type=int, default=256, help="of a net trained with this switch")
    ap.add_argument("--files-side", choices=("left", "right"), help="of a net with pawn pairs and the facts of files: the trainer's --hot-side (left if that was not given)")
    ap.add_argument("--direct", metavar="THR", help="the trainer's `.thr` file of a net trained with --pawns-direct: its rows follow the relation rows")
    a = ap.parse_args()
    try:
        data, rows = read_net(a.src)
        if a.direct and (rows is None or a.unpack):
            sys.exit("--direct needs a net with relation rows, and packs only")
    except ValueError as e:
        sys.exit(f"{a.src}: {e}")

    def write(net):
        rel = b""
        if rows is not None and not a.unpack:
            try:
                rel = rows_to_engine(rows, net, direct_rows(open(a.direct, "rb").read()) if a.direct else b"", a.pair_cols, a.xray_cols, a.files_side)
            except ValueError as e:
                sys.exit(f"{a.src}: {e}")
        with open(a.dst, "wb") as f:
            f.write(net if a.rel else net + rel)
        if a.unpack and rows is not None:
            with open(f"{a.dst}.rel", "wb") as f:
                f.write(rows)
        elif a.rel:
            with open(a.rel, "wb") as f:
                f.write(rel)
        if rows is not None:
            print(f"relation rows: {next(c for n in REL_ROW_COUNTS for c in REL_WIDTHS if len(rows) == 2 * n * c)} columns")
    if a.unpack:
        if data[:4] != MAGIC:
            sys.exit("not a compact 8-bit net")
        if any(data[5:8]):
            sys.exit("this net has output shifts: no exact plain form")
        shift = data[4]
        # The feature block length follows from the file size only with the
        # rest's size, so take it from --kb.
        if a.kb is None:
            sys.exit("--kb is needed to unpack")
        n = a.kb * 768 * a.hidden
        ft = array.array("b", data[8 : 8 + n])
        out = array.array("h", (v << shift for v in ft))
        if sys.byteorder != "little":
            out.byteswap()
        write(out.tobytes() + data[8 + n :])
        print(f"unpacked {len(data)} -> {2 * n + len(data) - 8 - n} bytes")
        return
    if data[:4] == MAGIC:
        write(data)
        print(f"compact already: {len(data)} bytes")
        return
    if a.kb is None:
        sys.exit("--kb is needed")
    n = a.kb * 768 * a.hidden
    ft = array.array("h")
    ft.frombytes(data[: 2 * n])
    if sys.byteorder != "little":
        ft.byteswap()
    for shift in (0, 2):
        step = 1 << shift
        if all(w % step == 0 and -128 <= (w >> shift) <= 127 for w in ft):
            break
    else:
        sys.exit("feature weights do not fit i8 (shift 0) or i8x4 (shift 2): not packed")
    body = array.array("b", (w >> shift for w in ft))
    write(MAGIC + bytes([shift, 0, 0, 0]) + body.tobytes() + data[2 * n :])
    print(f"packed {len(data)} -> {8 + n + len(data) - 2 * n} bytes (shift {shift})")


if __name__ == "__main__":
    main()
