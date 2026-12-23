#!/usr/bin/env python3
"""Re-runs the failed jobs of a workflow run when GitHub never gave them a machine.

Usage: retry-lost-runners.py <run id>. Needs `gh` with GH_TOKEN, and GITHUB_REPOSITORY.
--dry-run prints the decision and changes nothing.

GitHub cancels a job that waits too long for a hosted runner. Such a job ran no step and carries
the annotation in LOST_NOTE. Every other failure is left red: this never hides a failing test.
"""
import json
import os
import subprocess
import sys
from urllib.parse import urlencode

MAX_ATTEMPTS = 6
LOST_NOTE = "not acquired by Runner"
FINE = {"success", "skipped", "neutral"}


def is_lost(job):
    return not job["steps"] and any(LOST_NOTE in note for note in job["annotations"])


def decide(jobs, attempt, superseded, pr_closed):
    """Returns (retry?, why). `jobs` are the latest attempt's jobs with their annotations."""
    bad = [job for job in jobs if job["conclusion"] not in FINE]
    if not bad:
        return False, "no job failed"
    other = [job["name"] for job in bad if not is_lost(job)]
    if other:
        return False, "failed or cancelled for another reason: " + ", ".join(other)
    if superseded:
        return False, "a newer run exists for this branch"
    if pr_closed:
        return False, "the pull request is merged or closed"
    if attempt >= MAX_ATTEMPTS:
        return False, f"no machine after {attempt} attempts; re-run it by hand at a quieter hour"
    return True, "never got a machine: " + ", ".join(job["name"] for job in bad)


def gh(path, *args):
    out = subprocess.run(["gh", "api", path, *args], check=True, stdout=subprocess.PIPE, text=True).stdout
    return json.loads(out) if out.strip() else None


def load_jobs(repo, run_id):
    jobs = []
    for job in gh(f"repos/{repo}/actions/runs/{run_id}/jobs?per_page=100")["jobs"]:
        notes = []
        if job["conclusion"] not in FINE and not job["steps"]:
            notes = [a["message"] or "" for a in gh(f"repos/{repo}/check-runs/{job['id']}/annotations")]
        jobs.append({**job, "annotations": notes})
    return jobs


def is_superseded(repo, run):
    query = urlencode({"branch": run["head_branch"], "event": run["event"], "per_page": 20})
    runs = gh(f"repos/{repo}/actions/workflows/{run['workflow_id']}/runs?{query}")["workflow_runs"]
    source = run["head_repository"]["id"]
    return any(r["run_number"] > run["run_number"] and r["head_repository"]["id"] == source for r in runs)


def is_pr_closed(repo, run):
    if run["event"] != "pull_request":
        return False
    owner = run["head_repository"]["owner"]["login"]
    query = urlencode({"head": f"{owner}:{run['head_branch']}", "state": "open"})
    return not gh(f"repos/{repo}/pulls?{query}")


def main(run_id, dry_run):
    repo = os.environ["GITHUB_REPOSITORY"]
    run = gh(f"repos/{repo}/actions/runs/{run_id}")
    retry, why = decide(load_jobs(repo, run_id), attempt=run["run_attempt"],
                        superseded=is_superseded(repo, run), pr_closed=is_pr_closed(repo, run))
    print(f"{run['name']} #{run['run_number']}, attempt {run['run_attempt']}: "
          f"{'re-running' if retry else 'left alone'} ({why})")
    if retry and not dry_run:
        gh(f"repos/{repo}/actions/runs/{run_id}/rerun-failed-jobs", "--method", "POST")


if __name__ == "__main__":
    main(sys.argv[1], "--dry-run" in sys.argv[2:])
