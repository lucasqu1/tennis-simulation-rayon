import unittest

from evaluate_tournaments import evaluate_matches


class MatchEvaluationTests(unittest.TestCase):
    def fixture(self):
        return {
            "name": "Test field",
            "players": [{"name": str(i), "strength": 1} for i in range(8)],
            "historical_slots": list(range(8)),
            "actual_results": {
                "winners": [0, 2, 4, 6, 0, 4, 0],
                "statuses": ["completed"] * 7,
            },
        }

    def test_equal_strength_probability_score_and_ties(self):
        rows = evaluate_matches(self.fixture())
        self.assertEqual(len(rows), 7)
        self.assertTrue(all(float(row["brier_score"]) == 0.25 for row in rows))
        self.assertEqual(sum(row["correct_pick_credit"] for row in rows), 3.5)
        self.assertEqual((rows[-1]["player_a"], rows[-1]["player_b"]), ("0", "4"))

    def test_known_probabilities_and_noncompleted_matches(self):
        tournament = self.fixture()
        tournament["players"][0]["strength"] = 3
        tournament["actual_results"]["statuses"][0] = "retirement"
        tournament["actual_results"]["statuses"][4] = "walkover"
        rows = evaluate_matches(tournament)
        self.assertEqual(float(rows[-1]["winner_probability"]), 0.75)
        self.assertEqual(float(rows[-1]["brier_score"]), 0.0625)
        self.assertEqual(sum(row["included_in_accuracy"] == "true" for row in rows), 5)
        for i in (0, 4):
            self.assertEqual(rows[i]["correct_pick_credit"], "")
            self.assertEqual(rows[i]["brier_score"], "")

    def test_missing_results_do_not_invent_observations(self):
        tournament = self.fixture()
        tournament.pop("actual_results")
        self.assertEqual(evaluate_matches(tournament), [])


if __name__ == "__main__":
    unittest.main()
