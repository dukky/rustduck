"""hook.py ENGINE_DIR: calls src/dest.rs at every evaluation of the net."""
import sys
R = sys.argv[1]
p = R + '/src/main.rs'; t = open(p).read()
if 'mod dest;' not in t: open(p, 'w').write(t.replace('mod rel;', 'mod rel;\nmod dest;', 1))
p = R + '/src/nnue.rs'; t = open(p).read()
if 'dest::ON' not in t:
    k = '        self.evaluate_with(stm, pieces, Some(rel.sums(self.top)))\n'; assert t.count(k) == 1
    open(p, 'w').write(t.replace(k, '        if crate::dest::ON { unsafe { crate::dest::shadow(&board.bb, rel.sets(self.top), rel.codes(self.top), stm as usize == 1) } }\n' + k))
p = R + '/src/rel.rs'; t = open(p).read()
if 'fn sets(' not in t:
    k = '    /// `movegen::threat_maps` for colour `by` of ply'; assert t.count(k) == 1
    open(p, 'w').write(t.replace(k, '    /// Attack sets of the pieces on ply `top`.\n    #[inline(always)]\n    pub(crate) fn sets(&self, top: usize) -> &[u64; 64] { &self.plies[top].last().att }\n    #[inline(always)]\n    pub(crate) fn codes(&self, top: usize) -> &[u8; 64] { &self.plies[top].last().codes }\n\n' + k))
