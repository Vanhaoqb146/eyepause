import os
import unittest

from benchmark import summary_for
from metrics import process_memory


class BenchmarkTest(unittest.TestCase):
    def test_process_counters_include_private_resident_memory(self):
        memory = process_memory(os.getpid())
        self.assertGreater(memory["private_ws_bytes"], 0)
        self.assertLessEqual(memory["private_ws_bytes"], memory["ws_bytes"])

    def test_summary_retains_cpu_for_exits_but_excludes_incomplete_memory_sample(self):
        rows = []
        for elapsed, memory, missed in [(0, 10, 0), (1, 50, 1), (2, 20, 0)]:
            rows.append({
                "phase": "after", "seconds_after_close": 60 + elapsed, "at_s": elapsed,
                "cpu_ticks_100ns": elapsed * 100_000, "missed_exits": missed,
                "private_ws_bytes": memory, "ws_bytes": memory * 2,
                "private_commit_bytes": memory * 3, "processes": 1,
            })
        measured = summary_for(rows, 4)["after_steady"]
        self.assertEqual(measured["private_ws_p95_bytes"], 20)
        self.assertEqual(measured["transient_misses"], 1)
        self.assertAlmostEqual(measured["cpu_percent_host"], 0.25)


if __name__ == "__main__":
    unittest.main()
