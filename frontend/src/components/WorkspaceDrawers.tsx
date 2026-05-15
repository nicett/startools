import { ActivityDrawer } from "./ActivityDrawer";
import { BackgroundJobsDrawer } from "./BackgroundJobsDrawer";
import type { AppLocale } from "../i18n/locale";
import type { ActivityCenterPayload, JobCenterPayload } from "../types";

interface WorkspaceDrawersProps {
  currentLocale: AppLocale;
  isActivityDrawerOpen: boolean;
  isBackgroundJobsDrawerOpen: boolean;
  activityPayload: ActivityCenterPayload | null;
  jobCenterPayload: JobCenterPayload | null;
  onCloseActivityDrawer: () => void;
  onCloseBackgroundJobsDrawer: () => void;
  onOpenJobCenter: () => void;
}

export function WorkspaceDrawers({
  currentLocale,
  isActivityDrawerOpen,
  isBackgroundJobsDrawerOpen,
  activityPayload,
  jobCenterPayload,
  onCloseActivityDrawer,
  onCloseBackgroundJobsDrawer,
  onOpenJobCenter,
}: WorkspaceDrawersProps) {
  return (
    <>
      <ActivityDrawer
        open={isActivityDrawerOpen}
        jobPayload={jobCenterPayload}
        payload={activityPayload}
        onClose={onCloseActivityDrawer}
      />
      <BackgroundJobsDrawer
        currentLocale={currentLocale}
        isOpen={isBackgroundJobsDrawerOpen}
        payload={jobCenterPayload}
        onClose={onCloseBackgroundJobsDrawer}
        onOpenJobCenter={onOpenJobCenter}
      />
    </>
  );
}
