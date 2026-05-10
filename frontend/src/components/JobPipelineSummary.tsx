export type JobPipelineTone = "neutral" | "blue" | "amber" | "green" | "red";

export interface JobPipelineItem {
  key: string;
  label: string;
  value: number;
  description: string;
  tone: JobPipelineTone;
}

interface JobPipelineSummaryProps {
  ariaLabel: string;
  items: JobPipelineItem[];
}

const toneClassNames: Record<JobPipelineTone, string> = {
  neutral: "border-border bg-card",
  blue: "border-blue-200 bg-blue-50 text-blue-950",
  amber: "border-amber-200 bg-amber-50 text-amber-950",
  green: "border-emerald-200 bg-emerald-50 text-emerald-950",
  red: "border-red-200 bg-red-50 text-red-950",
};

export function JobPipelineSummary({ ariaLabel, items }: JobPipelineSummaryProps) {
  return (
    <section aria-label={ariaLabel} className="grid gap-3" role="region">
      <div className="grid gap-2 sm:grid-cols-2 xl:grid-cols-5">
        {items.map((item) => (
          <div
            className={`grid min-h-24 gap-2 rounded-md border px-3 py-2 ${toneClassNames[item.tone]}`}
            key={item.key}
          >
            <div className="text-xs font-medium uppercase text-muted-foreground">
              {item.label}
            </div>
            <div className="text-2xl font-semibold leading-none">{item.value}</div>
            <div className="text-xs text-muted-foreground">{item.description}</div>
          </div>
        ))}
      </div>
    </section>
  );
}
