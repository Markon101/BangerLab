import json
import unittest

import numpy as np

from parallax import SOURCE, move, vary


class ParallaxTest(unittest.TestCase):
    def test_anchors_and_replay(self):
        source = SOURCE.read_text()
        baseline = json.loads(source)
        self.assertEqual(vary(baseline, 0, 8173), [])
        self.assertEqual(baseline, json.loads(source))
        for amount in (.6, 1):
            score = json.loads(source)
            edits = vary(score, amount, 8173)
            self.assertTrue(edits)
            self.assertEqual(edits, vary(json.loads(source), amount, 8173))
            for tick, before, after in edits:
                self.assertTrue(16 <= tick // 3840 < 27)
                self.assertNotEqual(before, after)
            for old, new in zip(baseline["tracks"][0]["notes"], score["tracks"][0]["notes"]):
                new["pitch"]["midi"] = old["pitch"]["midi"]
            self.assertEqual(score, baseline)

    def test_side_only(self):
        lead = np.random.default_rng(42).normal(size=(4096, 2))
        bars = np.linspace(0, 12, len(lead))
        np.testing.assert_array_equal(move(lead, lead, bars, 0), lead)
        wet = move(lead, lead, bars, 1)
        self.assertTrue(np.isfinite(wet).all())
        self.assertGreater(np.std(wet-lead), .01)
        np.testing.assert_allclose(wet.sum(axis=1), lead.sum(axis=1), atol=1e-12, rtol=0)


if __name__ == "__main__":
    unittest.main()
