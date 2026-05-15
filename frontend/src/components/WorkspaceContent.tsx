import type { ReactNode } from "react";

type HomeMode = "ai" | "browse";

interface WorkspaceContentProps {
  homeMode: HomeMode;
  isDetailOpen: boolean;
  detailView: ReactNode;
  browseView: ReactNode;
  finderView: ReactNode;
}

export function WorkspaceContent({
  homeMode,
  isDetailOpen,
  detailView,
  browseView,
  finderView,
}: WorkspaceContentProps) {
  return (
    <section className="min-h-[520px]">
      {isDetailOpen ? detailView : homeMode === "browse" ? browseView : finderView}
    </section>
  );
}
