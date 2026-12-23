"""Tests for retry-lost-runners.py. Run: python3 .github/scripts/test_retry_lost_runners.py"""
import importlib.util
import pathlib
import unittest

PATH = pathlib.Path(__file__).with_name("retry-lost-runners.py")
SPEC = importlib.util.spec_from_file_location("retry_lost_runners", PATH)
retry = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(retry)

LOST_NOTE = "The job was not acquired by Runner of type hosted even after multiple attempts"


def job(name, conclusion, steps=0, notes=()):
    return {"name": name, "conclusion": conclusion, "steps": [{}] * steps, "annotations": list(notes)}


GREEN = job("lint", "success", steps=5)
LOST = job("test (macos)", "cancelled", notes=["Due to capacity constraints", LOST_NOTE])


def decide(jobs, attempt=1, superseded=False, pr_closed=False):
    return retry.decide(jobs, attempt=attempt, superseded=superseded, pr_closed=pr_closed)[0]


class Decide(unittest.TestCase):
    def test_retries_when_the_only_problem_is_a_job_without_a_machine(self):
        self.assertTrue(decide([GREEN, LOST, job("after", "skipped")]))

    def test_a_real_failure_is_never_retried(self):
        self.assertFalse(decide([job("test", "failure", steps=9)]))

    def test_a_real_failure_next_to_a_lost_job_stops_the_retry(self):
        self.assertFalse(decide([LOST, job("test", "failure", steps=9)]))

    def test_a_job_cancelled_by_a_person_or_a_newer_push_is_not_retried(self):
        self.assertFalse(decide([job("test", "cancelled")]))
        self.assertFalse(decide([LOST, job("test", "cancelled")]))

    def test_a_job_that_started_is_not_lost(self):
        self.assertFalse(decide([job("test", "cancelled", steps=3, notes=[LOST_NOTE])]))

    def test_a_timed_out_job_is_not_retried(self):
        self.assertFalse(decide([job("test", "timed_out", steps=9)]))

    def test_nothing_to_do_when_every_job_passed(self):
        self.assertFalse(decide([GREEN]))

    def test_the_last_attempt_is_not_retried(self):
        self.assertTrue(decide([LOST], attempt=retry.MAX_ATTEMPTS - 1))
        self.assertFalse(decide([LOST], attempt=retry.MAX_ATTEMPTS))

    def test_a_run_with_a_newer_one_is_left_alone(self):
        # Re-running it would cancel the newer run: they share a concurrency group.
        self.assertFalse(decide([LOST], superseded=True))

    def test_a_merged_or_closed_pull_request_is_left_alone(self):
        self.assertFalse(decide([LOST], pr_closed=True))


if __name__ == "__main__":
    unittest.main()
