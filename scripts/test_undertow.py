import unittest

import numpy as np

from undertow_room import RATE, carve, clock, clouds


class ReturnTests(unittest.TestCase):
    def test_selective_center_cut(self):
        t = np.arange(RATE) / RATE
        tone = np.sin(2*np.pi*750*t)
        difference = .2*np.cos(2*np.pi*3000*t)
        bed = np.column_stack((tone+difference, tone-difference))
        hook = np.column_stack((tone, tone))
        np.testing.assert_array_equal(carve(bed, hook, 0), bed)
        np.testing.assert_array_equal(carve(bed, hook*0, 1), bed)
        result = carve(bed, hook, .78)
        # Identical subtraction from both sides preserves stereo difference.
        np.testing.assert_allclose(result[:, 0]-result[:, 1], 2*difference, atol=1e-12, rtol=0)
        self.assertLess(np.std(result[4096:-4096].mean(axis=1)), .35)
        off = np.sin(2*np.pi*1500*t)
        np.testing.assert_allclose(carve(bed, np.column_stack((off, off)), .78),
                                   bed, atol=1e-6, rtol=0)

    def test_only_past_audio_used(self):
        score = dict(tempo_us=600000, meter=[4, 4], seed=9, bars=2,
                     tracks=[dict(notes=[dict(tick=0, duration=2880, pitch=dict(midi=69))])],
                     harmony=[dict(tick=0, duration=7680, voicing=[57, 61, 64, 68], root=45)])
        frame = clock(score)
        self.assertEqual(frame(2880), 86400)
        audio = np.random.default_rng(37).normal(size=(frame(7680), 2)).astype('f')
        a, events = clouds(score, audio, [])
        audio[frame(2880):] = 0.
        b, _ = clouds(score, audio, [])
        self.assertTrue(events)
        self.assertGreater(np.std(a), .01)
        np.testing.assert_array_equal(a, b)
        np.testing.assert_array_equal(a[:frame(2880)], 0.)


if __name__ == '__main__':
    unittest.main()
