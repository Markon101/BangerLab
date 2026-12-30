import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from conductor_preferences import arm, fit

SCRIPT = Path(__file__).resolve().parent / "conductor_preferences.py"


def write_bundle(
    directory: Path,
    *,
    seed: int = 7319,
    bars: int = 4,
    root: int = 40,
    ensemble: str = "glass-quartet",
    write_stems: bool = False,
    passed=True,
    include_decisions: bool = True,
    conductor=0.65,
    preserve_contour: bool = False,
    living_math: float = 0.0,
    partial_motion: float = 0.0,
    voice_seed=None,
    write_voice_selection: bool = False,
    voice_selection_seed=None,
    memory_checkpoint=None,
    motifs=None,
    decision_count=None,
    trace_beat_count=None,
):
    directory.mkdir(parents=True, exist_ok=True)
    beats = 4 * bars if trace_beat_count is None else trace_beat_count
    trace = {
        "options": {
            "seed": seed,
            "bars": bars,
            "root": root,
            "ensemble": ensemble,
            "competition": 0.82,
            "listen_coupling": 0.92,
            "weirdness": 0.52,
            "density": 0.58,
            "space": 0.82,
            "rate": 48000,
            "write_stems": write_stems,
        },
        "root_midi": root,
        "beats": [{"beat": i} for i in range(beats)],
    }
    (directory / "crosstalk-trace.json").write_text(json.dumps(trace), encoding="utf-8")
    oracle = {"technical": {"passed": passed}}
    (directory / "oracle.json").write_text(json.dumps(oracle), encoding="utf-8")
    if include_decisions:
        count = 4 * bars if decision_count is None else decision_count
        report = {
            "features": {
                "voice_seed": voice_seed,
                "preserve_contour": preserve_contour,
                "living_math": living_math,
                "partial_motion": partial_motion,
                "conductor": conductor,
            },
            "memory_checkpoint": memory_checkpoint,
            "motifs": [None, None, None] if motifs is None else motifs,
            "decisions": [{"beat": i} for i in range(count)],
        }
        (directory / "band-decisions.json").write_text(
            json.dumps(report, allow_nan=True), encoding="utf-8"
        )
    if write_voice_selection:
        vs = voice_seed if voice_selection_seed is None else voice_selection_seed
        (directory / "voice-selection.json").write_text(
            json.dumps({"voice_seed": vs, "voices": []}), encoding="utf-8"
        )
    return directory


class PreferenceTests(unittest.TestCase):
    def setUp(self):
        self.votes = [
            dict(
                a=f"a{i}",
                b=f"b{i}",
                rater="fixture",
                goal="arc",
                choice="a" if i % 2 else "b",
            )
            for i in range(3)
        ]

    @staticmethod
    def mock_arm(path):
        n = int(path.name[1])
        high = (n % 2 == 1) == path.name.startswith("a")
        return (0.65 if high else 0), ({"seed": n}, {}, None, [])

    def test_empty_missing_ties_and_threshold(self):
        with patch("conductor_preferences.arm", self.mock_arm):
            self.assertIsNone(fit(self.votes[:2], Path("."))["suggested_depth"])
            self.assertEqual(fit(self.votes, Path("."))["suggested_depth"], 0.65)
            self.votes[-1]["choice"] = "tie"
            result = fit(self.votes, Path("."))
            self.assertEqual(result["ties"], 1)
            self.assertIsNone(result["suggested_depth"])
            self.assertEqual(fit([{"choice": ""}], Path("."))["votes"], 0)
            self.assertEqual(fit([{"choice": None}], Path("."))["votes"], 0)

    def test_reject_repeats_and_mismatches(self):
        with patch("conductor_preferences.arm", self.mock_arm):
            with self.assertRaises(ValueError):
                fit(self.votes * 2, Path("."))
            self.votes[1]["rater"] = "other"
            with self.assertRaises(ValueError):
                fit(self.votes, Path("."))
            self.votes[1]["rater"] = "fixture"
            self.votes[0]["b"] = "b2"
            with self.assertRaises(ValueError):
                fit(self.votes[:1], Path("."))

    def test_fit_low_wins_equal_depths_invalid_choices_and_metadata_mismatches(self):
        with patch("conductor_preferences.arm", self.mock_arm):
            low_votes = [
                dict(
                    a=f"a{i}",
                    b=f"b{i}",
                    rater="fixture",
                    goal="arc",
                    choice="b" if i % 2 else "a",
                )
                for i in range(3)
            ]
            res = fit(low_votes, Path("."))
            self.assertEqual(res["low_wins"], 3)
            self.assertEqual(res["high_wins"], 0)
            self.assertEqual(res["suggested_depth"], 0)

            for bad_choice in ("c", "A", 1, True):
                bad = [dict(self.votes[0], choice=bad_choice)]
                with self.assertRaises(ValueError):
                    fit(bad, Path("."))

            for bad_row in (
                dict(self.votes[0], rater=""),
                dict(self.votes[0], rater="   "),
                dict(self.votes[0], goal=""),
                dict(self.votes[0], goal="  "),
                {"a": "a0", "b": "b0", "goal": "arc", "choice": "b"},
                {"a": "a0", "b": "b0", "rater": "fixture", "choice": "b"},
            ):
                with self.assertRaises(ValueError):
                    fit([bad_row], Path("."))

            goal_mismatch = [dict(self.votes[0]), dict(self.votes[1], goal="groove")]
            with self.assertRaises(ValueError):
                fit(goal_mismatch, Path("."))

        # Equal depths rejected
        def equal_arm(path):
            return 0.65, ({"seed": 1}, {}, None, [])

        with patch("conductor_preferences.arm", equal_arm):
            with self.assertRaises(ValueError):
                fit([self.votes[0]], Path("."))

        # Checkpoint and motifs mismatch across rows rejected
        for field in ("checkpoint", "motifs"):
            def mismatch_arm(path, field=field):
                n = int(path.name[1])
                high = path.name.startswith("b")
                cp = f"cp-{n}" if field == "checkpoint" else None
                mt = [[n]] if field == "motifs" else []
                return (0.65 if high else 0.0), ({"seed": n}, {}, cp, mt)

            with patch("conductor_preferences.arm", mismatch_arm):
                with self.assertRaises(ValueError):
                    fit(self.votes[:2], Path("."))

    def test_arm_unmocked_validation_and_standalone_control(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            # Standalone --conductor 0 control omits band-decisions.json
            ctrl = write_bundle(base / "ctrl", include_decisions=False, write_stems=True)
            depth, (opts, feats, cp, motifs) = arm(ctrl)
            self.assertEqual(depth, 0.0)
            self.assertNotIn("write_stems", opts)
            self.assertEqual(opts["root"], 40)
            self.assertEqual(
                feats,
                {
                    "voice_seed": None,
                    "preserve_contour": False,
                    "living_math": 0.0,
                    "partial_motion": 0.0,
                },
            )
            self.assertIsNone(cp)
            self.assertEqual(motifs, [None, None, None])

            # Matches standalone --conductor 0.65 bundle with band-decisions.json
            var = write_bundle(base / "var", include_decisions=True, conductor=0.65)
            var_depth, var_meta = arm(var)
            self.assertEqual(var_depth, 0.65)
            self.assertEqual(var_meta, (opts, feats, cp, motifs))

            # Standalone --conductor 0 with voice-selection.json preserves voice_seed
            ctrl_vs = write_bundle(
                base / "ctrl_vs",
                include_decisions=False,
                voice_seed=41,
                write_voice_selection=True,
            )
            var_vs = write_bundle(
                base / "var_vs",
                include_decisions=True,
                conductor=0.65,
                voice_seed=41,
                write_voice_selection=True,
            )
            self.assertEqual(arm(ctrl_vs)[1], arm(var_vs)[1])
            self.assertNotEqual(arm(ctrl_vs)[1], arm(var)[1])

            # Contradictory voice-selection.json vs band-decisions.json rejected
            bad_vs = write_bundle(
                base / "bad_vs",
                include_decisions=True,
                voice_seed=41,
                write_voice_selection=True,
                voice_selection_seed=99,
            )
            with self.assertRaises(ValueError):
                arm(bad_vs)

            # Hard technical gate rejects passed != True (including truthy non-bool)
            for bad_passed in (False, None, 1, "true"):
                p = write_bundle(base / f"fail_{bad_passed}", passed=bad_passed)
                with self.assertRaises(ValueError):
                    arm(p)

            # Invalid conductor depths rejected (bool, NaN, inf, out-of-range, str)
            for idx, bad_depth in enumerate(
                (True, False, float("nan"), float("inf"), -0.01, 1.01, "0.5")
            ):
                p = write_bundle(base / f"bad_depth_{idx}", conductor=bad_depth)
                with self.assertRaises(ValueError):
                    arm(p)

            # Incomplete decisions and incomplete trace beats rejected
            bad_dec = write_bundle(base / "bad_dec", bars=4, decision_count=15)
            with self.assertRaises(ValueError):
                arm(bad_dec)

            bad_trace = write_bundle(
                base / "bad_trace", bars=4, include_decisions=False, trace_beat_count=12
            )
            with self.assertRaises(ValueError):
                arm(bad_trace)

    def test_voice_seed_policies_fixed_vs_random_voices(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            # 1) Multi-seed --random-voices (voice_seed == song seed) allowed
            votes = []
            for s in (7319, 8173, 3141):
                write_bundle(
                    base / f"rv_lo_{s}",
                    seed=s,
                    include_decisions=False,
                    voice_seed=s,
                    write_voice_selection=True,
                )
                write_bundle(
                    base / f"rv_hi_{s}",
                    seed=s,
                    include_decisions=True,
                    conductor=0.65,
                    voice_seed=s,
                    write_voice_selection=True,
                )
                votes.append(
                    dict(
                        a=f"rv_lo_{s}",
                        b=f"rv_hi_{s}",
                        rater="listener",
                        goal="clarity",
                        choice="b",
                    )
                )
            res = fit(votes, base)
            self.assertEqual(res["features"]["voice_seed"], "random-voices")
            self.assertEqual(res["suggested_depth"], 0.65)

            # 2) Multi-seed fixed --voice-seed 41 (even when one song has seed == 41)
            fixed_votes = []
            for s in (41, 7319, 8173):
                write_bundle(
                    base / f"fx_lo_{s}",
                    seed=s,
                    include_decisions=True,
                    conductor=0.0,
                    preserve_contour=True,
                    living_math=0.75,
                    partial_motion=0.8,
                    voice_seed=41,
                    write_voice_selection=True,
                )
                write_bundle(
                    base / f"fx_hi_{s}",
                    seed=s,
                    include_decisions=True,
                    conductor=0.65,
                    preserve_contour=True,
                    living_math=0.75,
                    partial_motion=0.8,
                    voice_seed=41,
                    write_voice_selection=True,
                )
                fixed_votes.append(
                    dict(
                        a=f"fx_lo_{s}",
                        b=f"fx_hi_{s}",
                        rater="listener",
                        goal="clarity",
                        choice="a",
                    )
                )
            res_fx = fit(fixed_votes, base)
            self.assertEqual(res_fx["features"]["voice_seed"], 41)
            self.assertEqual(res_fx["suggested_depth"], 0.0)

            # 3) Mixing distinct non-random voice seeds (41 vs 99) rejected
            write_bundle(
                base / "mix_lo_99",
                seed=90210,
                include_decisions=True,
                conductor=0.0,
                preserve_contour=True,
                living_math=0.75,
                partial_motion=0.8,
                voice_seed=99,
                write_voice_selection=True,
            )
            write_bundle(
                base / "mix_hi_99",
                seed=90210,
                include_decisions=True,
                conductor=0.65,
                preserve_contour=True,
                living_math=0.75,
                partial_motion=0.8,
                voice_seed=99,
                write_voice_selection=True,
            )
            mixed = fixed_votes[:1] + [
                dict(
                    a="mix_lo_99",
                    b="mix_hi_99",
                    rater="listener",
                    goal="clarity",
                    choice="a",
                )
            ]
            with self.assertRaises(ValueError):
                fit(mixed, base)

    def test_cli_main_with_standalone_control_and_variant_bundles(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            ledger_rows = []
            for s in (101, 202, 303):
                write_bundle(base / f"c_{s}", seed=s, include_decisions=False)
                write_bundle(
                    base / f"v_{s}", seed=s, include_decisions=True, conductor=0.65
                )
                ledger_rows.append(
                    dict(
                        a=f"c_{s}",
                        b=f"v_{s}",
                        rater="human",
                        goal="pacing",
                        choice="b",
                    )
                )
            ledger = base / "ledger.json"
            ledger.write_text(json.dumps(ledger_rows), encoding="utf-8")
            proc = subprocess.run(
                [sys.executable, "-B", str(SCRIPT), str(ledger)],
                check=True,
                capture_output=True,
                text=True,
            )
            payload = json.loads(proc.stdout)
            self.assertEqual(payload["votes"], 3)
            self.assertEqual(payload["high_wins"], 3)
            self.assertEqual(payload["low_wins"], 0)
            self.assertEqual(payload["suggested_depth"], 0.65)
            self.assertEqual(payload["seeds"], [101, 202, 303])


if __name__ == "__main__":
    unittest.main()
