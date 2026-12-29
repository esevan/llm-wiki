"""Static integrity check for the held-out feature evaluation manifest."""
import json
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[2]
MANIFEST = ROOT / "tests/evals/feature-complex-v1.json"


class FeatureCorpusTest(unittest.TestCase):
    def setUp(self):
        self.manifest = json.loads(MANIFEST.read_text())
        self.features = self.manifest["features"]

    def read_case(self, source, case_id):
        return next(
            row for row in map(json.loads, (ROOT / source).read_text().splitlines())
            if row["caseId"] == case_id
        )

    def test_feature_ids_and_observable_contracts(self):
        self.assertEqual(self.manifest["purpose"], "held-out-evaluation-only")
        self.assertEqual(sum(self.manifest["rubric"].values()), 100)
        self.assertEqual(len(self.features), 14)
        for field in ("featureId", "caseId"):
            self.assertEqual(len({f[field] for f in self.features}), len(self.features))
        for feature in self.features:
            with self.subTest(feature=feature["featureId"]):
                self.assertTrue(feature["entrypoint"])
                self.assertTrue(feature["observableOutput"])
                self.assertGreaterEqual(len(feature["expected"]), 3)
                self.assertTrue(feature["critical"])
                self.assertIn("default", feature["profiles"])
                self.assertEqual(feature["caseId"], feature["sourceCaseId"])
                self.assertIn(feature["coverage"], {"native_runner", "planned_native_fixture"})
                if feature["coverage"] == "native_runner":
                    case = self.read_case(feature["sourceCorpus"], feature["sourceCaseId"])
                    self.assertTrue(case["evaluationOnly"])
                    self.assertTrue(case["input"])
                else:
                    self.assertEqual(ROOT / feature["sourceCorpus"], MANIFEST)
                    self.assertIsInstance(feature["input"], dict)
                    self.assertGreater(len(json.dumps(feature["input"])), 250)
                    for diagnostic in feature["atomicDiagnostics"]:
                        self.assertTrue(self.read_case(diagnostic["sourceCorpus"], diagnostic["caseId"])["evaluationOnly"])

    def test_report_nested_diagnostic_not_feature(self):
        report = next(f for f in self.features if f["featureId"] == "report_generation")
        self.assertEqual(report["caseId"], "workshop.report-generation.v1")
        self.assertIn("report_verifier", report["internalAgents"])
        self.assertIn("report_polish", report["internalAgents"])
        self.assertNotIn("workshop.report-task.v1", {f["caseId"] for f in self.features})
        self.assertIn("workshop.report-task.v1", {d.get("caseId") for d in self.manifest["diagnosticOnly"]})


if __name__ == "__main__":
    unittest.main()
