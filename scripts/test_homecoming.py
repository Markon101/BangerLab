import json
import unittest

import numpy as np

from homecoming import BAR, RAIL, SOURCE, delay, develop, field, path, spatial


class HomecomingTest(unittest.TestCase):
    def test_score(self):
        source = SOURCE.read_text()
        score = json.loads(source)
        self.assertEqual(develop(score, 0, 1, 5), [])
        self.assertEqual(score, json.loads(source))
        edits = develop(score, 1, 0, 5)
        self.assertTrue(edits)
        self.assertEqual(edits, develop(json.loads(source), 1, 0, 5))
        for tick, old, new in edits:
            self.assertTrue(48 <= tick//BAR < 56)
            self.assertIn(new%12, [p%12 for p in score['harmony'][tick//BAR]['voicing']])
            self.assertNotEqual(old, new)

    def test_focus(self):
        for focus in (-.09, 0, .09):
            drives = delay(RAIL, focus)
            self.assertTrue(np.all(drives > 0))
            np.testing.assert_allclose(drives+path(RAIL, focus), .70, atol=1e-14, rtol=0)

    def test_mirror_and_fold(self):
        mix = np.random.default_rng(4).normal(size=(9600, 2))
        bars = np.linspace(0, 16, len(mix))
        np.testing.assert_allclose(field(mix, bars, False), 0, atol=1e-12)
        for direct in (True, False):
            side = field(mix, bars, True, direct)
            np.testing.assert_allclose(field(mix, bars+1, True, direct), -side, atol=1e-9)
            wet = spatial(mix, side, bars, 1)
            self.assertGreater(np.std(wet-mix), .01)
            np.testing.assert_array_equal(wet[bars >= 12], mix[bars >= 12])
            np.testing.assert_array_equal(spatial(mix, side, bars, 0), mix)


if __name__ == '__main__':
    unittest.main()
