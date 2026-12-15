import os
import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import vast


class VastSpikeTest(unittest.TestCase):
    def test_shell_array_quotes(self):
        s = vast.shell_array(["--out", "a b", "it's"])
        self.assertIn("--out", s)
        self.assertIn("'a b'", s)
        self.assertIn("'it'\"'\"'s'", s)

    def test_filters(self):
        f = vast.filters_for({"gpu_name": "RTX 3090", "disk_gb": 120, "price": 0.25})
        self.assertEqual(f["gpu_name"], {"eq": "RTX 3090"})
        self.assertEqual(f["disk_space"], {"gte": 120.0})
        self.assertEqual(f["dph_total"], {"lte": 0.25})
        self.assertTrue(f["verified"]["eq"])
        self.assertFalse(f["rented"]["eq"])

    def test_offer_order_prefers_cheap_reliable(self):
        cheap_bad = {"id": 1, "dph_total": 0.10, "reliability2": 0.80, "cpu_cores_effective": 8}
        cheap_ok = {"id": 2, "dph_total": 0.10, "reliability2": 0.99, "cpu_cores_effective": 8}
        self.assertLess(vast._offer_sort_key(cheap_ok), vast._offer_sort_key(cheap_bad))

    def test_budget(self):
        st = {"created_ts": time.time() - 3600, "dph_total": 0.20, "spent_usd": 0.0}
        cost, elapsed, over = vast.budget_check(st, max_usd=0.10, max_hours=3)
        self.assertAlmostEqual(cost, 0.20, places=2)
        self.assertAlmostEqual(elapsed, 1.0, places=2)
        self.assertTrue(over)
        cost, elapsed, over = vast.budget_check(st, max_usd=1.0, max_hours=3)
        self.assertFalse(over)

    def test_job_env_and_onstart(self):
        job = {
            "id": "j", "repo": "/tmp/r", "data": "/tmp/d", "val": "/tmp/v",
            "train_args": ["--hidden", "1024", "--epochs", "2"],
            "data_urls": [],
        }
        env = vast.job_env(job)
        self.assertIn("TRAIN_ARGS=(", env)
        self.assertIn("--hidden", env)
        self.assertIn("CARGO_FEATURES=h1-32", env)
        self.assertIn(".go", vast.onstart_for(job))

    def test_load_job_and_example(self):
        example = Path(__file__).with_name("jobs") / "example.toml"
        job = vast.load_job(example)
        self.assertEqual(job["gpu_name"], "RTX 3090")
        self.assertEqual(job["train_args"][0], "--hidden")

    def test_create_payload(self):
        job = {"id": "j", "image": "img", "disk_gb": 80, "price": 0.22,
               "repo": "/tmp", "data": "/tmp", "val": "/tmp"}
        offer = {"id": 123, "dph_total": 0.22}
        with mock.patch.object(vast, "api", return_value={"new_contract": 555}) as m:
            inst = vast.create_instance(job, offer)
        self.assertEqual(inst["id"], 555)
        method, path, payload = m.call_args.args
        self.assertEqual((method, path), ("PUT", "/v0/asks/123"))
        self.assertEqual(payload["price"], 0.22)
        self.assertIn("onstart", payload)
        self.assertNotIn("VAST_API_KEY", payload)


if __name__ == "__main__":
    unittest.main()
