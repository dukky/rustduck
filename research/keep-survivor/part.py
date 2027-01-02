import sys
m=sys.argv[1]; s=open('src/keep.rs').read()
def one(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a[:80]); s=s.replace(a,b)
# every form below plays main's tree: nothing is ever kept
if m=='table': one('    (need - LOOK < MOST).then_some(need)','    std::hint::black_box(false).then_some(need)')
if m=='cheap': one('    sum + ATTACKS > need - LOOK && near(','    std::hint::black_box(sum + ATTACKS > need - LOOK) && std::hint::black_box(false) && near(')
if m=='gate': one('    over > 0 && see_ge(board, mv, 0)','    std::hint::black_box(over > 0 && see_ge(board, mv, 0)) && std::hint::black_box(false)'); one('            Bound::Upper if -e.score > alpha => return true,','            Bound::Upper if -e.score > alpha => return std::hint::black_box(false),')
if m=='make':
    one('    if !board.is_in_check(board.side_to_move) {','    if std::hint::black_box(!board.is_in_check(board.side_to_move)) && std::hint::black_box(false) {')
if m=='value': one('        yes = value > alpha\n','        yes = std::hint::black_box(value > alpha) && std::hint::black_box(false)\n')
open('src/keep.rs','w').write(s)
