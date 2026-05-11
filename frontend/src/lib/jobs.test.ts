import { describe, expect, test } from "vitest";

import {
  filterJobItems,
  formatJobUpdateAge,
  jobStageLabelKey,
  workerProgressLabel,
} from "./jobs";
import type { JobCenterItem, JobWorkerSummary } from "../types";

const now = 1_800_000;

function baseItem(overrides: Partial<JobCenterItem> = {}): JobCenterItem {
  return {
    job_id: "repository-analysis:1",
    kind: "repository_analysis",
    status: "running",
    stage: "analysis_running_llm",
    title: "Repository analysis",
    message: null,
    progress: null,
    succeeded_count: 1,
    pending_count: 1,
    running_count: 1,
    failed_count: 0,
    details: [],
    error: null,
    updated_at_ts: now,
    ...overrides,
  };
}

describe("job UI helpers", () => {
  test("maps raw stages to i18n keys", () => {
    expect(jobStageLabelKey("analysis_running_llm")).toBe("jobs.stages.analysis_running_llm");
  });

  test("formats worker progress from summary counts", () => {
    const worker: JobWorkerSummary = {
      key: "repository_analysis",
      kind: "repository_analysis",
      label: "Analysis Worker",
      status: "running",
      stage: "analysis_running_llm",
      current_item: null,
      completed_count: 9,
      total_count: 707,
      queued_count: 698,
      pending_count: 698,
      running_count: 1,
      failed_count: 3,
      succeeded_count: 9,
      last_updated_at: now - 12,
      updated_at_ts: now - 12,
      stale_after_seconds: 300,
    };
    expect(workerProgressLabel(worker)).toBe("9 / 707");
  });

  test("formats last update age", () => {
    expect(formatJobUpdateAge(now - 12, now)).toBe("12s");
    expect(formatJobUpdateAge(now - 120, now)).toBe("2m");
    expect(formatJobUpdateAge(now - 7200, now)).toBe("2h");
  });

  test("failed filter includes jobs with failed item counts or failed details", () => {
    const byCount = baseItem({ failed_count: 1 });
    const byDetail = baseItem({
      failed_count: 0,
      details: [
        {
          item_id: "item-1",
          job_id: "repository-analysis:1",
          kind: "repository_analysis",
          target_type: "repository",
          target_id: "1",
          target_label: "octo/repo",
          status: "failed",
          stage: "analysis_failed",
          attempt_count: 1,
          payload_json: {},
          result_json: null,
          error: "OpenAI 500",
          updated_at_ts: now,
        },
      ],
    });

    expect(filterJobItems([byCount, byDetail], "failed")).toEqual([byCount, byDetail]);
  });
});
