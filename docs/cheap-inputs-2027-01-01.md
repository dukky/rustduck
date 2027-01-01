# Cheap inputs for the net (1 January 2027)

Question (owner): which inputs give the net useful information it lacks and cost only a few nanoseconds a node on 64-bit, AVX2 or AVX-512?
Cost comes first: the list starts from what a node holds or can get without a missed cache line.

## 1. First list, written before reading the other branches

Places where a number can enter: **S** = the first small layer (16 sums, past the wide accumulator; a row is 16 bytes), **H** = choice of the head, **A** = rows of the accumulator (16 or more lines each), **K** = a value kept under a key.
Path = the value would depend on how the position was reached, which spoils the hash table and the evaluation cache.

| # | Candidate | Enters | What the net does not see today | Path |
|---|---|---|---|---|
| 1 | Count matrix: squares in (attack set of side and kind) AND (zone), 12 sets by 8 to 16 zones | S | attacks on EMPTY squares: the relations only name attacked pieces | no |
| 2 | Mobility alone: squares reached by kind, without own pieces and squares covered by enemy pawns (part of 1) | S | as 1 | no |
| 3 | Attacks on the squares round each king, by kind (part of 1) | S | as 1 | no |
| 4 | Safe checking squares by kind | S | needs a line from the king crossed with attack sets | no |
| 5 | Kings' open lines: queen reach from the king among pawns only | S | occupancy along lines | no |
| 6 | Pinned pieces, and own pieces that would discover a check | S | relations stop at the first piece | no |
| 7 | Loose pieces: attacked and not covered, attacked by a lesser piece, by kind | S | the AND of several relations | no |
| 8 | Passed pawns by rank, stop square free, covered, attacked | S | "no enemy pawn on three files" is an AND over up to 15 squares | no |
| 9 | Pawn counts: blocked, doubled, isolated, backward, levers, islands | S | as 8 | no |
| 10 | Space, and holes no enemy pawn can ever cover | S | as 8 | no |
| 11 | Bishops: same or opposite colours, pawns on the bishop's colour | S or H | parity of squares summed over pieces | no |
| 12 | Castling rights, as 4 bits | S | **not in the net at all** | no (in the key) |
| 13 | Castling rights in rows of the own king that no block can use | A, no new memory | as 12 | no |
| 14 | En passant possible | S | not in the net at all | no (in the key) |
| 15 | Fifty-move count | S | not in the net; scaled afterwards | **yes** |
| 16 | State of each file (passed pawn, open, half open) in pawn rows of ranks 1 and 8, which are never used | A, no new memory | as 8 | no |
| 17 | Square control: union of attacks by side and kind, 768 bits, on 16 to 64 columns | S or own small sums | as 1, with the squares kept | no |
| 18 | Attack count of every square as a board of bytes, straight into the first small layer | S | as 1 | no |
| 19 | Attacks on empty squares as relations, 32 columns | A, few columns | as 1, by square pair | no |
| 20 | Head by queens on or off, times piece count | H | nothing new, a product it must build itself | no |
| 21 | Head by kings on the same or opposite wings | H | each side's king is known only to its own block choice | no |
| 22 | Head by blocked centre or number of pawns | H | as 8 | no |
| 23 | Only the small float layers chosen by a second key; the 16 KB of first weights stay shared | H | as 20 to 22 | no |
| 24 | Pawn skeleton hashed to 4,096 rows of 16 bytes | S | whole skeletons | no |
| 25 | **Small net on the pawns alone, kept under the pawn key**; its 16 to 64 outputs go to S | K | everything of third order and above among pawns | no |
| 26 | The same on pawns and both kings | K | shelter, races | no |
| 27 | The pawn vector scales the 16 sums instead of adding to them | K | structure decides what matters | no |
| 28 | Material key: 16 bytes by exact counts | K | imbalances, which are not linear | no |
| 29 | File patterns: own and enemy pawns of one file, 729 states by 4 files, 16 bytes each | S | as 8 | no |
| 30 | Shelter patterns: own and enemy pawns round the king by PEXT | S | as 8 | no |
| 31 | Static evaluation of parent and grandparent | S | trend | **yes** |
| 32 | Correction history's value | S | what the search learned | **yes** |
| 33 | Last move's square and kind | S | tension just made | **yes** |
| 34 | Products of our columns with theirs, beside products within one side | S | no new input; a relation between both sides' views | no |
| 35 | Learned masks over 8 boards at once with VPTERNLOG and VPOPCNTQ | S | as 1 | no |
| 36 | Best capture by exchange value | S | sequences on a square | no |
