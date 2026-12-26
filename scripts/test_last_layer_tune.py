"""python3 -m unittest scripts/test_last_layer_tune.py"""
import os
import random
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import last_layer_tune as tune  # noqa: E402
import net_last_layer as net  # noqa: E402


class Signs(unittest.TestCase):
    def test_same_as_the_engine_and_the_card(self):
        self.assertEqual("".join("+" if s > 0 else "-" for s in tune.signs(7, 12345, 16)), "-+-+-++---++-+++")


class Rounds(unittest.TestCase):
    def test_finds_the_best_place(self):
        """Made-up games: the plus player's gain in a bucket is the slope there plus noise."""
        rng, c, h, buckets = random.Random(5), 7, 0.01, [b for b in range(8) for _ in range(4)]
        best = [rng.choice((-10, 10)) for _ in buckets]
        centre, rounds = [0.0] * 32, []
        for r in range(3):
            pairs = {}
            for k in range(r * 1500, (r + 1) * 1500):
                part = [rng.gauss(0, 0.08) for _ in range(8)]
                for j, s in enumerate(tune.signs(3, k, 32)):
                    part[buckets[j]] += s * 4 * h * (best[j] - centre[j]) * c * tune.SCORE_PER_ELO
                pairs[k] = (sum(part), part)
            rounds.append([centre, tune.slopes(pairs, buckets, 3, "part")])
            centre, _ = tune.estimate(rounds, c, h, 10)
        left = sum(h * (a - b) ** 2 for a, b in zip(centre, best))
        self.assertLess(left, 0.3 * 32)  # 32 Elo were missing

    def test_above_credits_the_bucket_before(self):
        pairs = {k: (0, [0, 0, 0, 0.1, 0.2 * tune.signs(1, k, 32)[12], 0, 0, 0]) for k in range(400)}
        buckets = [b for b in range(8) for _ in range(4)]
        self.assertAlmostEqual(tune.slopes(pairs, buckets, 1, "above")[12][0], 0.2, delta=0.02)
        self.assertLess(abs(tune.slopes(pairs, buckets, 1, "part")[12][0]), 0.03)

    def test_h_by_bucket(self):
        rounds = [([0.0] * 32, [(0.01, 1e-12)] * 32)]
        t, _ = tune.estimate(rounds, 7, [0.01] * 7 + [0.02], 10)
        self.assertAlmostEqual(t[0], 2 * t[31], places=3)

    def test_a_round_with_a_step_of_its_own(self):
        """The same best place, 3 units away, seen with steps 7 and 10."""
        def seen(c):
            return ([0.0] * 32, [(4 * 0.01 * 3 * c * tune.SCORE_PER_ELO, 1e-10)] * 32, c)
        t, _ = tune.estimate([seen(7)[:2], seen(10)], 7, 0.01, 10)
        self.assertAlmostEqual(t[0], 3, places=2)

    def test_half_a_line_is_no_pair(self):
        with tempfile.NamedTemporaryFile("w", delete=False) as f:
            f.write("# start\nP 0 1 0.5 0 0 0 0 0 0 0 0.25 .\nP 1 1 0.5 0 0 0 0")
        try:
            self.assertEqual(tune.read_pairs([f.name], 0, 10), {0: (0.25, [0, 0, 0, 0, 0, 0, 0, 0.25])})
        finally:
            os.unlink(f.name)


class NetFile(unittest.TestCase):
    def test_last_layers_end_the_blocks(self):
        size = 8 + 768 * net.H + 2 * (net.FIXED_WORDS + net.BUCKETS * net.BUCKET_WORDS)
        at = net.places(bytes(size))
        self.assertEqual(at[-1] + 2 * net.LAST, size)
        self.assertEqual({b - a for a, b in zip(at, at[1:])}, {2 * net.BUCKET_WORDS})


if __name__ == "__main__":
    unittest.main()
